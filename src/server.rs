// =============================================================================
// HYDRA-UMC-TWIN - src/server.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0 - see LICENSE
// =============================================================================
//! Plain JSON/HTTP surface (`tiny_http`, blocking, no async runtime) -
//! same convention as this ecosystem's other real internal-only APIs
//! (Python's own `api.py` files use stdlib `ThreadingHTTPServer`; this
//! is the closest Rust equivalent). GET /family-status and GET
//! /family-sync reach the exact same `check_family_status()`/
//! `assess_family_sync()` functions the CLI's own subcommands already
//! run - real gap this closes: this project's own readiness/sync-
//! contract check was only ever reachable as a one-shot CLI.

use std::path::PathBuf;

use serde_json::json;
use tiny_http::{Header, Method, Response, Server};

use crate::certificate::{random_nonce, RiskInput, Signer};
use crate::family::{assess_family_sync, check_family_status};

mod twin;
pub use twin::{DriftRoute, Extras, WsRoute};

fn json_header() -> Header {
    Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()
}

fn write_json(request: tiny_http::Request, status: u16, body: &serde_json::Value) {
    crate::metrics::note_status(status);
    let text = body.to_string();
    let response = Response::from_string(text)
        .with_status_code(status)
        .with_header(json_header());
    let _ = request.respond(response);
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_param(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    for pair in query.split('&') {
        // A bare parameter without '=' is skipped, not a reason to stop
        // looking for the one that was asked for.
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if percent_decode(k) == key {
            return Some(percent_decode(v));
        }
    }
    None
}

/// Resolves a caller-supplied `?workspace=` override, or `None` if the
/// request didn't pass one at all (the real default `workspace` applies
/// then, unchanged). Found while auditing the code: this override used to
/// go straight to the filesystem reader
/// with no validation at all - a typo'd or bogus path silently produced
/// the exact same response as a real, empty family ("allPresent":
/// false), with no way for an operator to tell "you gave me a bad path"
/// from "the family genuinely isn't checked out here". Pointing this
/// loopback-only internal API at a whole other real checkout root is a
/// deliberate, tested feature (see the test below) - not something this
/// closes - so this canonicalizes the override (resolving `..`/symlinks,
/// same as the rest of this ecosystem's path-handling) and requires it
/// to actually exist and be a real directory, returning a clear error
/// instead of a misleading "everything missing" for anything else.
/// `strict_root`, when set, additionally requires the resolved override
/// to be the root itself or a real subdirectory of it - the serving
/// default (see main.rs: the served workspace, or `--strict-workspace-root`;
/// `--allow-any-workspace` turns it off). Unset, `?workspace=` points at
/// any real, existing directory the process can read, as described above.
fn resolve_workspace_override(
    url: &str,
    strict_root: Option<&std::path::Path>,
) -> Result<Option<PathBuf>, String> {
    let Some(raw) = query_param(url, "workspace") else {
        return Ok(None);
    };
    let canonical = PathBuf::from(&raw)
        .canonicalize()
        .map_err(|_| format!("workspace override does not exist or is not accessible: {raw}"))?;
    if !canonical.is_dir() {
        return Err(format!("workspace override is not a directory: {raw}"));
    }
    if let Some(root) = strict_root {
        if !canonical.starts_with(root) {
            return Err(format!(
                "workspace override {} is outside the configured --strict-workspace-root {}",
                canonical.display(),
                root.display()
            ));
        }
    }
    Ok(Some(canonical))
}

/// Binds the real listening socket, split out from `run()` so a test can
/// bind an OS-assigned port (`"127.0.0.1:0"`), read the real port back
/// via `Server::server_addr()`, and only then start serving - without
/// this split, a test would have no way to discover which port a
/// `serve()`-all-in-one call actually bound.
pub fn bind(addr: &str) -> std::io::Result<Server> {
    Server::http(addr).map_err(std::io::Error::other)
}

/// Runs the real, blocking HTTP server forever against an already-bound
/// `server`. `workspace` is the default `check_family_status()`/
/// `assess_family_sync()` target when a request doesn't override it via
/// `?workspace=`. `strict_root`, when set, also bounds every
/// `?workspace=` override to that root - see `resolve_workspace_override()`'s
/// own doc comment.
#[cfg(test)]
pub fn run(server: Server, workspace: PathBuf, strict_root: Option<PathBuf>) {
    run_with_certifier(server, workspace, strict_root, None);
}

/// What `POST /interlock/certify` needs: the key that signs and the token a caller must hold to ask for a signature.
pub struct Certifier {
    pub signer: Signer,
    pub token: String,
}

/// The largest body `POST /interlock/certify` reads: a report is a few hundred bytes of JSON.
const MAX_CERTIFY_BODY_BYTES: u64 = 4 * 1024;

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= (x ^ y) as usize;
    }
    diff == 0
}

fn bearer_matches(request: &tiny_http::Request, expected: &str) -> bool {
    request
        .headers()
        .iter()
        .find(|h| {
            h.field
                .as_str()
                .as_str()
                .eq_ignore_ascii_case("authorization")
        })
        .and_then(|h| h.value.as_str().split_once(' '))
        .map(|(scheme, presented)| {
            scheme == "Bearer" && constant_time_eq(presented.trim().as_bytes(), expected.as_bytes())
        })
        .unwrap_or(false)
}

/// The checks every POST of the interlock routes share: the route exists only when the server holds a certifier, the caller carries the
/// token, the request does not come from a browser, it is declared as JSON and the body is read within `max_bytes`. On any failure the
/// answer is already written and None is returned.
fn read_guarded_post(
    request: tiny_http::Request,
    certifier: Option<&Certifier>,
    max_bytes: u64,
) -> Option<(tiny_http::Request, Vec<u8>)> {
    read_post_allowed(request, certifier, max_bytes, |request, certifier| {
        bearer_matches(request, &certifier.token)
    })
}

/// Whether the caller may report or read the joints: the report token, and the certify token unless `--report-token-only`.
fn state_token_matches(
    request: &tiny_http::Request,
    certifier: &Certifier,
    extras: &Extras,
) -> bool {
    match extras.report_token.as_deref() {
        Some(report) => {
            bearer_matches(request, report)
                || (!extras.report_token_only && bearer_matches(request, &certifier.token))
        }
        None => bearer_matches(request, &certifier.token),
    }
}

/// `read_guarded_post` with the question about the token given by the caller.
fn read_post_allowed(
    mut request: tiny_http::Request,
    certifier: Option<&Certifier>,
    max_bytes: u64,
    allowed: impl Fn(&tiny_http::Request, &Certifier) -> bool,
) -> Option<(tiny_http::Request, Vec<u8>)> {
    let Some(certifier) = certifier else {
        write_json(
            request,
            404,
            &json!({"error": "signing is not configured on this server"}),
        );
        return None;
    };
    if !allowed(&request, certifier) {
        crate::metrics::count(&crate::metrics::UNAUTHORIZED);
        crate::metrics::note_status(401);
        let response = tiny_http::Response::from_string(
            json!({"error": "a valid bearer token is required on the interlock routes"})
                .to_string(),
        )
        .with_status_code(401)
        .with_header(json_header())
        .with_header(Header::from_bytes(&b"WWW-Authenticate"[..], &b"Bearer"[..]).unwrap());
        let _ = request.respond(response);
        return None;
    }
    // a web page can send a "simple" cross-site POST to a loopback port: refuse anything from a browser, and anything not declared as JSON
    let mut json_content_type = false;
    for h in request.headers() {
        let name = h.field.as_str().as_str();
        if name.eq_ignore_ascii_case("origin") {
            write_json(
                request,
                403,
                &json!({"error": "requests carrying an Origin header are refused"}),
            );
            return None;
        }
        if name.eq_ignore_ascii_case("content-type") {
            json_content_type = h
                .value
                .as_str()
                .to_ascii_lowercase()
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                == "application/json";
        }
    }
    if !json_content_type {
        write_json(
            request,
            415,
            &json!({"error": "Content-Type must be application/json"}),
        );
        return None;
    }
    let Ok(raw) = read_within(request.as_reader(), max_bytes + 1, BODY_DEADLINE) else {
        write_json(
            request,
            400,
            &json!({"error": "could not read the request body"}),
        );
        return None;
    };
    if raw.len() as u64 > max_bytes {
        write_json(
            request,
            413,
            &json!({"error": format!("request body is larger than {max_bytes} bytes")}),
        );
        return None;
    }
    Some((request, raw))
}

/// The longest a request body may take to arrive, from its first byte to its last.
const BODY_DEADLINE: std::time::Duration = std::time::Duration::from_secs(15);

/// Reads at most `limit` bytes of a body and gives up once `deadline` has passed: a client that sends one byte now and then never
/// keeps a thread for longer.
fn read_within(
    reader: &mut dyn std::io::Read,
    limit: u64,
    deadline: std::time::Duration,
) -> std::io::Result<Vec<u8>> {
    let started = std::time::Instant::now();
    let mut out = Vec::new();
    let mut buffer = [0; 8 * 1024];
    while (out.len() as u64) < limit {
        if started.elapsed() > deadline {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        let wanted = (limit - out.len() as u64).min(buffer.len() as u64) as usize;
        match reader.read(&mut buffer[..wanted])? {
            0 => break,
            n => out.extend_from_slice(&buffer[..n]),
        }
    }
    Ok(out)
}

fn handle_certify(request: tiny_http::Request, context: &Context) {
    let Some((request, raw)) =
        read_guarded_post(request, context.certifier.as_ref(), MAX_CERTIFY_BODY_BYTES)
    else {
        return;
    };
    let certifier = context.certifier.as_ref().expect("checked by the guard");
    let input: RiskInput = match serde_json::from_slice(&raw) {
        Ok(input) => input,
        Err(e) => {
            write_json(
                request,
                400,
                &json!({"error": format!("malformed risk report: {e}")}),
            );
            return;
        }
    };
    if let Some(max_age_ms) = context.state_max_age_ms {
        let fresh = context
            .states
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .check_fresh(
                &input.joint,
                std::time::Duration::from_millis(max_age_ms),
                std::time::Instant::now(),
                context.extras.accept_commanded,
            );
        if let Err(reason) = fresh {
            write_json(request, 409, &json!({"error": reason}));
            return;
        }
    }
    // a report that says "nothing in the way" is not signed when the prediction of this server says otherwise, or cannot say
    if !input.collision_imminent {
        if let Some(route) = context.collision.as_ref() {
            if let Err((status, reason)) = own_prediction(context, route, &input) {
                write_json(request, status, &json!({"error": reason}));
                return;
            }
        }
    }
    let issued_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let nonce = match random_nonce() {
        Ok(nonce) => nonce,
        Err(e) => {
            write_json(request, 500, &json!({"error": e}));
            return;
        }
    };
    match certifier.signer.certify(&input, issued_at_ms, &nonce) {
        Ok(certificate) => {
            crate::metrics::count(&crate::metrics::CERTIFICATES_SIGNED);
            write_json(request, 200, &serde_json::to_value(&certificate).unwrap())
        }
        Err(e) => write_json(request, 400, &json!({"error": e.to_string()})),
    }
}

/// The prediction of the server for the command of `input`: an error (status and reason) unless it finds the way clear.
fn own_prediction(
    context: &Context,
    route: &crate::collision::CollisionRoute,
    input: &RiskInput,
) -> Result<(), (u16, String)> {
    use crate::collision::CollisionError;
    let mut states = vec![std::collections::BTreeMap::from([(
        input.joint.clone(),
        input.position,
    )])];
    let (reported, _) = with_start(context, route, &mut states);
    let answer = route.predict(&states, &reported).map_err(|e| match e {
        CollisionError::Busy => (
            503,
            "too many predictions are running; try again".to_string(),
        ),
        CollisionError::BadRequest(reason) => (400, reason),
        CollisionError::Refused(reason) => (422, reason),
        CollisionError::Timeout(ms) => (504, format!("the prediction did not end within {ms} ms")),
        CollisionError::Unavailable(reason) => (502, reason),
    })?;
    if answer["collision"] == json!(false) {
        Ok(())
    } else {
        Err((
            409,
            "the report says nothing is in the way, but the prediction of this server finds a contact".into(),
        ))
    }
}

/// With one state only, puts the present position of its joints in front of it, so that the way there is looked at and not only the
/// posture at the end. Returns the reported positions and whether a path was formed.
fn with_start(
    context: &Context,
    route: &crate::collision::CollisionRoute,
    states: &mut Vec<std::collections::BTreeMap<String, f64>>,
) -> (std::collections::BTreeMap<String, f64>, bool) {
    let store = context.states.lock().unwrap_or_else(|p| p.into_inner());
    let reported = store.positions();
    if states.len() != 1 {
        return (reported, states.len() > 1);
    }
    let now = std::time::Instant::now();
    let start: std::collections::BTreeMap<String, f64> = states[0]
        .keys()
        .filter(|joint| {
            route
                .base_max_age()
                .is_none_or(|limit| store.age(joint, now).is_some_and(|age| age <= limit))
        })
        .filter_map(|joint| Some((joint.clone(), *reported.get(joint)?)))
        .collect();
    let known = start.len() == states[0].len();
    if known {
        states.insert(0, start);
    }
    (reported, known)
}

/// The largest body of `POST /interlock/state`: one report is about a hundred bytes of JSON.
const MAX_STATE_BODY_BYTES: u64 = 2 * 1024;

/// `POST /interlock/state`: the bridge tells the twin where a real joint is (see `joint_state.rs`). The report token, or the one of the
/// certificates (see `state_token_matches`).
fn handle_state_report(request: tiny_http::Request, context: &Context) {
    let Some((request, raw)) = read_post_allowed(
        request,
        context.certifier.as_ref(),
        MAX_STATE_BODY_BYTES,
        |request, certifier| state_token_matches(request, certifier, &context.extras),
    ) else {
        return;
    };
    let report: crate::joint_state::JointStateReport = match serde_json::from_slice(&raw) {
        Ok(report) => report,
        Err(e) => {
            write_json(
                request,
                400,
                &json!({"error": format!("malformed state report: {e}")}),
            );
            return;
        }
    };
    let joint = report.joint.clone();
    let seq = report.seq;
    let result = context
        .states
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .accept(report, std::time::Instant::now());
    match &result {
        Ok(()) => crate::metrics::count(&crate::metrics::STATE_REPORTS_ACCEPTED),
        Err(_) => crate::metrics::count(&crate::metrics::STATE_REPORTS_REFUSED),
    }
    match result {
        Ok(()) => write_json(
            request,
            200,
            &json!({"accepted": true, "joint": joint, "seq": seq}),
        ),
        Err(crate::joint_state::StateRejection::Stale { last_seq }) => write_json(
            request,
            409,
            &json!({"accepted": false, "error": "seq is not newer than the last report of this joint", "last_seq": last_seq}),
        ),
        Err(e) => write_json(
            request,
            400,
            &json!({"accepted": false, "error": e.to_string()}),
        ),
    }
}

/// `GET /interlock/state`: the last report of every joint and its age. It shows where the robot is, so it needs the token too.
fn handle_state_list(request: tiny_http::Request, context: &Context) {
    let Some(certifier) = context.certifier.as_ref() else {
        write_json(
            request,
            404,
            &json!({"error": "signing is not configured on this server"}),
        );
        return;
    };
    if !state_token_matches(&request, certifier, &context.extras) {
        crate::metrics::count(&crate::metrics::UNAUTHORIZED);
        crate::metrics::note_status(401);
        let response = tiny_http::Response::from_string(
            json!({"error": "a valid bearer token is required on the interlock routes"})
                .to_string(),
        )
        .with_status_code(401)
        .with_header(json_header())
        .with_header(Header::from_bytes(&b"WWW-Authenticate"[..], &b"Bearer"[..]).unwrap());
        let _ = request.respond(response);
        return;
    }
    let joints = context
        .states
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .snapshot(std::time::Instant::now());
    write_json(
        request,
        200,
        &json!({"joints": joints, "requireFreshStateMs": context.state_max_age_ms}),
    );
}

/// True when the peer of a request is on this machine.
fn peer_is_loopback(request: &tiny_http::Request) -> bool {
    request
        .remote_addr()
        .map(|a| a.ip().is_loopback())
        .unwrap_or(false)
}

/// `GET /health`: the uniform health route of the family. Closed unless the operator opened it (`--health-open`); open, it answers a
/// caller on loopback, and any other caller needs the certify token. The body names the service and its version and nothing else.
fn handle_health(request: tiny_http::Request, context: &Context) {
    if !context.extras.health_open {
        write_json(request, 404, &json!({"error": "not found"}));
        return;
    }
    let token_ok = context
        .certifier
        .as_ref()
        .is_some_and(|c| bearer_matches(&request, &c.token));
    if context.extras.identity_key.is_none() && !peer_is_loopback(&request) && !token_ok {
        write_json(
            request,
            401,
            &json!({"error": "a valid bearer token is required"}),
        );
        return;
    }
    write_json(
        request,
        200,
        &json!({"status": "ok", "service": "hydra-umc-twin", "version": env!("CARGO_PKG_VERSION")}),
    );
}

/// `GET /metrics`: the counters of the service in the text format of Prometheus (see `metrics.rs`). Numbers about the service only.
fn handle_metrics(request: tiny_http::Request, context: &Context) {
    let joints_tracked = context
        .states
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .snapshot(std::time::Instant::now())
        .len();
    let sim = context.sim.as_ref().map(|route| {
        let robot = route.robot.lock().unwrap_or_else(|p| p.into_inner());
        (robot.snapshot().len(), robot.clock_s())
    });
    let text = crate::metrics::render(&crate::metrics::Gauges {
        version: env!("CARGO_PKG_VERSION"),
        joints_tracked,
        sim,
    });
    crate::metrics::note_status(200);
    let response = Response::from_string(text)
        .with_status_code(200)
        .with_header(
            Header::from_bytes(
                &b"Content-Type"[..],
                &b"text/plain; version=0.0.4; charset=utf-8"[..],
            )
            .unwrap(),
        );
    let _ = request.respond(response);
}

/// `POST /predict/collision`: would this short trajectory bring the robot into a zone or into itself? It needs the same token as the
/// other interlock routes (it shows where the robot is and starts a process). The answer is information only.
fn handle_predict_collision(request: tiny_http::Request, context: &Context) {
    use crate::collision::{CollisionError, MAX_BODY_BYTES};
    let route = context.collision.as_ref().expect("checked by the caller");
    let Some((request, raw)) =
        read_guarded_post(request, context.certifier.as_ref(), MAX_BODY_BYTES)
    else {
        return;
    };
    let mut states = match route.parse_request(&raw) {
        Ok(states) => states,
        Err(CollisionError::BadRequest(message)) => {
            write_json(request, 400, &json!({"error": message}));
            return;
        }
        Err(_) => unreachable!("parsing only fails as a bad request"),
    };
    // A joint a state leaves out is taken from its last report: an old one says nothing about where the joint is now.
    let (stale, sources) = {
        let store = context.states.lock().unwrap_or_else(|p| p.into_inner());
        let stale = route.stale_base(&states, &store, std::time::Instant::now());
        (stale, store.sources())
    };
    if let Some(reason) = stale {
        write_json(
            request,
            422,
            &json!({"error": reason, "note": "no prediction was made: an unknown position is never read as clear"}),
        );
        return;
    }
    let (reported, path_checked) = with_start(context, route, &mut states);
    match route.predict(&states, &reported) {
        Ok(mut answer) => {
            answer["reported_joints"] = json!(reported.len());
            answer["reported_sources"] = json!(sources);
            answer["path_checked"] = json!(path_checked);
            write_json(request, 200, &answer);
        }
        Err(CollisionError::Busy) => write_json(
            request,
            503,
            &json!({"error": "too many predictions are running; try again"}),
        ),
        Err(CollisionError::Refused(reason)) => write_json(
            request,
            422,
            &json!({"error": reason, "note": "no prediction was made: an unknown position is never read as clear"}),
        ),
        Err(CollisionError::Timeout(ms)) => write_json(
            request,
            504,
            &json!({"error": format!("the prediction did not end within {ms} ms")}),
        ),
        Err(CollisionError::Unavailable(reason)) => {
            write_json(request, 502, &json!({"error": reason}))
        }
        Err(CollisionError::BadRequest(message)) => {
            write_json(request, 400, &json!({"error": message}))
        }
    }
}

/// The number of `--workers`. The server keeps `THREADS_PER_WORKER` threads for each one, so a request that is slow (a `?workspace=`
/// on a network file system that does not answer, a client that does not finish its body) holds one thread of the pool, never the whole
/// server, and `GET /health` never waits for any of them.
pub const DEFAULT_WORKERS: usize = 8;
const THREADS_PER_WORKER: usize = 8;

/// `GET /family-health`: the active probes of `health.rs`. They run a child binary and call a service, so the route exists only when
/// the server is started with `--health-probes`, uses only what the configuration says (never a parameter of the request) and answers
/// from a cache for `cache_ms`, so a client that asks in a loop cannot make the server run a process in a loop.
pub struct HealthRoute {
    pub config: crate::health::HealthConfig,
    pub cache_ms: u64,
    cache: std::sync::Mutex<Option<(std::time::Instant, Vec<crate::health::ChildHealth>)>>,
}

impl HealthRoute {
    pub fn new(config: crate::health::HealthConfig, cache_ms: u64) -> Self {
        Self {
            config,
            cache_ms,
            cache: std::sync::Mutex::new(None),
        }
    }

    /// The report, from the cache when it is younger than `cache_ms`. The lock is held while the probes run, so callers that arrive
    /// together share one run.
    fn report(&self, workspace: &std::path::Path) -> (Vec<crate::health::ChildHealth>, bool) {
        let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((at, report)) = cache.as_ref() {
            if at.elapsed() < std::time::Duration::from_millis(self.cache_ms) {
                return (report.clone(), true);
            }
        }
        let report = crate::health::check_family_health(workspace, &self.config);
        *cache = Some((std::time::Instant::now(), report.clone()));
        (report, false)
    }
}

/// Everything a request needs, shared by the workers.
struct Context {
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    health: Option<HealthRoute>,
    /// What the bridge says about the real joints (`POST /interlock/state`).
    states: std::sync::Mutex<crate::joint_state::JointStateStore>,
    /// `--require-fresh-state-ms`: when set, a certificate is only signed for a joint whose state report is at most this old.
    state_max_age_ms: Option<u64>,
    /// `--collision-predict`: the prediction of `POST /predict/collision`. None: the route does not exist.
    collision: Option<crate::collision::CollisionRoute>,
    /// `--sim-config`: the simulated robot of the `/sim/...` routes. None: those routes do not exist.
    sim: Option<SimRoute>,
    /// `--poses`, `--dryrun`, `--drift` (see `server/twin.rs`): each route that is off does not exist.
    extras: Extras,
}

/// The simulated robot (see `dynamics.rs`) and the number of the last report it made of every joint.
pub struct SimRoute {
    robot: std::sync::Mutex<crate::dynamics::SimulatedRobot>,
    seq: std::sync::Mutex<std::collections::BTreeMap<String, u64>>,
    /// `--sim-tick-ms`: how often the simulated time follows the wall clock (None: only `POST /sim/step` moves time).
    tick: Option<std::time::Duration>,
}

impl SimRoute {
    pub fn new(config: &crate::dynamics::SimConfig, tick_ms: Option<u64>) -> SimRoute {
        SimRoute {
            robot: std::sync::Mutex::new(crate::dynamics::SimulatedRobot::new(config)),
            seq: Default::default(),
            tick: tick_ms.map(std::time::Duration::from_millis),
        }
    }
}

/// Let `seconds` pass in the simulated robot and report where every joint is to the store of the joints, as `simulated`: the twin then
/// follows the simulated robot. The reports are `simulated`: they never count as a real position.
fn sim_advance(
    context: &Context,
    seconds: f64,
) -> Result<Vec<crate::dynamics::JointSnapshot>, String> {
    let route = context.sim.as_ref().ok_or("the simulation is not on")?;
    crate::metrics::count(&crate::metrics::SIM_STEPS);
    let snapshot = {
        let mut robot = route.robot.lock().unwrap_or_else(|p| p.into_inner());
        robot.advance(seconds)?;
        robot.snapshot()
    };
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut seqs = route.seq.lock().unwrap_or_else(|p| p.into_inner());
    let mut states = context.states.lock().unwrap_or_else(|p| p.into_inner());
    let at = std::time::Instant::now();
    for joint in &snapshot {
        // the sequence is made from the clock as well as a counter, like the bridge's, so a report of the simulated joint is always newer
        // than the one the bridge made when it delivered the command (and than the last one of its own)
        let seq = seqs.entry(joint.joint.clone()).or_insert(0);
        *seq = (*seq + 1).max(now_ms);
        let report = |seq: u64| crate::joint_state::JointStateReport {
            joint: joint.joint.clone(),
            position: joint.position,
            seq,
            stamp_ms: now_ms,
            source: crate::joint_state::StateSource::Simulated,
        };
        if let Err(crate::joint_state::StateRejection::Stale { last_seq }) =
            states.accept(report(*seq), at)
        {
            // a report of the bridge in the same millisecond: go one past it
            *seq = last_seq.saturating_add(1);
            let _ = states.accept(report(*seq), at);
        }
    }
    Ok(snapshot)
}

const MAX_SIM_BODY_BYTES: u64 = 1024;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SimCommandBody {
    joint: String,
    /// The position to go to; or, instead of it, `"stop": true` to stop the joint where it can.
    position: Option<f64>,
    #[serde(default)]
    stop: bool,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SimStepBody {
    #[serde(default = "default_step_seconds")]
    seconds: f64,
}

fn default_step_seconds() -> f64 {
    0.01
}

/// `POST /sim/command`: order a joint of the simulated robot to a position (information a controller would get from the bridge).
fn handle_sim_command(request: tiny_http::Request, context: &Context) {
    let Some((request, raw)) =
        read_guarded_post(request, context.certifier.as_ref(), MAX_SIM_BODY_BYTES)
    else {
        return;
    };
    let body: SimCommandBody = match serde_json::from_slice(&raw) {
        Ok(body) => body,
        Err(e) => {
            write_json(
                request,
                400,
                &json!({"error": format!("malformed command: {e}")}),
            );
            return;
        }
    };
    let route = context.sim.as_ref().expect("checked by the caller");
    let outcome = match (body.position, body.stop) {
        (Some(position), false) => route
            .robot
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .command(&body.joint, position),
        (None, true) => route
            .robot
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .stop(&body.joint),
        _ => Err("give either a position or \"stop\": true".to_string()),
    };
    if outcome.is_ok() {
        crate::metrics::count(&crate::metrics::SIM_COMMANDS);
    }
    match outcome {
        Ok(outcome) => write_json(request, 200, &json!({"accepted": true, "command": outcome})),
        Err(message) => write_json(request, 400, &json!({"accepted": false, "error": message})),
    }
}

/// `POST /sim/step`: let some time pass (`{"seconds": 0.01}`, at most one minute) and answer with where every joint is.
fn handle_sim_step(request: tiny_http::Request, context: &Context) {
    let Some((request, raw)) =
        read_guarded_post(request, context.certifier.as_ref(), MAX_SIM_BODY_BYTES)
    else {
        return;
    };
    let body: SimStepBody = match serde_json::from_slice(if raw.is_empty() { b"{}" } else { &raw })
    {
        Ok(body) => body,
        Err(e) => {
            write_json(
                request,
                400,
                &json!({"error": format!("malformed step: {e}")}),
            );
            return;
        }
    };
    match sim_advance(context, body.seconds) {
        Ok(snapshot) => write_json(
            request,
            200,
            &json!({"joints": snapshot, "advanced_s": body.seconds}),
        ),
        Err(message) => write_json(request, 400, &json!({"error": message})),
    }
}

/// `GET /sim/state`: where every joint of the simulated robot is, how fast it moves and where it is going.
fn handle_sim_state(request: tiny_http::Request, context: &Context) {
    let Some(certifier) = context.certifier.as_ref() else {
        write_json(
            request,
            404,
            &json!({"error": "signing is not configured on this server"}),
        );
        return;
    };
    if !bearer_matches(&request, &certifier.token) {
        crate::metrics::count(&crate::metrics::UNAUTHORIZED);
        crate::metrics::note_status(401);
        let response = tiny_http::Response::from_string(
            json!({"error": "a valid bearer token is required on the interlock routes"})
                .to_string(),
        )
        .with_status_code(401)
        .with_header(json_header())
        .with_header(Header::from_bytes(&b"WWW-Authenticate"[..], &b"Bearer"[..]).unwrap());
        let _ = request.respond(response);
        return;
    }
    let route = context.sim.as_ref().expect("checked by the caller");
    let robot = route.robot.lock().unwrap_or_else(|p| p.into_inner());
    write_json(
        request,
        200,
        &json!({"joints": robot.snapshot(), "clock_s": robot.clock_s()}),
    );
}

/// Like `run`, with the key and token that let `POST /interlock/certify` sign a risk report (None: the route answers 404).
#[cfg(test)]
pub fn run_with_certifier(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
) {
    run_with_workers(server, workspace, strict_root, certifier, DEFAULT_WORKERS);
}

/// The same server with the pool of `workers` (at least one) taking requests from the one listening socket.
#[cfg(test)]
pub fn run_with_workers(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    workers: usize,
) {
    run_with_options(
        server,
        workspace,
        strict_root,
        certifier,
        workers,
        None,
        None,
    );
}

/// The whole configuration of the server: the optional parts (the certificate signer, the active health probes) are `None` when off.
#[cfg(test)]
pub fn run_with_options(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    workers: usize,
    health: Option<HealthRoute>,
    state_max_age_ms: Option<u64>,
) {
    run_with_collision(
        server,
        workspace,
        strict_root,
        certifier,
        workers,
        health,
        state_max_age_ms,
        None,
    );
}

/// `run_with_options` plus the optional collision prediction.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn run_with_collision(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    workers: usize,
    health: Option<HealthRoute>,
    state_max_age_ms: Option<u64>,
    collision: Option<crate::collision::CollisionRoute>,
) {
    run_with_sim(
        server,
        workspace,
        strict_root,
        certifier,
        workers,
        health,
        state_max_age_ms,
        collision,
        None,
    );
}

/// `run_with_collision` plus the optional simulated robot.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn run_with_sim(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    workers: usize,
    health: Option<HealthRoute>,
    state_max_age_ms: Option<u64>,
    collision: Option<crate::collision::CollisionRoute>,
    sim: Option<SimRoute>,
) {
    run_with_extras(
        server,
        workspace,
        strict_root,
        certifier,
        workers,
        health,
        state_max_age_ms,
        collision,
        sim,
        Extras::default(),
    );
}

/// `run_with_sim` plus the kinematic twin: the poses, the dry run of trajectories and the drift monitor.
#[allow(clippy::too_many_arguments)]
pub fn run_with_extras(
    server: Server,
    workspace: PathBuf,
    strict_root: Option<PathBuf>,
    certifier: Option<Certifier>,
    workers: usize,
    health: Option<HealthRoute>,
    state_max_age_ms: Option<u64>,
    collision: Option<crate::collision::CollisionRoute>,
    sim: Option<SimRoute>,
    extras: Extras,
) {
    let context = std::sync::Arc::new(Context {
        workspace,
        strict_root,
        certifier,
        health,
        states: Default::default(),
        state_max_age_ms,
        collision,
        sim,
        extras,
    });
    // the WebSocket of `--ws` has its own listener and threads
    twin::start_ws(&context);
    // the simulated time follows the wall clock when asked to (`--sim-tick-ms`)
    if let Some(tick) = context.sim.as_ref().and_then(|route| route.tick) {
        let context = context.clone();
        std::thread::spawn(move || {
            let mut last = std::time::Instant::now();
            loop {
                std::thread::sleep(tick);
                let now = std::time::Instant::now();
                let elapsed = now.duration_since(last).as_secs_f64().min(1.0);
                last = now;
                let _ = sim_advance(&context, elapsed);
            }
        });
    }
    let address = std::sync::Arc::new(server.server_addr());
    let (queue, waiting) = std::sync::mpsc::channel::<tiny_http::Request>();
    let waiting = std::sync::Arc::new(std::sync::Mutex::new(waiting));
    for _ in 0..workers.max(1) * THREADS_PER_WORKER {
        let (waiting, address, context) = (waiting.clone(), address.clone(), context.clone());
        std::thread::spawn(move || loop {
            let next = waiting.lock().unwrap_or_else(|p| p.into_inner()).recv();
            let Ok(request) = next else { break };
            serve_request(request, &address, &context);
        });
    }
    for request in server.incoming_requests() {
        // the health check never queues behind the other routes
        if request.method() == &Method::Get && request.url().split('?').next() == Some("/health") {
            let (address, context) = (address.clone(), context.clone());
            std::thread::spawn(move || serve_request(request, &address, &context));
        } else if queue.send(request).is_err() {
            break;
        }
    }
}

fn serve_request(request: tiny_http::Request, address: &tiny_http::ListenAddr, context: &Context) {
    let credential = context.extras.identity_key.is_some();
    if let Some(request) = crate::host_guard::screen(request, address, credential) {
        handle_request(request, context);
    }
}

fn handle_request(request: tiny_http::Request, context: &Context) {
    let workspace = &context.workspace;
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    crate::metrics::count(&crate::metrics::REQUESTS);

    // With the identity of HYDRA-UMC-SERVER on, nothing is open: the certify token (which the bridge holds) or a valid signed token of the server, and a viewer
    // only reads. The routes of the interlock keep asking for the certify token after this.
    if let Some(key) = context.extras.identity_key.as_deref() {
        let presented = request
            .headers()
            .iter()
            .find(|h| {
                h.field
                    .as_str()
                    .as_str()
                    .eq_ignore_ascii_case("authorization")
            })
            .map(|h| h.value.as_str().to_string());
        let own = context.certifier.as_ref().map(|c| c.token.as_str());
        // the reporter holds only its own token, and only for the joints
        let reporter = path == "/interlock/state"
            && context
                .extras
                .report_token
                .as_deref()
                .is_some_and(|report| bearer_matches(&request, report));
        if !reporter
            && !crate::server_identity::allowed(
                presented.as_deref(),
                request.method().as_str(),
                own,
                key,
                crate::server_identity::now_seconds(),
            )
        {
            crate::metrics::count(&crate::metrics::UNAUTHORIZED);
            crate::metrics::note_status(401);
            let response = tiny_http::Response::from_string(
                json!({"error": "a valid identity is required"}).to_string(),
            )
            .with_status_code(401)
            .with_header(json_header())
            .with_header(Header::from_bytes(&b"WWW-Authenticate"[..], &b"Bearer"[..]).unwrap());
            let _ = request.respond(response);
            return;
        }
    }

    if request.method() == &Method::Get && path == "/health" {
        handle_health(request, context);
        return;
    }

    if request.method() == &Method::Get && path == "/metrics" {
        handle_metrics(request, context);
        return;
    }

    if request.method() == &Method::Post && path == "/interlock/certify" {
        handle_certify(request, context);
        return;
    }

    if request.method() == &Method::Post && path == "/interlock/state" {
        handle_state_report(request, context);
        return;
    }

    if request.method() == &Method::Get && path == "/interlock/state" {
        handle_state_list(request, context);
        return;
    }

    // Only where the server was started with `--collision-predict`; otherwise the path is like any other POST path (405).
    if request.method() == &Method::Post
        && path == "/predict/collision"
        && context.collision.is_some()
    {
        handle_predict_collision(request, context);
        return;
    }

    // Only where the server was started with `--poses`, `--dryrun` or `--drift`; otherwise these paths are like any other (404 / 405).
    if twin::owns(&request, context) {
        twin::dispatch(request, context);
        return;
    }

    // Only where the server was started with `--sim-config`; otherwise these paths are like any other (404 / 405).
    if context.sim.is_some() {
        if request.method() == &Method::Post && path == "/sim/command" {
            handle_sim_command(request, context);
            return;
        }
        if request.method() == &Method::Post && path == "/sim/step" {
            handle_sim_step(request, context);
            return;
        }
        if request.method() == &Method::Get && path == "/sim/state" {
            handle_sim_state(request, context);
            return;
        }
    }

    if request.method() != &Method::Get {
        write_json(request, 405, &json!({"error": "method not allowed"}));
        return;
    }

    let effective_workspace = match resolve_workspace_override(&url, context.strict_root.as_deref())
    {
        Ok(Some(resolved)) => resolved,
        Ok(None) => workspace.clone(),
        Err(message) => {
            write_json(request, 400, &json!({"error": message}));
            return;
        }
    };

    match path.as_str() {
        "/family-status" => {
            let statuses = check_family_status(&effective_workspace);
            let all_present = statuses.iter().all(|s| s.is_present());
            write_json(
                request,
                200,
                &json!({
                    "workspace": effective_workspace.display().to_string(),
                    "children": statuses,
                    "allPresent": all_present,
                }),
            );
        }
        "/family-sync" => {
            let statuses = assess_family_sync(&effective_workspace);
            let all_ready = statuses.iter().all(|s| s.outcome.is_ready());
            write_json(
                request,
                200,
                &json!({
                    "workspace": effective_workspace.display().to_string(),
                    "children": statuses,
                    "allReady": all_ready,
                }),
            );
        }
        "/family-health" => match &context.health {
            // the workspace of the probes is the one the server was started with: a `?workspace=` of the request does not choose what runs
            Some(route) => {
                let (children, cached) = route.report(workspace);
                let all_healthy = crate::health::all_probed_healthy(&children);
                write_json(
                    request,
                    200,
                    &json!({
                        "workspace": workspace.display().to_string(),
                        "children": children,
                        "allHealthy": all_healthy,
                        "cached": cached,
                    }),
                );
            }
            None => write_json(
                request,
                404,
                &json!({"error": "the active health probes are off; start the server with --health-probes"}),
            ),
        },
        "/stats" => {
            write_json(
                request,
                200,
                &json!({"workspace": workspace.display().to_string()}),
            );
        }
        _ => {
            write_json(request, 404, &json!({"error": "not found"}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::thread;

    /// Real end-to-end HTTP test helper: binds on an OS-assigned port,
    /// runs the real server in a background thread, and returns the real
    /// port to connect to - same "spin up the real server, hit it with a
    /// real socket" convention as this ecosystem's Python `test_api.py`
    /// files, just over a raw `TcpStream` instead of `urllib` since no
    /// HTTP client crate is a dependency here (matching this module's
    /// own "minimal, no extra deps" reasoning for picking `tiny_http`).
    fn start_test_server(workspace: PathBuf) -> u16 {
        start_test_server_strict(workspace, None)
    }

    fn start_test_server_strict(workspace: PathBuf, strict_root: Option<PathBuf>) -> u16 {
        let server = bind("127.0.0.1:0").expect("bind on an OS-assigned port must succeed");
        let port = server
            .server_addr()
            .to_ip()
            .expect("tiny_http always binds a real IP socket for an http:// server")
            .port();
        thread::spawn(move || run(server, workspace, strict_root));
        port
    }

    /// Sends a real minimal HTTP/1.1 GET request over a real TCP socket
    /// and returns (status code, body). No keep-alive - closes right
    /// after reading the response, which is all a test needs.
    fn get(port: u16, path: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect must succeed");
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status_line = headers.lines().next().unwrap_or("");
        let status: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, body.to_string())
    }

    fn write_manifest(workspace: &std::path::Path, repo: &str, maturity: &str) {
        let dir = workspace.join(repo);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("hydra-umc.project.json"),
            format!(r#"{{"name": "{repo}", "version": "0.0.1", "maturity": "{maturity}", "role": "library"}}"#),
        )
        .unwrap();
    }

    fn tempdir() -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "hydra-umc-twin-server-test-{}-{}",
            std::process::id(),
            n
        ));
        std::fs::create_dir_all(&path).unwrap();
        cleanup_registry().lock().unwrap().push(path.clone());
        path
    }

    /// Every directory a test creates is removed again when the test
    /// process exits, so repeated runs leave nothing behind in the OS
    /// temp directory.
    fn cleanup_registry() -> &'static std::sync::Mutex<Vec<PathBuf>> {
        static REGISTRY: std::sync::OnceLock<std::sync::Mutex<Vec<PathBuf>>> =
            std::sync::OnceLock::new();
        REGISTRY.get_or_init(|| {
            extern "C" fn remove_all() {
                if let Ok(paths) = cleanup_registry().lock() {
                    for p in paths.iter() {
                        let _ = std::fs::remove_dir_all(p);
                    }
                }
            }
            extern "C" {
                fn atexit(cb: extern "C" fn()) -> i32;
            }
            unsafe {
                atexit(remove_all);
            }
            std::sync::Mutex::new(Vec::new())
        })
    }

    #[test]
    fn workspace_param_is_found_after_a_bare_parameter_and_percent_decoded() {
        assert_eq!(
            query_param("/x?flag&workspace=a%20b%2Fc", "workspace").as_deref(),
            Some("a b/c")
        );
        assert_eq!(query_param("/x?flag", "workspace"), None);
    }

    #[test]
    fn a_percent_escape_that_is_not_one_is_kept_and_a_plus_is_a_space() {
        assert_eq!(percent_decode("a%zzb"), "a%zzb");
        assert_eq!(percent_decode("a+b+c"), "a b c");
        // a percent sign too close to the end to hold two digits stays as it is
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%4"), "%4");
        assert_eq!(percent_decode(""), "");
    }

    #[test]
    fn percent_escapes_are_read_as_utf8_and_a_broken_sequence_becomes_the_replacement() {
        assert_eq!(percent_decode("%e2%82%ac"), "\u{20ac}");
        assert_eq!(percent_decode("%41%42"), "AB");
        assert_eq!(percent_decode("%ff"), "\u{fffd}");
    }

    #[test]
    fn the_first_parameter_with_the_key_wins_and_the_key_itself_may_be_escaped() {
        assert_eq!(query_param("/x?a=1&a=2", "a").as_deref(), Some("1"));
        assert_eq!(
            query_param("/x?w%6frkspace=v", "workspace").as_deref(),
            Some("v")
        );
        assert_eq!(query_param("/x?a=", "a").as_deref(), Some(""));
        assert_eq!(query_param("/x?a+b=1", "a b").as_deref(), Some("1"));
        assert_eq!(query_param("/x", "a"), None);
        assert_eq!(query_param("/x?b=1", "a"), None);
    }

    #[test]
    fn non_get_methods_get_405() {
        let ws = tempdir();
        let port = start_test_server(ws);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(
                b"POST /family-status HTTP/1.1\r\nHost: localhost\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        // The server may keep the connection open after a non-GET request, so
        // read the status line only instead of waiting for end of stream.
        let mut buffer = [0u8; 64];
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let read = stream.read(&mut buffer).unwrap();
        let text = String::from_utf8_lossy(&buffer[..read]).into_owned();
        assert!(text.starts_with("HTTP/1.1 405"), "{text}");
    }

    #[test]
    fn family_status_reports_missing_children_on_an_empty_workspace() {
        let ws = tempdir();
        let port = start_test_server(ws);
        let (status, body) = get(port, "/family-status");
        assert_eq!(status, 200);
        assert!(body.contains("\"allPresent\":false"));
    }

    #[test]
    fn family_status_reports_all_present() {
        let ws = tempdir();
        for name in crate::family::EXPECTED_CHILDREN {
            write_manifest(&ws, name, "functional");
        }
        let port = start_test_server(ws);
        let (status, body) = get(port, "/family-status");
        assert_eq!(status, 200);
        assert!(body.contains("\"allPresent\":true"));
    }

    #[test]
    fn family_status_workspace_query_param_overrides_default() {
        let default_ws = tempdir();
        let other_ws = tempdir();
        for name in crate::family::EXPECTED_CHILDREN {
            write_manifest(&other_ws, name, "functional");
        }
        let port = start_test_server(default_ws);
        let (status, body) = get(
            port,
            &format!("/family-status?workspace={}", other_ws.display()),
        );
        assert_eq!(status, 200);
        assert!(body.contains("\"allPresent\":true"));
    }

    #[test]
    fn family_status_rejects_a_nonexistent_workspace_override_with_a_clear_error() {
        // Found while auditing the code: a bogus/typo'd ?workspace=
        // used to silently produce the exact
        // same response as a real, empty family - "allPresent": false -
        // with no way to tell a bad path from a genuinely missing family.
        let default_ws = tempdir();
        let port = start_test_server(default_ws);
        let bogus = std::env::temp_dir().join("hydra-umc-twin-this-path-does-not-exist-at-all");
        let (status, body) = get(
            port,
            &format!("/family-status?workspace={}", bogus.display()),
        );
        assert_eq!(status, 400);
        assert!(body.contains("does not exist"));
    }

    #[test]
    fn strict_workspace_root_allows_an_override_inside_the_root() {
        let root = tempdir().canonicalize().unwrap();
        let child_ws = root.join("checkout-a");
        std::fs::create_dir_all(&child_ws).unwrap();
        for name in crate::family::EXPECTED_CHILDREN {
            write_manifest(&child_ws, name, "functional");
        }
        let default_ws = tempdir();
        let port = start_test_server_strict(default_ws, Some(root));
        let (status, body) = get(
            port,
            &format!("/family-status?workspace={}", child_ws.display()),
        );
        assert_eq!(status, 200);
        assert!(body.contains("\"allPresent\":true"));
    }

    #[test]
    fn strict_workspace_root_rejects_an_override_outside_the_root() {
        let root = tempdir().canonicalize().unwrap();
        let outside_ws = tempdir(); // a real, existing directory - just not under root
        let default_ws = tempdir();
        let port = start_test_server_strict(default_ws, Some(root));
        let (status, body) = get(
            port,
            &format!("/family-status?workspace={}", outside_ws.display()),
        );
        assert_eq!(status, 400);
        assert!(body.contains("outside the configured --strict-workspace-root"));
    }

    #[test]
    fn strict_workspace_root_does_not_affect_the_default_workspace_when_unset() {
        // The override rejection above must never apply to the SERVER'S
        // OWN default workspace, only to a caller-supplied ?workspace=
        // override - a request with no override at all must still work
        // normally even when --strict-workspace-root is configured.
        let root = tempdir().canonicalize().unwrap();
        let default_ws = tempdir(); // deliberately outside root
        let port = start_test_server_strict(default_ws, Some(root));
        let (status, _body) = get(port, "/family-status");
        assert_eq!(status, 200);
    }

    #[test]
    fn family_status_rejects_a_workspace_override_that_is_a_file_not_a_directory() {
        let default_ws = tempdir();
        let file_path = default_ws.join("not-a-directory.txt");
        std::fs::write(&file_path, b"just a file").unwrap();
        let port = start_test_server(default_ws);
        let (status, body) = get(
            port,
            &format!("/family-status?workspace={}", file_path.display()),
        );
        assert_eq!(status, 400);
        assert!(body.contains("not a directory"));
    }

    #[test]
    fn family_sync_reports_ready_for_a_functional_child() {
        let ws = tempdir();
        write_manifest(&ws, "HYDRA-UMC-PHYSICS-REPLICA", "functional");
        let port = start_test_server(ws);
        let (status, body) = get(port, "/family-sync");
        assert_eq!(status, 200);
        assert!(body.contains("\"Ready\""));
    }

    #[test]
    fn family_sync_rejects_a_scaffolding_child() {
        let ws = tempdir();
        write_manifest(&ws, "HYDRA-UMC-PHYSICS-REPLICA", "scaffolding");
        let port = start_test_server(ws);
        let (status, body) = get(port, "/family-sync");
        assert_eq!(status, 200);
        assert!(body.contains("ImmatureMaturity"));
        assert!(body.contains("\"allReady\":false"));
    }

    #[test]
    fn stats_reports_a_workspace_field() {
        let ws = tempdir();
        let port = start_test_server(ws);
        let (status, body) = get(port, "/stats");
        assert_eq!(status, 200);
        assert!(body.contains("\"workspace\""));
    }
    #[test]
    fn unknown_path_is_404() {
        let ws = tempdir();
        let port = start_test_server(ws);
        let (status, _) = get(port, "/nope");
        assert_eq!(status, 404);
    }

    const CERTIFY_TOKEN: &str = "a-certify-token-of-sixteen+";

    fn start_test_server_health(health_open: bool) -> u16 {
        let server = bind("127.0.0.1:0").expect("bind on an OS-assigned port must succeed");
        let port = server
            .server_addr()
            .to_ip()
            .expect("tiny_http always binds a real IP socket for an http:// server")
            .port();
        let workspace = tempdir();
        thread::spawn(move || {
            run_with_extras(
                server,
                workspace,
                None,
                None,
                1,
                None,
                None,
                None,
                None,
                Extras {
                    health_open,
                    ..Extras::default()
                },
            )
        });
        port
    }

    /// A token of HYDRA-UMC-SERVER signed with `key`, valid for ten minutes.
    fn server_token(key: &[u8], role: &str) -> String {
        fn b64(data: &[u8]) -> String {
            const TABLE: &[u8; 64] =
                b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
            let mut out = String::new();
            for chunk in data.chunks(3) {
                let n = chunk
                    .iter()
                    .enumerate()
                    .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
                for i in 0..=chunk.len() {
                    out.push(TABLE[((n >> (18 - 6 * i)) & 63) as usize] as char);
                }
            }
            out
        }
        let head = b64(br#"{"alg":"HS256","typ":"JWT"}"#);
        let exp = crate::server_identity::now_seconds() as u64 + 600;
        let body = b64(format!(r#"{{"username":"ana","role":"{role}","exp":{exp}}}"#).as_bytes());
        let mac = crate::hmac::hmac_sha256(key, format!("{head}.{body}").as_bytes());
        format!("{head}.{body}.{}", b64(&mac))
    }

    fn call_with_token(port: u16, method: &str, path: &str, token: Option<&str>) -> u16 {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect must succeed");
        let auth = token
            .map(|t| format!("Authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}Content-Length: 0\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        raw.lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }

    #[test]
    fn with_the_identity_of_the_server_nothing_is_open_and_a_viewer_only_reads() {
        let key = b"0123456789abcdef0123456789abcdef".to_vec();
        let server = bind("127.0.0.1:0").expect("bind on an OS-assigned port must succeed");
        let port = server
            .server_addr()
            .to_ip()
            .expect("tiny_http always binds a real IP socket for an http:// server")
            .port();
        let workspace = tempdir();
        let identity_key = Some(key.clone());
        thread::spawn(move || {
            run_with_extras(
                server,
                workspace,
                None,
                None,
                1,
                None,
                None,
                None,
                None,
                Extras {
                    health_open: true,
                    identity_key,
                    ..Extras::default()
                },
            )
        });
        for path in ["/family-status", "/metrics", "/health"] {
            assert_eq!(call_with_token(port, "GET", path, None), 401, "GET {path}");
            let viewer = server_token(&key, "viewer");
            assert_eq!(
                call_with_token(port, "GET", path, Some(viewer.as_str())),
                200,
                "GET {path} as a viewer"
            );
        }
        let viewer = server_token(&key, "viewer");
        assert_eq!(
            call_with_token(port, "POST", "/interlock/certify", Some(viewer.as_str())),
            401,
            "a viewer does not change anything"
        );
        let forged = server_token(b"another-key-of-more-than-32-characters!", "admin");
        assert_eq!(
            call_with_token(port, "GET", "/family-status", Some(forged.as_str())),
            401
        );
    }

    #[test]
    fn health_is_closed_by_default() {
        let port = start_test_server_health(false);
        assert_eq!(get(port, "/health").0, 404);
        // the plain server (no extras) behaves the same
        let port = start_test_server(tempdir());
        assert_eq!(get(port, "/health").0, 404);
    }

    #[test]
    fn open_health_names_the_service_and_the_version_on_loopback() {
        let port = start_test_server_health(true);
        let (status, body) = get(port, "/health");
        assert_eq!(status, 200);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(json["status"], "ok");
        assert_eq!(json["service"], "hydra-umc-twin");
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(json.as_object().unwrap().len(), 3);
    }

    fn start_certifying_server() -> u16 {
        let server = bind("127.0.0.1:0").expect("bind on an OS-assigned port must succeed");
        let port = server
            .server_addr()
            .to_ip()
            .expect("a real IP socket")
            .port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let ws = tempdir();
        thread::spawn(move || run_with_certifier(server, ws, None, Some(certifier)));
        port
    }

    fn post_certify(port: u16, extra_headers: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect must succeed");
        let request = format!(
            "POST /interlock/certify HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, resp_body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status: u16 = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, resp_body.to_string())
    }

    fn auth() -> String {
        format!("Authorization: Bearer {CERTIFY_TOKEN}\r\nContent-Type: application/json\r\n")
    }

    const REPORT: &str =
        r#"{"joint":"shoulder","position":0.5,"collision_imminent":false,"distance_m":0.4}"#;

    #[test]
    fn a_caller_with_the_token_gets_a_certificate_that_verifies() {
        let port = start_certifying_server();
        let (status, body) = post_certify(port, &auth(), REPORT);
        assert_eq!(status, 200, "{body}");
        let cert: crate::certificate::Certificate = serde_json::from_str(&body).unwrap();
        let signer = Signer::from_seed([7u8; 32]);
        let public = ed25519_dalek::VerifyingKey::from_bytes(
            &crate::certificate::decode_hex(&signer.public_key_hex())
                .unwrap()
                .try_into()
                .unwrap(),
        )
        .unwrap();
        assert!(cert.verifies_under(&public));
        assert_eq!((cert.joint.as_str(), cert.position), ("shoulder", 0.5));
        assert!(
            cert.issued_at_ms > 1_600_000_000_000,
            "milliseconds, not seconds"
        );
    }

    #[test]
    fn two_certificates_never_share_a_nonce() {
        let port = start_certifying_server();
        let a: crate::certificate::Certificate =
            serde_json::from_str(&post_certify(port, &auth(), REPORT).1).unwrap();
        let b: crate::certificate::Certificate =
            serde_json::from_str(&post_certify(port, &auth(), REPORT).1).unwrap();
        assert_ne!(a.nonce, b.nonce);
    }

    #[test]
    fn without_the_token_or_with_a_wrong_one_nothing_is_signed() {
        let port = start_certifying_server();
        assert_eq!(
            post_certify(port, "Content-Type: application/json\r\n", REPORT).0,
            401
        );
        assert_eq!(
            post_certify(port, "Authorization: Bearer wrong-token-of-sixteen+\r\nContent-Type: application/json\r\n", REPORT).0,
            401
        );
        assert_eq!(
            post_certify(
                port,
                "Authorization: Basic abc\r\nContent-Type: application/json\r\n",
                REPORT
            )
            .0,
            401
        );
    }

    #[test]
    fn a_browser_request_or_a_body_that_is_not_json_is_refused() {
        let port = start_certifying_server();
        assert_eq!(
            post_certify(
                port,
                &format!("{}Origin: http://localhost\r\n", auth()),
                REPORT
            )
            .0,
            403
        );
        assert_eq!(
            post_certify(
                port,
                &format!("Authorization: Bearer {CERTIFY_TOKEN}\r\nContent-Type: text/plain\r\n"),
                REPORT
            )
            .0,
            415
        );
    }

    #[test]
    fn malformed_and_unsignable_reports_are_400_and_oversized_is_413() {
        let port = start_certifying_server();
        assert_eq!(post_certify(port, &auth(), "not json").0, 400);
        assert_eq!(post_certify(port, &auth(), r#"{"joint":"j"}"#).0, 400);
        assert_eq!(
            post_certify(
                port,
                &auth(),
                r#"{"joint":"","position":1,"collision_imminent":false,"distance_m":1}"#
            )
            .0,
            400
        );
        assert_eq!(
            post_certify(
                port,
                &auth(),
                r#"{"joint":"j","position":1e999,"collision_imminent":false,"distance_m":1}"#
            )
            .0,
            400
        );
        let big = format!(
            r#"{{"joint":"{}","position":1,"collision_imminent":false,"distance_m":1}}"#,
            "j".repeat(5000)
        );
        assert_eq!(post_certify(port, &auth(), &big).0, 413);
    }

    #[test]
    fn a_server_without_a_key_answers_404_whatever_the_caller_holds() {
        let ws = tempdir();
        let port = start_test_server(ws);
        assert_eq!(post_certify(port, &auth(), REPORT).0, 404);
    }

    #[test]
    fn a_client_that_holds_a_connection_open_without_finishing_its_request_does_not_stop_the_others(
    ) {
        let workspace = tempdir();
        let port = start_test_server(workspace);
        // connect and send half a request line, never the rest: this connection is stuck for as long as it stays open
        let mut stuck = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stuck.write_all(b"GET /stats HT").unwrap();
        let mut other = Vec::new();
        for _ in 0..3 {
            let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream
                .set_read_timeout(Some(std::time::Duration::from_secs(10)))
                .unwrap();
            other.push(stream);
        }
        for stream in &mut other {
            stream
                .write_all(b"GET /stats HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .unwrap();
        }
        for stream in &mut other {
            let mut raw = String::new();
            stream
                .read_to_string(&mut raw)
                .expect("the other clients are answered while one is stuck");
            assert!(raw.starts_with("HTTP/1.1 200"), "{raw}");
        }
        drop(stuck);
    }

    fn start_test_server_with_health(workspace: PathBuf, route: HealthRoute) -> u16 {
        let server = bind("127.0.0.1:0").expect("bind on an OS-assigned port must succeed");
        let port = server.server_addr().to_ip().unwrap().port();
        thread::spawn(move || {
            run_with_options(
                server,
                workspace,
                None,
                None,
                DEFAULT_WORKERS,
                Some(route),
                None,
            )
        });
        port
    }

    #[test]
    fn the_health_route_is_off_unless_the_server_is_started_with_the_probes() {
        let port = start_test_server(tempdir());
        let (status, body) = get(port, "/family-health");
        assert_eq!(status, 404);
        assert!(body.contains("--health-probes"), "{body}");
    }

    #[test]
    fn the_health_route_reports_each_child_and_answers_from_the_cache_inside_the_window() {
        let ws = tempdir();
        // held by a listener that hangs up, so no other test of the run can be handed the port (see health.rs)
        let closed = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = l.local_addr().unwrap().to_string();
            std::thread::spawn(move || {
                for stream in l.incoming().flatten() {
                    drop(stream);
                }
            });
            addr
        };
        let route = HealthRoute::new(
            crate::health::HealthConfig {
                hil_bridge_addr: closed,
                timeout: std::time::Duration::from_millis(500),
                ..crate::health::HealthConfig::default()
            },
            60_000,
        );
        let port = start_test_server_with_health(ws.clone(), route);
        let (status, body) = get(port, "/family-health");
        assert_eq!(status, 200, "{body}");
        let first: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(first["allHealthy"], false);
        assert_eq!(first["cached"], false);
        let children = first["children"].as_array().unwrap();
        assert_eq!(children.len(), 3);
        assert_eq!(children[0]["probe"]["state"], "unreachable");
        assert_eq!(children[1]["probe"]["state"], "unreachable");
        assert_eq!(children[2]["probe"]["state"], "not_probed");
        let (_, again) = get(port, "/family-health");
        let second: serde_json::Value = serde_json::from_str(&again).unwrap();
        assert_eq!(second["cached"], true);
    }

    #[test]
    fn a_workspace_in_the_query_does_not_choose_what_the_probes_run() {
        let ws = tempdir();
        let elsewhere = tempdir();
        let route = HealthRoute::new(
            crate::health::HealthConfig {
                hil_bridge_addr: "127.0.0.1:1".to_string(),
                timeout: std::time::Duration::from_millis(300),
                ..crate::health::HealthConfig::default()
            },
            0,
        );
        let port = start_test_server_with_health(ws.clone(), route);
        let query = elsewhere
            .display()
            .to_string()
            .replace('\\', "%5C")
            .replace(':', "%3A");
        let (_, body) = get(port, &format!("/family-health?workspace={query}"));
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["workspace"], ws.display().to_string());
    }

    fn start_gated_server(max_age_ms: u64) -> u16 {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let ws = tempdir();
        thread::spawn(move || {
            run_with_options(
                server,
                ws,
                None,
                Some(certifier),
                DEFAULT_WORKERS,
                None,
                Some(max_age_ms),
            )
        });
        port
    }

    fn get_state(port: u16, extra_headers: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "GET /interlock/state HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Connection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, body.to_string())
    }

    fn post_state(port: u16, extra_headers: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "POST /interlock/state HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, resp) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, resp.to_string())
    }

    fn state_body(seq: u64) -> String {
        format!(
            r#"{{"joint":"shoulder","position":0.5,"seq":{seq},"stamp_ms":1700000000000,"source":"measured"}}"#
        )
    }

    #[test]
    fn the_state_routes_need_the_token_and_do_not_exist_without_a_certifier() {
        let port = start_certifying_server();
        assert_eq!(
            post_state(port, "Content-Type: application/json\r\n", &state_body(1)).0,
            401
        );
        assert_eq!(get_state(port, "").0, 401);
        let wrong =
            "Authorization: Bearer not-the-token-at-all\r\nContent-Type: application/json\r\n";
        assert_eq!(post_state(port, wrong, &state_body(1)).0, 401);
        let ws = tempdir();
        let port = start_test_server(ws);
        assert_eq!(post_state(port, &auth(), &state_body(1)).0, 404);
        assert_eq!(get_state(port, "").0, 404);
    }

    #[test]
    fn a_state_report_is_stored_listed_and_a_stale_one_is_a_409() {
        let port = start_certifying_server();
        let (status, body) = post_state(port, &auth(), &state_body(3));
        assert_eq!(status, 200, "{body}");
        let (status, body) = post_state(port, &auth(), &state_body(3));
        assert_eq!(status, 409, "{body}");
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["last_seq"], 3);
        let (status, body) = post_state(port, &auth(), &state_body(4));
        assert_eq!(status, 200, "{body}");
        let (status, body) = get_state(port, &format!("Authorization: Bearer {CERTIFY_TOKEN}\r\n"));
        assert_eq!(status, 200, "{body}");
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(parsed["joints"][0]["joint"], "shoulder");
        assert_eq!(parsed["joints"][0]["seq"], 4);
        assert!(parsed["joints"][0]["age_ms"].is_u64());
        assert!(parsed["requireFreshStateMs"].is_null());
    }

    #[test]
    fn malformed_state_reports_are_400_and_a_browser_post_is_refused() {
        let port = start_certifying_server();
        assert_eq!(post_state(port, &auth(), "not json").0, 400);
        let bad_source = state_body(1).replace("measured", "guessed");
        assert_eq!(post_state(port, &auth(), &bad_source).0, 400);
        let nan_name = state_body(1).replace("shoulder", "");
        assert_eq!(post_state(port, &auth(), &nan_name).0, 400);
        let origin = format!("{}Origin: http://localhost\r\n", auth());
        assert_eq!(post_state(port, &origin, &state_body(1)).0, 403);
        assert_eq!(
            post_state(
                port,
                &format!("Authorization: Bearer {CERTIFY_TOKEN}\r\n"),
                &state_body(1)
            )
            .0,
            415
        );
    }

    #[test]
    fn without_the_switch_a_certificate_is_signed_whether_or_not_the_joint_was_reported() {
        let port = start_certifying_server();
        let (status, body) = post_certify(port, &auth(), REPORT);
        assert_eq!(status, 200, "{body}");
    }

    #[test]
    fn with_the_switch_a_joint_the_twin_cannot_see_is_not_certified() {
        let port = start_gated_server(60_000);
        let (status, body) = post_certify(port, &auth(), REPORT);
        assert_eq!(status, 409, "{body}");
        assert!(body.contains("no state report"), "{body}");
        assert_eq!(post_state(port, &auth(), &state_body(1)).0, 200);
        let (status, body) = post_certify(port, &auth(), REPORT);
        assert_eq!(status, 200, "{body}");
        // another joint is still unseen
        let other = REPORT.replace("shoulder", "elbow");
        assert_eq!(post_certify(port, &auth(), &other).0, 409);
    }

    #[test]
    fn with_the_switch_an_old_state_report_stops_the_certificates() {
        let port = start_gated_server(50);
        assert_eq!(post_state(port, &auth(), &state_body(1)).0, 200);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let (status, body) = post_certify(port, &auth(), REPORT);
        assert_eq!(status, 409, "{body}");
        assert!(body.contains("ms old"), "{body}");
        assert_eq!(post_state(port, &auth(), &state_body(2)).0, 200);
        assert_eq!(post_certify(port, &auth(), REPORT).0, 200);
    }

    // ---- POST /predict/collision (see collision.rs) ----

    const PLANAR_URDF: &str = r#"<robot name="planar">
      <link name="base"/><link name="l1"/><link name="l2"/><link name="tool"/>
      <joint name="shoulder" type="revolute"><parent link="base"/><child link="l1"/>
        <axis xyz="0 0 1"/><limit lower="-3.1" upper="3.1" effort="10" velocity="2"/></joint>
      <joint name="elbow" type="revolute"><parent link="l1"/><child link="l2"/>
        <origin xyz="1 0 0"/><axis xyz="0 0 1"/><limit lower="-3.1" upper="3.1" effort="10" velocity="2"/></joint>
      <joint name="tip" type="fixed"><parent link="l2"/><child link="tool"/>
        <origin xyz="1 0 0"/></joint>
    </robot>"#;
    const PRESS_ZONES: &str = r#"{"zones":[{"id":"press","level":"danger","min":{"x":1.9,"y":-0.2,"z":-0.2},"max":{"x":2.2,"y":0.2,"z":0.2}}]}"#;
    const SIZES: &str = r#"{"link_radius_m":0.05,"tool_extent_m":0.05}"#;

    fn raw_request(port: u16, request: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, body) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, body.to_string())
    }

    fn post_predict(port: u16, extra_headers: &str, body: &str) -> (u16, String) {
        raw_request(
            port,
            &format!(
                "POST /predict/collision HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            ),
        )
    }

    fn collision_files(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
        let dir = tempdir().join(tag);
        std::fs::create_dir_all(&dir).unwrap();
        let (urdf, zones, config) = (
            dir.join("arm.urdf"),
            dir.join("zones.json"),
            dir.join("sizes.json"),
        );
        std::fs::write(&urdf, PLANAR_URDF).unwrap();
        std::fs::write(&zones, PRESS_ZONES).unwrap();
        std::fs::write(&config, SIZES).unwrap();
        (urdf, zones, config)
    }

    fn sibling_binary() -> Option<PathBuf> {
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        // only a binary that already knows the command counts
        crate::health::built_binary(&workspace).filter(|bin| {
            std::process::Command::new(bin)
                .arg("predict-collision")
                .output()
                .map(|o| String::from_utf8_lossy(&o.stderr).contains("predict-collision:"))
                .unwrap_or(false)
        })
    }

    fn start_predicting_server(binary: PathBuf, tag: &str) -> u16 {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let (urdf, zones, config) = collision_files(tag);
        let route = crate::collision::CollisionRoute::new(
            binary,
            urdf,
            zones,
            config,
            std::time::Duration::from_millis(5000),
            8,
        );
        let ws = tempdir();
        thread::spawn(move || {
            run_with_collision(
                server,
                ws,
                None,
                Some(certifier),
                DEFAULT_WORKERS,
                None,
                None,
                Some(route),
            )
        });
        port
    }

    #[test]
    fn characterization_without_the_switch_the_prediction_path_is_an_ordinary_post_path() {
        // a plain server and a server that signs: the path answers like any other POST path, 405, and nothing else changed
        let plain = start_test_server(tempdir());
        assert_eq!(post_predict(plain, "", "{}").0, 405);
        let signing = start_certifying_server();
        assert_eq!(post_predict(signing, &auth(), r#"{"states":[{}]}"#).0, 405);
        // the interlock routes and the read-only routes are as before
        assert_eq!(post_certify(signing, &auth(), REPORT).0, 200);
        assert_eq!(get(signing, "/stats").0, 200);
        assert_eq!(get(signing, "/predict/collision").0, 404);
    }

    #[test]
    fn the_prediction_needs_the_token_and_refuses_browsers_and_bad_bodies() {
        let port = start_predicting_server(PathBuf::from("not-needed-here"), "guards");
        let json = "Content-Type: application/json\r\n";
        assert_eq!(post_predict(port, json, r#"{"states":[{}]}"#).0, 401);
        assert_eq!(
            post_predict(
                port,
                &format!("Authorization: Bearer wrong-token-wrong-token\r\n{json}"),
                r#"{"states":[{}]}"#
            )
            .0,
            401
        );
        assert_eq!(
            post_predict(
                port,
                &format!("Origin: http://localhost\r\n{}", auth()),
                r#"{"states":[{}]}"#
            )
            .0,
            403
        );
        assert_eq!(post_predict(port, &auth(), "nope").0, 400);
        assert_eq!(post_predict(port, &auth(), r#"{"states":[]}"#).0, 400);
        let nine = format!(r#"{{"states":[{}]}}"#, ["{}"; 9].join(","));
        assert_eq!(post_predict(port, &auth(), &nine).0, 400);
        let big = format!(r#"{{"states":[{{"j":1}}],"pad":"{}"}}"#, "x".repeat(70_000));
        assert_eq!(post_predict(port, &auth(), &big).0, 413);
        // GET on the path is still not a route
        assert_eq!(get(port, "/predict/collision").0, 404);
    }

    #[test]
    fn an_old_report_does_not_complete_a_state_that_leaves_the_joint_out() {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let (urdf, zones, config) = collision_files("stale-base");
        let mut route = crate::collision::CollisionRoute::new(
            PathBuf::from("definitely-not-a-binary-9f2c"),
            urdf,
            zones,
            config,
            std::time::Duration::from_millis(5000),
            8,
        );
        assert_eq!(
            route.base_max_age,
            Some(std::time::Duration::from_millis(2000)),
            "the default limit"
        );
        route.base_max_age = Some(std::time::Duration::from_millis(50));
        let ws = tempdir();
        thread::spawn(move || {
            run_with_collision(
                server,
                ws,
                None,
                Some(certifier),
                DEFAULT_WORKERS,
                None,
                None,
                Some(route),
            )
        });
        let report = r#"{"joint":"shoulder","position":0.5,"seq":1,"stamp_ms":1700000000000,"source":"measured"}"#;
        assert_eq!(post_state(port, &auth(), report).0, 200);
        thread::sleep(std::time::Duration::from_millis(150));
        let (status, body) = post_predict(port, &auth(), r#"{"states":[{"elbow":0}]}"#);
        assert_eq!(status, 422, "{body}");
        assert!(body.contains("joint shoulder"), "{body}");
        // with the position in every state the old report is not used: the prediction goes on to the child (here missing)
        let (status, body) =
            post_predict(port, &auth(), r#"{"states":[{"shoulder":0,"elbow":0}]}"#);
        assert_eq!(status, 502, "{body}");
    }

    #[test]
    fn a_child_that_cannot_run_is_a_502_never_a_clear_answer() {
        let port = start_predicting_server(PathBuf::from("definitely-not-a-binary-9f2c"), "norun");
        let (status, body) =
            post_predict(port, &auth(), r#"{"states":[{"shoulder":0,"elbow":0}]}"#);
        assert_eq!(status, 502, "{body}");
        assert!(!body.contains("\"collision\":false"), "{body}");
    }

    #[test]
    fn with_the_real_physics_replica_the_trajectory_is_predicted_and_the_reports_fill_the_gaps() {
        let Some(binary) = sibling_binary() else {
            eprintln!("skipped: HYDRA-UMC-PHYSICS-REPLICA with predict-collision is not built next to this repository");
            return;
        };
        let port = start_predicting_server(binary, "real");
        // the tool of the straight arm is at (2, 0, 0), inside the press
        let (status, body) =
            post_predict(port, &auth(), r#"{"states":[{"shoulder":0,"elbow":0}]}"#);
        assert_eq!(status, 200, "{body}");
        let answer: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(answer["collision"], true);
        assert_eq!(answer["level"], "danger");
        assert_eq!(answer["hits"][0]["zone"], "press");
        assert_eq!(answer["reported_joints"], 0);
        // swung out of the way: clear
        let (status, body) = post_predict(
            port,
            &auth(),
            r#"{"states":[{"shoulder":1.5,"elbow":0},{"shoulder":2.0,"elbow":0}]}"#,
        );
        assert_eq!(status, 200, "{body}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap()["collision"],
            false
        );
        // a joint left out and never reported is a 422, not zero
        let (status, body) = post_predict(port, &auth(), r#"{"states":[{"shoulder":0}]}"#);
        assert_eq!(status, 422, "{body}");
        assert!(body.contains("elbow"), "{body}");
        // the bridge reports where the real joints are; now the request can name only what moves
        for joint in ["shoulder", "elbow"] {
            let report = format!(
                r#"{{"joint":"{joint}","position":0.0,"seq":1,"stamp_ms":1700000000000,"source":"measured"}}"#
            );
            assert_eq!(post_state(port, &auth(), &report).0, 200);
        }
        let (status, body) = post_predict(port, &auth(), r#"{"states":[{}]}"#);
        assert_eq!(status, 200, "{body}");
        let answer: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(answer["collision"], true);
        assert_eq!(answer["reported_joints"], 2);
        // an unknown joint name in a request is the refusal of the child
        let (status, _) = post_predict(port, &auth(), r#"{"states":[{"wrist":1}]}"#);
        assert_eq!(status, 422);
    }

    // --- the simulated robot (`--sim-config`) ---------------------------------------------------------------------------------------------

    const SIM_MODEL: &str = r#"{"joints":[
        {"name":"shoulder","lower":-2.0,"upper":2.0,"max_velocity":1.0,"max_acceleration":5.0},
        {"name":"elbow","lower":-1.5,"upper":1.5,"max_velocity":2.0,"max_acceleration":10.0,"initial":0.5}
    ]}"#;

    fn start_sim_server() -> u16 {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let sim = SimRoute::new(&crate::dynamics::SimConfig::parse(SIM_MODEL).unwrap(), None);
        let ws = tempdir();
        thread::spawn(move || {
            run_with_sim(
                server,
                ws,
                None,
                Some(certifier),
                DEFAULT_WORKERS,
                None,
                None,
                None,
                Some(sim),
            )
        });
        port
    }

    fn sim_post(port: u16, path: &str, extra_headers: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, resp) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, resp.to_string())
    }

    fn sim_get(port: u16, path: &str, extra_headers: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra_headers}Connection: close\r\n\r\n"
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        let (headers, resp) = raw.split_once("\r\n\r\n").unwrap_or((raw.as_str(), ""));
        let status = headers
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        (status, resp.to_string())
    }

    fn bearer() -> String {
        format!("Authorization: Bearer {CERTIFY_TOKEN}\r\n")
    }

    fn joint_of(body: &str, name: &str) -> serde_json::Value {
        let answer: serde_json::Value = serde_json::from_str(body).unwrap();
        answer["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["joint"] == name)
            .unwrap_or_else(|| panic!("{name} is not in {body}"))
            .clone()
    }

    #[test]
    fn the_simulation_routes_do_not_exist_without_the_model_and_need_the_token_with_it() {
        let plain = start_certifying_server();
        assert_eq!(sim_get(plain, "/sim/state", &bearer()).0, 404);
        assert_eq!(sim_post(plain, "/sim/step", &auth(), "{}").0, 405);

        let port = start_sim_server();
        assert_eq!(sim_get(port, "/sim/state", "").0, 401);
        assert_eq!(
            sim_post(
                port,
                "/sim/step",
                "Content-Type: application/json\r\n",
                "{}"
            )
            .0,
            401
        );
        assert_eq!(
            sim_post(
                port,
                "/sim/command",
                "Content-Type: application/json\r\n",
                "{}"
            )
            .0,
            401
        );
        assert_eq!(sim_get(port, "/sim/state", &bearer()).0, 200);
    }

    #[test]
    fn a_command_moves_the_simulated_joint_over_time_and_the_twin_follows_it_as_simulated() {
        let port = start_sim_server();
        let (status, body) = sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"shoulder","position":1.0}"#,
        );
        assert_eq!(status, 200, "{body}");
        assert!(body.contains("\"clamped\":false"));

        // nothing has moved yet: the order is not an instant
        let (_, state) = sim_get(port, "/sim/state", &bearer());
        assert_eq!(joint_of(&state, "shoulder")["position"], 0.0);
        assert_eq!(joint_of(&state, "shoulder")["target"], 1.0);

        let (status, step) = sim_post(port, "/sim/step", &auth(), r#"{"seconds":0.1}"#);
        assert_eq!(status, 200, "{step}");
        let partway = joint_of(&step, "shoulder")["position"].as_f64().unwrap();
        assert!(partway > 0.0 && partway < 1.0, "{partway}");
        assert_eq!(joint_of(&step, "shoulder")["moving"], true);

        // the joints of the model are in the store of the joints, as simulated, and the elbow was there from the start
        let (_, reports) = get_state(port, &bearer());
        let reports: serde_json::Value = serde_json::from_str(&reports).unwrap();
        let shoulder = reports["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["joint"] == "shoulder")
            .unwrap();
        assert_eq!(shoulder["source"], "simulated");
        assert_eq!(shoulder["position"].as_f64().unwrap(), partway);
        assert!(reports["joints"]
            .as_array()
            .unwrap()
            .iter()
            .any(|j| j["joint"] == "elbow" && j["position"] == 0.5));

        // and in the end it is where it was sent
        let (_, done) = sim_post(port, "/sim/step", &auth(), r#"{"seconds":5}"#);
        assert_eq!(joint_of(&done, "shoulder")["position"], 1.0);
        assert_eq!(joint_of(&done, "shoulder")["moving"], false);
    }

    fn metric_value(text: &str, series: &str) -> f64 {
        text.lines()
            .find_map(|l| l.strip_prefix(series).and_then(|r| r.trim().parse().ok()))
            .unwrap_or_else(|| panic!("{series} is not in the metrics"))
    }

    #[test]
    fn the_metrics_are_prometheus_text_with_the_counters_of_the_service_and_no_secret() {
        let port = start_sim_server();
        // no token is asked: it is numbers about the service only, like /stats
        let (status, first) = get(port, "/metrics");
        assert_eq!(status, 200, "{first}");
        crate::metrics::tests::assert_valid_exposition(&first);
        assert!(first.contains("hydra_umc_twin_up 1"));
        assert!(first.contains("hydra_umc_twin_sim_joints 2"));
        assert!(!first.contains(CERTIFY_TOKEN));

        // the counters follow what the service does
        assert_eq!(sim_get(port, "/sim/state", "").0, 401);
        sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"shoulder","position":1.0}"#,
        );
        sim_post(port, "/sim/step", &auth(), r#"{"seconds":0.5}"#);
        post_state(port, &auth(), &state_body(1));
        post_state(port, &auth(), &state_body(1));
        let (_, second) = get(port, "/metrics");
        crate::metrics::tests::assert_valid_exposition(&second);
        assert!(
            metric_value(&second, "hydra_umc_twin_requests_total")
                >= metric_value(&first, "hydra_umc_twin_requests_total") + 6.0
        );
        assert!(metric_value(&second, "hydra_umc_twin_unauthorized_total") >= 1.0);
        assert!(metric_value(&second, "hydra_umc_twin_sim_commands_total") >= 1.0);
        assert!(metric_value(&second, "hydra_umc_twin_sim_steps_total") >= 1.0);
        assert!(metric_value(&second, "hydra_umc_twin_state_reports_accepted_total") >= 1.0);
        assert!(metric_value(&second, "hydra_umc_twin_state_reports_refused_total") >= 1.0);
        assert!(metric_value(&second, "hydra_umc_twin_sim_clock_seconds") >= 0.5);
        // the sim reported its two joints as simulated (the one reported by hand has the name of one of them)
        assert!(metric_value(&second, "hydra_umc_twin_joints_tracked") >= 2.0);
    }

    #[test]
    fn the_metrics_have_no_simulation_series_without_a_simulated_robot() {
        let port = start_certifying_server();
        let (status, text) = get(port, "/metrics");
        assert_eq!(status, 200);
        assert!(!text.contains("hydra_umc_twin_sim_"));
    }

    #[test]
    fn the_simulated_joint_is_followed_even_after_a_report_of_the_bridge_with_a_later_sequence() {
        let port = start_sim_server();
        // the bridge reports what it ordered, with a sequence made from the clock (here far ahead of it)
        let ahead = r#"{"joint":"shoulder","position":1.0,"seq":9999999999999,"stamp_ms":1700000000000,"source":"commanded"}"#;
        assert_eq!(post_state(port, &auth(), ahead).0, 200);
        sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"shoulder","position":1.0}"#,
        );
        sim_post(port, "/sim/step", &auth(), r#"{"seconds":5}"#);
        let (_, reports) = get_state(port, &bearer());
        let reports: serde_json::Value = serde_json::from_str(&reports).unwrap();
        let shoulder = reports["joints"]
            .as_array()
            .unwrap()
            .iter()
            .find(|j| j["joint"] == "shoulder")
            .unwrap();
        assert_eq!(shoulder["source"], "simulated");
        assert_eq!(shoulder["position"], 1.0);
        assert!(shoulder["seq"].as_u64().unwrap() > 9_999_999_999_999);
    }

    #[test]
    fn a_stop_order_brakes_the_simulated_joint_where_it_can() {
        let port = start_sim_server();
        sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"shoulder","position":2.0}"#,
        );
        let (_, moving) = sim_post(port, "/sim/step", &auth(), r#"{"seconds":0.5}"#);
        let at = joint_of(&moving, "shoulder")["position"].as_f64().unwrap();
        let (status, body) = sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"shoulder","stop":true}"#,
        );
        assert_eq!(status, 200, "{body}");
        let (_, done) = sim_post(port, "/sim/step", &auth(), r#"{"seconds":5}"#);
        let end = joint_of(&done, "shoulder")["position"].as_f64().unwrap();
        assert!(end > at && end < 2.0, "{at} -> {end}");
        assert_eq!(joint_of(&done, "shoulder")["moving"], false);
        // a position and a stop together, or neither, are not an order
        assert_eq!(
            sim_post(
                port,
                "/sim/command",
                &auth(),
                r#"{"joint":"shoulder","position":1,"stop":true}"#
            )
            .0,
            400
        );
        assert_eq!(
            sim_post(port, "/sim/command", &auth(), r#"{"joint":"shoulder"}"#).0,
            400
        );
    }

    #[test]
    fn the_simulated_joint_keeps_to_its_travel_and_refuses_what_makes_no_sense() {
        let port = start_sim_server();
        let (status, body) = sim_post(
            port,
            "/sim/command",
            &auth(),
            r#"{"joint":"elbow","position":9}"#,
        );
        assert_eq!(status, 200, "{body}");
        assert!(
            body.contains("\"clamped\":true") && body.contains("1.5"),
            "{body}"
        );
        let (_, done) = sim_post(port, "/sim/step", &auth(), r#"{"seconds":10}"#);
        assert_eq!(joint_of(&done, "elbow")["position"], 1.5);

        assert_eq!(
            sim_post(
                port,
                "/sim/command",
                &auth(),
                r#"{"joint":"wrist","position":0}"#
            )
            .0,
            400
        );
        assert_eq!(
            sim_post(port, "/sim/command", &auth(), r#"{"joint":"elbow"}"#).0,
            400
        );
        assert_eq!(
            sim_post(
                port,
                "/sim/command",
                &auth(),
                r#"{"joint":"elbow","position":0,"extra":1}"#
            )
            .0,
            400
        );
        assert_eq!(
            sim_post(port, "/sim/step", &auth(), r#"{"seconds":-1}"#).0,
            400
        );
        assert_eq!(
            sim_post(port, "/sim/step", &auth(), r#"{"seconds":3600}"#).0,
            400
        );
        assert_eq!(
            sim_post(port, "/sim/step", &auth(), r#"{"seconds":"soon"}"#).0,
            400
        );
        // a step with no body is the default small one
        assert_eq!(sim_post(port, "/sim/step", &auth(), "").0, 200);
    }

    /// Starts a POST whose announced body never arrives.
    fn stuck(port: u16, announced: &str) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let head = format!(
            "POST /interlock/state HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {announced}\r\n\r\n"
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream
    }

    /// The first line of the answer to a GET, or nothing when none came in time.
    fn answers(port: u16, path: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(std::time::Duration::from_secs(20)))
            .unwrap();
        let head = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream.write_all(head.as_bytes()).unwrap();
        let mut first = [0u8; 12];
        match stream.read_exact(&mut first) {
            Ok(()) => String::from_utf8_lossy(&first).into_owned(),
            Err(_) => String::new(),
        }
    }

    fn start_one_worker_server() -> u16 {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let ws = tempdir();
        thread::spawn(move || run_with_workers(server, ws, None, Some(certifier), 1));
        port
    }

    #[test]
    fn a_body_announced_as_enormous_does_not_take_the_server_down() {
        let port = start_one_worker_server();
        drop(stuck(port, "1000000000000000"));
        thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(answers(port, "/stats"), "HTTP/1.1 200");
    }

    #[test]
    fn bodies_that_never_arrive_do_not_keep_the_other_callers_waiting() {
        let port = start_one_worker_server();
        let _held: Vec<TcpStream> = (0..THREADS_PER_WORKER - 1)
            .map(|_| stuck(port, "2000"))
            .collect();
        thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(answers(port, "/stats"), "HTTP/1.1 200");
    }

    #[test]
    fn the_health_check_answers_when_every_thread_of_the_pool_is_held() {
        let port = start_one_worker_server();
        let _held: Vec<TcpStream> = (0..THREADS_PER_WORKER * 2)
            .map(|_| stuck(port, "2000"))
            .collect();
        thread::sleep(std::time::Duration::from_millis(200));
        // closed by default: the answer is a 404, and it comes
        assert_eq!(answers(port, "/health"), "HTTP/1.1 404");
    }

    #[test]
    fn a_body_that_arrives_too_slowly_is_given_up() {
        struct Drip;
        impl std::io::Read for Drip {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                thread::sleep(std::time::Duration::from_millis(20));
                out[0] = b' ';
                Ok(1)
            }
        }
        let error =
            read_within(&mut Drip, 1 << 20, std::time::Duration::from_millis(60)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
    }

    fn missing_child_route(tag: &str) -> crate::collision::CollisionRoute {
        let (urdf, zones, config) = collision_files(tag);
        crate::collision::CollisionRoute::new(
            PathBuf::from("definitely-not-a-binary-9f2c"),
            urdf,
            zones,
            config,
            std::time::Duration::from_millis(5000),
            8,
        )
    }

    #[test]
    fn one_state_is_checked_from_where_the_robot_is() {
        let context = Context {
            workspace: tempdir(),
            strict_root: None,
            certifier: None,
            health: None,
            states: Default::default(),
            state_max_age_ms: None,
            collision: None,
            sim: None,
            extras: Extras::default(),
        };
        let route = missing_child_route("with-start");
        let target = std::collections::BTreeMap::from([("shoulder".to_string(), 2.0)]);
        let mut states = vec![target.clone()];
        assert!(!with_start(&context, &route, &mut states).1);
        assert_eq!(states.len(), 1);
        context
            .states
            .lock()
            .unwrap()
            .accept(
                serde_json::from_str(r#"{"joint":"shoulder","position":0.0,"seq":1,"stamp_ms":1,"source":"measured"}"#).unwrap(),
                std::time::Instant::now(),
            )
            .unwrap();
        assert!(with_start(&context, &route, &mut states).1);
        assert_eq!(states.len(), 2);
        assert_eq!(states[0]["shoulder"], 0.0);
        assert_eq!(states[1], target);
    }

    #[test]
    fn a_report_of_a_clear_way_is_not_signed_when_the_prediction_cannot_confirm_it() {
        let server = bind("127.0.0.1:0").expect("bind");
        let port = server.server_addr().to_ip().expect("ip").port();
        let certifier = Certifier {
            signer: Signer::from_seed([7u8; 32]),
            token: CERTIFY_TOKEN.to_string(),
        };
        let route = missing_child_route("own-prediction");
        let ws = tempdir();
        thread::spawn(move || {
            run_with_collision(
                server,
                ws,
                None,
                Some(certifier),
                DEFAULT_WORKERS,
                None,
                None,
                Some(route),
            )
        });
        let clear =
            r#"{"joint":"shoulder","position":1.0,"collision_imminent":false,"distance_m":0.5}"#;
        let (status, body) = post_certify(port, &auth(), clear);
        assert_eq!(status, 502, "{body}");
        // the cautious report needs no confirmation
        let (status, body) = post_certify(port, &auth(), &clear.replace("false", "true"));
        assert_eq!(status, 200, "{body}");
    }

    #[test]
    fn a_commanded_position_is_not_enough_to_certify_unless_it_is_accepted() {
        for (accept_commanded, wanted) in [(false, 409), (true, 200)] {
            let server = bind("127.0.0.1:0").expect("bind");
            let port = server.server_addr().to_ip().expect("ip").port();
            let certifier = Certifier {
                signer: Signer::from_seed([7u8; 32]),
                token: CERTIFY_TOKEN.to_string(),
            };
            let ws = tempdir();
            thread::spawn(move || {
                run_with_extras(
                    server,
                    ws,
                    None,
                    Some(certifier),
                    DEFAULT_WORKERS,
                    None,
                    Some(60_000),
                    None,
                    None,
                    Extras {
                        accept_commanded,
                        ..Extras::default()
                    },
                )
            });
            let report =
                r#"{"joint":"shoulder","position":1.0,"seq":1,"stamp_ms":1,"source":"commanded"}"#;
            assert_eq!(post_state(port, &auth(), report).0, 200);
            let risk = r#"{"joint":"shoulder","position":1.0,"collision_imminent":false,"distance_m":0.5}"#;
            let (status, body) = post_certify(port, &auth(), risk);
            assert_eq!(status, wanted, "{body}");
        }
    }
}
