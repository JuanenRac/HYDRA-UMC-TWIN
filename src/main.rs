// =============================================================================
// HYDRA-UMC-TWIN - src/main.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0 - see LICENSE
// =============================================================================
//! Entry point for HYDRA-UMC-TWIN.
//!
//! Bare invocation (no arguments) is unchanged: prints identity, version
//! and role, exits 0.
//!
//! The real `family-status` subcommand runs this project's actual v0
//! readiness check - honest for an integration hub that runs no physics
//! or rendering engine itself yet. See `manifest.rs`/`family.rs` for what
//! "real" means here, and their own module docs for what is still out of
//! scope (the real Bevy engine and physics backend).

mod certificate;
mod collision;
mod contract;
mod coupled;
mod drift;
mod dryrun;
mod dynamics;
mod family;
mod health;
#[allow(dead_code)] // only the HMAC of the signed token is used
mod hmac;
mod host_guard;
mod joint_state;
mod manifest;
mod metrics;
mod poses;
mod schema;
mod server;
mod server_identity;
#[cfg(test)]
mod simulation_bench;
#[cfg(test)]
mod test_cert;
mod twincfg;
mod uav;
// the transport profile and the replayed claim of a controller are for the callers that wire a simulator
#[allow(dead_code)]
mod verify;
// the sweep runs the synthetic scenario from the command line; a caller with its own scenario uses the library directly
#[allow(dead_code)]
mod sweep;
mod synthetic;
mod ws;

use contract::SyncReadiness;
use family::FamilySyncOutcome;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

const PROJECT_NAME: &str = "HYDRA-UMC-TWIN";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const ROLE: &str =
    "Digital Twin integration hub: family readiness and state-sync contract for PHYSICS-REPLICA, HIL-BRIDGE and SYNTHETIC-DATA-GEN (physics engine planned).";

/// The options of `serve` that take a value, and the ones that do not.
const SERVE_VALUES: &[&str] = &[
    "--addr",
    "--certify-token-file",
    "--collision-base-max-age-ms",
    "--collision-config",
    "--collision-max-states",
    "--collision-timeout-ms",
    "--collision-urdf",
    "--collision-zones",
    "--health-cache-ms",
    "--hil-bridge-addr",
    "--identity-key-file",
    "--physics-replica-bin",
    "--port",
    "--report-token-file",
    "--require-fresh-state-ms",
    "--signing-key-file",
    "--sim-config",
    "--sim-tick-ms",
    "--strict-workspace-root",
    "--timeout-ms",
    "--twin-config",
    "--workers",
    "--workspace",
];
const SERVE_SWITCHES: &[&str] = &[
    "--accept-commanded-state",
    "--allow-any-workspace",
    "--collision-predict",
    "--drift",
    "--drift-datalake",
    "--dryrun",
    "--health-open",
    "--health-probes",
    "--poses",
    "--report-token-only",
    "--uav-input",
    "--ws",
];

/// What is wrong with the arguments of `command`, if anything: a misspelled option must not leave a protection off in silence.
fn argument_problem(command: &str, args: &[String]) -> Option<String> {
    let (values, switches, positionals): (&[&str], &[&str], usize) = match command {
        "family-status" | "family-sync" => (&["--workspace"], &[], 0),
        "family-health" => (
            &[
                "--workspace",
                "--hil-bridge-addr",
                "--physics-replica-bin",
                "--timeout-ms",
            ],
            &[],
            0,
        ),
        "validate-state" => (&[], &[], 1),
        "serve" => (SERVE_VALUES, SERVE_SWITCHES, 0),
        "keygen" => (&["--key-file"], &[], 0),
        "verify-grasp" => (&["--config", "--check"], &[], 1),
        // `sweep` reads its own arguments and prints its usage for any other
        "sweep" => return None,
        _ => return Some(format!("unknown command {command}")),
    };
    let mut seen_positionals = 0;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if values.contains(&arg.as_str()) {
            if rest.next().is_none_or(|value| value.starts_with("--")) {
                return Some(format!("{arg} needs a value"));
            }
        } else if !switches.contains(&arg.as_str()) {
            if arg.starts_with('-') || seen_positionals == positionals {
                return Some(format!("{command} does not take the argument {arg}"));
            }
            seen_positionals += 1;
        }
    }
    None
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn find_flag(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

/// The real sibling-checkout layout this whole ecosystem already uses:
/// every repo is a sibling directory under one workspace folder. Since
/// `run.sh`/`run.bat` `cd` into this repo's own directory before running
/// the binary, the current directory's parent is that workspace by
/// default.
fn default_workspace() -> PathBuf {
    env::current_dir()
        .ok()
        .and_then(|d| d.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn run_family_status(args: &[String]) -> ExitCode {
    let workspace: PathBuf = find_flag(args, "--workspace")
        .map(PathBuf::from)
        .unwrap_or_else(default_workspace);

    println!(
        "Digital Twin family status (workspace: {}):",
        workspace.display()
    );

    let statuses = family::check_family_status(&workspace);
    for status in &statuses {
        if status.is_present() {
            let m = status.manifest.as_ref().unwrap();
            println!(
                "  {}: v{}, maturity={}, role={}",
                status.name, m.version, m.maturity, m.role
            );
        } else if let Some(problem) = &status.problem {
            println!("  {}: UNUSABLE - {}", status.name, problem);
        } else {
            println!(
                "  {}: NOT FOUND (expected at {})",
                status.name,
                workspace.join(&status.name).display()
            );
        }
    }
    println!();
    if statuses.iter().all(|s| s.is_present()) {
        println!("All {} children present.", statuses.len());
        ExitCode::SUCCESS
    } else {
        println!(
            "Some children are missing or unusable - see the NOT FOUND and UNUSABLE lines above."
        );
        ExitCode::from(1)
    }
}

fn run_validate_state(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        eprintln!("usage: hydra-umc-twin validate-state <state.json>");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("[twin] cannot read {path}: {error}");
            return ExitCode::from(2);
        }
    };
    let state: serde_json::Value = match serde_json::from_str(&text) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("[twin] {path} is not JSON: {error}");
            return ExitCode::from(2);
        }
    };
    let problems = schema::state_problems(&state);
    if problems.is_empty() {
        let source = state.get("source").and_then(|v| v.as_str()).unwrap_or("?");
        println!("TWIN_STATE=PASS source={source}");
        ExitCode::SUCCESS
    } else {
        for problem in &problems {
            println!("  {problem}");
        }
        println!("TWIN_STATE=FAIL problems={}", problems.len());
        ExitCode::from(1)
    }
}

fn run_family_sync(args: &[String]) -> ExitCode {
    let workspace: PathBuf = find_flag(args, "--workspace")
        .map(PathBuf::from)
        .unwrap_or_else(default_workspace);

    println!(
        "Digital Twin family sync contract (workspace: {}):",
        workspace.display()
    );

    let statuses = family::assess_family_sync(&workspace);
    for status in &statuses {
        match &status.outcome {
            FamilySyncOutcome::Missing => {
                println!("  {}: MISSING (not checked out)", status.name);
            }
            FamilySyncOutcome::Unusable { reason } => {
                println!("  {}: UNUSABLE - {reason}", status.name);
            }
            FamilySyncOutcome::Assessed(SyncReadiness::Ready(snapshot)) => {
                println!(
                    "  {}: READY (v{}, maturity={})",
                    status.name, snapshot.version, snapshot.maturity
                );
            }
            FamilySyncOutcome::Assessed(SyncReadiness::ImmatureMaturity { reason }) => {
                println!("  {}: REJECTED (immature) - {reason}", status.name);
            }
            FamilySyncOutcome::Assessed(SyncReadiness::IncompatibleVersion { reason }) => {
                println!(
                    "  {}: REJECTED (incompatible version) - {reason}",
                    status.name
                );
            }
            FamilySyncOutcome::Assessed(SyncReadiness::UnparseableManifest { reason }) => {
                println!(
                    "  {}: REJECTED (unparseable manifest) - {reason}",
                    status.name
                );
            }
        }
    }
    println!();
    if statuses.iter().all(|s| s.outcome.is_ready()) {
        println!("All {} children are sync-ready.", statuses.len());
        ExitCode::SUCCESS
    } else {
        println!("Not every child is sync-ready - see the lines above.");
        ExitCode::from(1)
    }
}

/// The probes of `health.rs` from `--physics-replica-bin`, `--hil-bridge-addr` and `--timeout-ms` (or HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN and
/// HYDRA_UMC_TWIN_HIL_ADDR).
fn load_health_config(args: &[String]) -> Result<health::HealthConfig, String> {
    let mut config = health::HealthConfig::default();
    if let Some(path) = find_flag(args, "--physics-replica-bin")
        .or_else(|| env::var("HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN").ok())
        .filter(|p| !p.trim().is_empty())
    {
        config.physics_replica_bin = Some(PathBuf::from(path));
    }
    if let Some(addr) = find_flag(args, "--hil-bridge-addr")
        .or_else(|| env::var("HYDRA_UMC_TWIN_HIL_ADDR").ok())
        .filter(|a| !a.trim().is_empty())
    {
        config.hil_bridge_addr = addr;
    }
    if let Some(raw) = find_flag(args, "--timeout-ms") {
        let ms: u64 = raw
            .parse()
            .ok()
            .filter(|ms| (100..=60_000).contains(ms))
            .ok_or_else(|| {
                format!("--timeout-ms must be a whole number from 100 to 60000, got {raw}")
            })?;
        config.timeout = std::time::Duration::from_millis(ms);
    }
    Ok(config)
}

fn run_family_health(args: &[String]) -> ExitCode {
    let workspace: PathBuf = find_flag(args, "--workspace")
        .map(PathBuf::from)
        .unwrap_or_else(default_workspace);
    let config = match load_health_config(args) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("family-health: {message}");
            return ExitCode::from(2);
        }
    };
    println!(
        "Digital Twin family health (workspace: {}, HIL bridge at {}):",
        workspace.display(),
        config.hil_bridge_addr
    );
    let children = health::check_family_health(&workspace, &config);
    for child in &children {
        match &child.probe {
            health::Probe::Healthy { detail } => println!("  {}: HEALTHY - {detail}", child.name),
            health::Probe::Unhealthy { reason } => {
                println!("  {}: UNHEALTHY - {reason}", child.name)
            }
            health::Probe::Unreachable { reason } => {
                println!("  {}: UNREACHABLE - {reason}", child.name)
            }
            health::Probe::NotProbed { reason } => {
                println!("  {}: NOT PROBED - {reason}", child.name)
            }
        }
    }
    println!();
    if health::all_probed_healthy(&children) {
        println!("Every child that can be probed is healthy.");
        ExitCode::SUCCESS
    } else {
        println!("Not every child was found healthy - see the lines above.");
        ExitCode::from(1)
    }
}

/// The token of the reporter of the joints, from `--report-token-file` (or HYDRA_UMC_TWIN_REPORT_TOKEN). It needs the certifier, has at least
/// 16 characters and is not the certify token: the point is that whoever reports cannot ask for a signature.
fn load_report_token(
    args: &[String],
    certifier: Option<&server::Certifier>,
) -> Result<Option<String>, String> {
    let token = match find_flag(args, "--report-token-file") {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read --report-token-file: {e}"))?
                .trim_start_matches('\u{feff}')
                .trim()
                .to_string(),
        ),
        None => env::var("HYDRA_UMC_TWIN_REPORT_TOKEN")
            .ok()
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty()),
    };
    let only = args.iter().any(|a| a == "--report-token-only");
    let Some(token) = token else {
        return if only {
            Err(
                "--report-token-only needs --report-token-file (or HYDRA_UMC_TWIN_REPORT_TOKEN)"
                    .into(),
            )
        } else {
            Ok(None)
        };
    };
    let Some(certifier) = certifier else {
        return Err("a report token needs --signing-key-file and --certify-token-file: without them there are no interlock routes".into());
    };
    if token.chars().count() < 16 {
        return Err("the report token must have at least 16 characters".into());
    }
    if token == certifier.token {
        return Err("the report token must not be the certify token".into());
    }
    Ok(Some(token))
}

/// The key and the token of `POST /interlock/certify`, from `--signing-key-file` / `--certify-token-file` (or HYDRA_UMC_TWIN_CERTIFY_TOKEN).
/// Neither: the route is off. One without the other is an error, so a half-configured server never starts.
fn load_certifier(args: &[String]) -> Result<Option<server::Certifier>, String> {
    let key_file = find_flag(args, "--signing-key-file")
        .or_else(|| env::var("HYDRA_UMC_TWIN_SIGNING_KEY_FILE").ok());
    let token = match find_flag(args, "--certify-token-file") {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read --certify-token-file: {e}"))?
                .trim_start_matches('\u{feff}')
                .trim()
                .to_string(),
        ),
        None => env::var("HYDRA_UMC_TWIN_CERTIFY_TOKEN")
            .ok()
            .map(|t| t.trim().to_string()),
    };
    match (key_file, token) {
        (None, None) => Ok(None),
        (Some(_), None) => Err("--signing-key-file needs --certify-token-file (or HYDRA_UMC_TWIN_CERTIFY_TOKEN): without a token anyone who reaches the port could ask for a signature".into()),
        (None, Some(_)) => Err("a certify token needs --signing-key-file".into()),
        (Some(path), Some(token)) => {
            if token.chars().count() < 16 {
                return Err("the certify token must have at least 16 characters".into());
            }
            let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read --signing-key-file: {e}"))?;
            let signer = certificate::Signer::from_seed_hex(text.trim_start_matches('\u{feff}'))?;
            Ok(Some(server::Certifier { signer, token }))
        }
    }
}

/// `--sim-config FILE` (off by default, and `--sim-tick-ms N` to let the simulated time follow the wall clock): the simulated robot behind
/// `/sim/...`. It needs the signing key and the certify token, because the routes use that token. A tick without a model never starts.
fn load_sim(args: &[String], have_token: bool) -> Result<Option<server::SimRoute>, String> {
    let Some(path) = find_flag(args, "--sim-config") else {
        if find_flag(args, "--sim-tick-ms").is_some() {
            return Err("--sim-tick-ms needs --sim-config".into());
        }
        return Ok(None);
    };
    if !have_token {
        return Err("--sim-config needs the signing key and the certify token (the simulation routes use that token)".into());
    }
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("cannot read --sim-config: {e}"))?;
    let config = dynamics::SimConfig::parse(&text)?;
    let tick = match find_flag(args, "--sim-tick-ms") {
        None => None,
        Some(raw) => Some(
            raw.parse::<u64>()
                .ok()
                .filter(|n| (5..=1000).contains(n))
                .ok_or_else(|| {
                    format!("--sim-tick-ms must be a whole number from 5 to 1000, got {raw}")
                })?,
        ),
    };
    Ok(Some(server::SimRoute::new(&config, tick)))
}

/// `--collision-predict` (off by default) with `--collision-urdf`, `--collision-zones` and `--collision-config`: the route
/// `POST /predict/collision`. Without the switch none of the other flags may be given (a half-configured server never starts).
fn load_collision(
    args: &[String],
    workspace: &std::path::Path,
    have_token: bool,
) -> Result<Option<collision::CollisionRoute>, String> {
    let flags = [
        "--collision-urdf",
        "--collision-zones",
        "--collision-config",
        "--collision-timeout-ms",
        "--collision-max-states",
        "--collision-base-max-age-ms",
    ];
    if !has_flag(args, "--collision-predict") {
        if let Some(flag) = flags.iter().find(|f| find_flag(args, f).is_some()) {
            return Err(format!(
                "{flag} needs --collision-predict (the prediction is off unless asked for)"
            ));
        }
        return Ok(None);
    }
    if !have_token {
        return Err("--collision-predict needs the signing key and the certify token (the route uses that token)".into());
    }
    let file = |flag: &str| -> Result<PathBuf, String> {
        let path = find_flag(args, flag)
            .ok_or_else(|| format!("--collision-predict needs {flag} PATH"))?;
        let path = PathBuf::from(path);
        if !path.is_file() {
            return Err(format!("{flag}: {} is not a file", path.display()));
        }
        Ok(path)
    };
    let urdf = file("--collision-urdf")?;
    let zones = file("--collision-zones")?;
    let config = file("--collision-config")?;
    let binary = find_flag(args, "--physics-replica-bin")
        .or_else(|| env::var("HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN").ok())
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| health::built_binary(workspace))
        .ok_or("--collision-predict needs the binary of HYDRA-UMC-PHYSICS-REPLICA: build it next to the workspace or pass --physics-replica-bin")?;
    if !binary.is_file() {
        return Err(format!("{} is not a file", binary.display()));
    }
    let whole = |flag: &str, default: u64, low: u64, high: u64| -> Result<u64, String> {
        match find_flag(args, flag) {
            None => Ok(default),
            Some(raw) => raw
                .parse::<u64>()
                .ok()
                .filter(|n| (low..=high).contains(n))
                .ok_or_else(|| {
                    format!("{flag} must be a whole number from {low} to {high}, got {raw}")
                }),
        }
    };
    let timeout_ms = whole(
        "--collision-timeout-ms",
        collision::DEFAULT_TIMEOUT_MS,
        100,
        60_000,
    )?;
    let max_states = whole(
        "--collision-max-states",
        collision::DEFAULT_MAX_STATES as u64,
        1,
        collision::HARD_MAX_STATES as u64,
    )? as usize;
    let mut route = collision::CollisionRoute::new(
        binary,
        urdf,
        zones,
        config,
        std::time::Duration::from_millis(timeout_ms),
        max_states,
    );
    if let Some(raw) = find_flag(args, "--collision-base-max-age-ms") {
        // how old a reported joint may be and still complete a predicted state; 0 takes any age
        let ms: u64 = raw.parse().map_err(|_| {
            format!("--collision-base-max-age-ms needs a whole number of milliseconds, got {raw}")
        })?;
        route.base_max_age = (ms > 0).then(|| std::time::Duration::from_millis(ms));
    }
    Ok(Some(route))
}

/// The binary of HYDRA-UMC-PHYSICS-REPLICA: `--physics-replica-bin`, HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN or the one built next to the workspace.
fn physics_binary(
    args: &[String],
    workspace: &std::path::Path,
    who: &str,
) -> Result<PathBuf, String> {
    let binary = find_flag(args, "--physics-replica-bin")
        .or_else(|| env::var("HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN").ok())
        .filter(|p| !p.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| health::built_binary(workspace))
        .ok_or_else(|| format!("{who} needs the binary of HYDRA-UMC-PHYSICS-REPLICA: build it next to the workspace or pass --physics-replica-bin"))?;
    if !binary.is_file() {
        return Err(format!("{} is not a file", binary.display()));
    }
    Ok(binary)
}

/// `--twin-config FILE` with `--poses`, `--dryrun`, `--drift`, `--uav-input` and/or `--ws` (each off by default, and `--drift-datalake` to send the
/// observations of the drift to HYDRA-UMC-DATALAKE): the routes of the kinematic twin. A flag without its switch, a switch without the file, and a route
/// that needs the token without the signing key never start the server.
fn load_twin(
    args: &[String],
    workspace: &std::path::Path,
    have_token: bool,
) -> Result<server::Extras, String> {
    let (poses_on, dryrun_on, drift_on) = (
        has_flag(args, "--poses"),
        has_flag(args, "--dryrun"),
        has_flag(args, "--drift"),
    );
    let (uav_on, ws_on) = (has_flag(args, "--uav-input"), has_flag(args, "--ws"));
    let datalake_on = has_flag(args, "--drift-datalake");
    let file = find_flag(args, "--twin-config");
    if !poses_on && !dryrun_on && !drift_on && !uav_on {
        if ws_on {
            return Err("--ws needs --poses or --uav-input (it pushes their state; it is off unless asked for)".into());
        }
        if datalake_on {
            return Err(
                "--drift-datalake needs --drift (the sending is off unless asked for)".into(),
            );
        }
        if file.is_some() {
            return Err("--twin-config needs at least one of --poses, --dryrun, --drift, --uav-input (every route is off unless asked for)".into());
        }
        return Ok(server::Extras::default());
    }
    if datalake_on && !drift_on {
        return Err("--drift-datalake needs --drift".into());
    }
    if ws_on && !poses_on && !uav_on {
        return Err("--ws needs --poses or --uav-input (it pushes their state)".into());
    }
    if !have_token {
        return Err("--poses, --dryrun, --drift, --uav-input and --ws need the signing key and the certify token (the routes use that token)".into());
    }
    let file = PathBuf::from(
        file.ok_or("--poses, --dryrun, --drift, --uav-input and --ws need --twin-config FILE")?,
    );
    let config = twincfg::TwinConfig::load(&file)?;
    let base = file
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let mut extras = server::Extras {
        lang: config.lang(),
        ..server::Extras::default()
    };
    let (urdf, binary) = if poses_on || dryrun_on {
        if config.urdf.trim().is_empty() {
            return Err("the twin configuration needs \"urdf\" for --poses and --dryrun".into());
        }
        let urdf = twincfg::TwinConfig::resolve(&base, &config.urdf);
        if !urdf.is_file() {
            return Err(format!("urdf: {} is not a file", urdf.display()));
        }
        (
            urdf,
            physics_binary(args, workspace, "--poses and --dryrun")?,
        )
    } else {
        (PathBuf::new(), PathBuf::new())
    };
    if poses_on {
        extras.poses = Some(poses::PoseRoute::new(
            binary.clone(),
            urdf.clone(),
            config.robot_id.clone(),
            config.poses.clone(),
        ));
    }
    if dryrun_on {
        let physics_config = if config.physics_config.trim().is_empty() {
            None
        } else {
            let path = twincfg::TwinConfig::resolve(&base, &config.physics_config);
            if !path.is_file() {
                return Err(format!("physics_config: {} is not a file", path.display()));
            }
            Some(path)
        };
        extras.dryrun = Some(dryrun::DryRunRoute::new(
            binary,
            urdf,
            physics_config,
            config.robot_id.clone(),
            config.dryrun.clone(),
        ));
    }
    if drift_on {
        let log = if config.drift.log_file.trim().is_empty() {
            None
        } else {
            Some(twincfg::TwinConfig::resolve(&base, &config.drift.log_file))
        };
        let sink = if datalake_on {
            let lake = &config.drift.datalake;
            if lake.url.trim().is_empty() {
                return Err(
                    "--drift-datalake needs drift.datalake.url in the twin configuration".into(),
                );
            }
            let token = if lake.token_file.trim().is_empty() {
                None
            } else {
                let path = twincfg::TwinConfig::resolve(&base, &lake.token_file);
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("cannot read drift.datalake.token_file: {e}"))?;
                let text = text.trim().to_string();
                if text.is_empty() || text.chars().any(|c| c.is_control()) {
                    return Err(
                        "drift.datalake.token_file is empty or has a control character".into(),
                    );
                }
                Some(text)
            };
            let ca = if lake.ca_file.trim().is_empty() {
                None
            } else {
                let path = twincfg::TwinConfig::resolve(&base, &lake.ca_file);
                Some(
                    std::fs::read(&path)
                        .map_err(|e| format!("cannot read drift.datalake.ca_file: {e}"))?,
                )
            };
            Some(drift::DatalakeSink::start_with_ca(
                lake,
                token,
                ca.as_deref(),
            )?)
        } else {
            None
        };
        extras.drift = Some(server::DriftRoute {
            max_age_ms: config.drift.max_age_ms,
            monitor: std::sync::Mutex::new(drift::DriftMonitor::new(
                config.drift.clone(),
                log,
                sink,
            )),
        });
    }
    if uav_on {
        extras.uav = Some(uav::UavRoute::new(config.uav.clone()));
    }
    if ws_on {
        ws::check_listen(&config.ws)?;
        let listener = std::net::TcpListener::bind(&config.ws.listen).map_err(|e| {
            format!(
                "could not listen for the WebSocket on {}: {e}",
                config.ws.listen
            )
        })?;
        extras.ws = Some(server::WsRoute {
            cfg: config.ws.clone(),
            listener: std::sync::Mutex::new(Some(listener)),
        });
    }
    Ok(extras)
}

/// `keygen --key-file PATH`: write a new signing key (never over an existing file) and print the public key to give to the bridge.
fn run_keygen(args: &[String]) -> ExitCode {
    let Some(path) = find_flag(args, "--key-file") else {
        eprintln!("usage: hydra-umc-twin keygen --key-file PATH");
        return ExitCode::from(2);
    };
    let seed = match certificate::random_seed_hex() {
        Ok(seed) => seed,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
    };
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options.open(&path).and_then(|mut file| {
        use std::io::Write;
        writeln!(file, "{seed}")
    });
    if let Err(e) = written {
        eprintln!("error: cannot create {path} (an existing key is never overwritten): {e}");
        return ExitCode::from(1);
    }
    let signer =
        certificate::Signer::from_seed_hex(&seed).expect("a freshly generated seed is valid");
    println!("signing key written to {path}");
    println!("key id:     {}", signer.key_id());
    println!("public key: {}", signer.public_key_hex());
    ExitCode::SUCCESS
}

/// The root every `?workspace=` override is bounded to when none is named:
/// the served workspace itself, unless the check is switched off or the
/// workspace cannot be resolved (then there is nothing to bound to).
fn default_workspace_bound(workspace: &std::path::Path, allow_any: bool) -> Option<PathBuf> {
    if allow_any {
        None
    } else {
        workspace.canonicalize().ok()
    }
}

fn run_serve(args: &[String]) -> ExitCode {
    metrics::start();
    let addr = find_flag(args, "--addr").unwrap_or_else(|| "127.0.0.1".to_string());
    let port = find_flag(args, "--port").unwrap_or_else(|| "8111".to_string());
    let workspace: PathBuf = find_flag(args, "--workspace")
        .map(PathBuf::from)
        .unwrap_or_else(default_workspace);
    // Production hardening, on by default: a `?workspace=` override must
    // resolve inside a root. Without `--strict-workspace-root PATH` that
    // root is the served workspace itself; `--allow-any-workspace` brings
    // back the earlier behaviour (an override may point at any real
    // directory the process can read). Canonicalized at startup, not
    // per-request: a root that doesn't exist is a real, loud startup error.
    let allow_any = has_flag(args, "--allow-any-workspace");
    if allow_any && find_flag(args, "--strict-workspace-root").is_some() {
        eprintln!("[twin] fatal: --allow-any-workspace and --strict-workspace-root cannot be used together");
        return ExitCode::from(2);
    }
    let strict_root: Option<PathBuf> = match find_flag(args, "--strict-workspace-root") {
        Some(raw) => match PathBuf::from(&raw).canonicalize() {
            Ok(canonical) => Some(canonical),
            Err(e) => {
                eprintln!("[twin] fatal: --strict-workspace-root {raw} does not exist or is not accessible: {e}");
                return ExitCode::from(2);
            }
        },
        // A served workspace that cannot be resolved has nothing to bound
        // an override to; the check then stays off, as it was before.
        None => default_workspace_bound(&workspace, allow_any),
    };

    // The interlock certificates (certificate.rs): off unless a signing key AND a token for the callers that ask for a signature are given.
    let certifier = match load_certifier(args) {
        Ok(certifier) => certifier,
        Err(message) => {
            eprintln!("[twin] fatal: {message}");
            return ExitCode::from(2);
        }
    };

    // How many requests are served at once (default 8): a slow one holds one worker, not the server.
    let workers: usize = match find_flag(args, "--workers") {
        Some(raw) => match raw.parse::<usize>() {
            Ok(n) if (1..=256).contains(&n) => n,
            _ => {
                eprintln!(
                    "[twin] fatal: --workers must be a whole number from 1 to 256, got {raw}"
                );
                return ExitCode::from(2);
            }
        },
        None => server::DEFAULT_WORKERS,
    };

    // The active probes (`GET /family-health`) run a child binary and call a service: off unless asked for.
    let health_route = if has_flag(args, "--health-probes")
        || env::var("HYDRA_UMC_TWIN_HEALTH_PROBES")
            .map(|v| v == "1")
            .unwrap_or(false)
    {
        let config = match load_health_config(args) {
            Ok(config) => config,
            Err(message) => {
                eprintln!("[twin] fatal: {message}");
                return ExitCode::from(2);
            }
        };
        let cache_ms: u64 = match find_flag(args, "--health-cache-ms") {
            None => 5_000,
            Some(raw) => match raw.parse::<u64>() {
                Ok(ms) if ms <= 3_600_000 => ms,
                _ => {
                    eprintln!("[twin] fatal: --health-cache-ms must be a whole number of milliseconds up to 3600000, got {raw}");
                    return ExitCode::from(2);
                }
            },
        };
        Some(server::HealthRoute::new(config, cache_ms))
    } else {
        None
    };

    // Off unless asked for: with it, a certificate is only signed for a joint whose state the bridge reported at most this long ago.
    let state_max_age_ms: Option<u64> = match find_flag(args, "--require-fresh-state-ms") {
        None => None,
        Some(raw) => match raw.parse::<u64>() {
            Ok(ms) if (1..=3_600_000).contains(&ms) => Some(ms),
            _ => {
                eprintln!("[twin] fatal: --require-fresh-state-ms must be a whole number of milliseconds from 1 to 3600000, got {raw}");
                return ExitCode::from(2);
            }
        },
    };
    if state_max_age_ms.is_some() && certifier.is_none() {
        eprintln!("[twin] fatal: --require-fresh-state-ms needs the signing key and the certify token (the state routes use that token)");
        return ExitCode::from(2);
    }

    let collision_route = match load_collision(args, &workspace, certifier.is_some()) {
        Ok(route) => route,
        Err(message) => {
            eprintln!("[twin] fatal: {message}");
            return ExitCode::from(2);
        }
    };

    let sim_route = match load_sim(args, certifier.is_some()) {
        Ok(route) => route,
        Err(message) => {
            eprintln!("[twin] fatal: {message}");
            return ExitCode::from(2);
        }
    };
    let mut extras = match load_twin(args, &workspace, certifier.is_some()) {
        Ok(extras) => extras,
        Err(message) => {
            eprintln!("[twin] fatal: {message}");
            return ExitCode::from(2);
        }
    };

    // `GET /health` is closed unless the operator opens it: the flag, or HYDRA_UMC_TWIN_HEALTH_OPEN set to 1, true, yes or on
    extras.health_open = has_flag(args, "--health-open")
        || matches!(
            env::var("HYDRA_UMC_TWIN_HEALTH_OPEN")
                .ok()
                .map(|v| v.trim().to_ascii_lowercase())
                .as_deref(),
            Some("1" | "true" | "yes" | "on")
        );

    // The signing key of HYDRA-UMC-SERVER, from a file: with it a signed token of the server is accepted, nothing is open and a viewer may read but not change.
    // Off unless it is given.
    if let Some(path) = find_flag(args, "--identity-key-file")
        .or_else(|| env::var("HYDRA_UMC_TWIN_IDENTITY_KEY_FILE").ok())
        .filter(|path| !path.is_empty())
    {
        match server_identity::load_identity_key(&path) {
            Ok(key) => {
                eprintln!("[twin] tokens of HYDRA-UMC-SERVER accepted: every route needs an identity, a viewer may read but not change");
                extras.identity_key = Some(key);
            }
            Err(e) => {
                eprintln!("[twin] fatal: --identity-key-file: {e}");
                return ExitCode::from(2);
            }
        }
    }

    match load_report_token(args, certifier.as_ref()) {
        Ok(token) => {
            extras.report_token_only = args.iter().any(|a| a == "--report-token-only");
            extras.accept_commanded = has_flag(args, "--accept-commanded-state");
            extras.report_token = token;
        }
        Err(e) => {
            eprintln!("[twin] fatal: {e}");
            return ExitCode::from(2);
        }
    }

    let bind_addr = format!("{addr}:{port}");
    match server::bind(&bind_addr) {
        Ok(bound) => {
            eprintln!(
                "[twin] HTTP API listening on {bind_addr} (workspace={})",
                workspace.display()
            );
            match &strict_root {
                Some(root) => eprintln!("[twin] --strict-workspace-root set: ?workspace= overrides are bounded to {}", root.display()),
                None => eprintln!("[twin] ?workspace= overrides may point at any real, readable directory (--allow-any-workspace)"),
            }
            eprintln!("[twin] GET /family-status, GET /family-sync, GET /stats");
            match &certifier {
                Some(c) => eprintln!("[twin] POST /interlock/certify signs risk reports with key {} (public key {})", c.signer.key_id(), c.signer.public_key_hex()),
                None => eprintln!("[twin] POST /interlock/certify is off: no --signing-key-file and --certify-token-file"),
            }
            match &health_route {
                Some(route) => eprintln!(
                    "[twin] GET /family-health runs the active probes (PHYSICS-REPLICA binary: {}; HIL bridge at {}; answers cached for {} ms)",
                    route
                        .config
                        .physics_replica_bin
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "the one built next to the workspace".to_string()),
                    route.config.hil_bridge_addr,
                    route.cache_ms
                ),
                None => eprintln!("[twin] GET /family-health is off: start with --health-probes to run the active probes"),
            }
            match state_max_age_ms {
                Some(ms) => eprintln!("[twin] POST /interlock/certify refuses a joint whose state report is missing or older than {ms} ms"),
                None => eprintln!("[twin] state reports (POST /interlock/state) are stored but do not gate the certificates (--require-fresh-state-ms is off)"),
            }
            match &collision_route {
                Some(route) => eprintln!(
                    "[twin] POST /predict/collision predicts contacts of a trajectory with the zones in {} and with the robot itself (information only: nothing reads it to decide; not tried with a real robot)",
                    route.zones.display()
                ),
                None => eprintln!("[twin] POST /predict/collision is off: start with --collision-predict to enable it"),
            }
            match &sim_route {
                Some(_) => eprintln!("[twin] POST /sim/command, POST /sim/step and GET /sim/state drive a simulated robot (a model with speed, acceleration and travel limits, no robot behind it); its joints are reported to the twin as measured"),
                None => eprintln!("[twin] /sim/... is off: start with --sim-config FILE to simulate a robot"),
            }
            eprintln!("[twin] serving with {workers} worker thread(s)");
            for (on, line) in [
                (extras.poses.is_some(), "GET /twin/poses gives the pose of every joint of the robot from the last reports of its joints (forward kinematics of HYDRA-UMC-PHYSICS-REPLICA)"),
                (extras.dryrun.is_some(), "POST /dryrun/trajectory runs a trajectory in simulation and signs a verdict (only pass allows anything)"),
                (extras.drift.is_some(), "POST /drift/observe and GET /drift watch the difference between the real and the simulated joints"),
                (extras.uav.is_some(), "POST /twin/uav and GET /twin/uav take and show the state (position and attitude) of an unmanned vehicle from its bridge (information only; not tried with a real vehicle)"),
                (extras.ws.is_some(), "the WebSocket /twin/ws pushes the state of the robot and of the vehicles to the clients that hold the token (own listener, see ws.listen)"),
            ] {
                if on {
                    eprintln!("[twin] {line}");
                }
            }
            server::run_with_extras(
                bound,
                workspace,
                strict_root,
                certifier,
                workers,
                health_route,
                state_max_age_ms,
                collision_route,
                sim_route,
                extras,
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("[twin] fatal: could not start HTTP server on {bind_addr}: {e}");
            ExitCode::from(2)
        }
    }
}

fn run_verify_grasp(args: &[String]) -> ExitCode {
    let Some(path) = args.first().filter(|a| !a.starts_with("--")) else {
        eprintln!(
            "usage: hydra-umc-twin verify-grasp <observation.json> [--config <verify.json>] [--check grasp|placement|pick-and-place]"
        );
        return ExitCode::from(2);
    };
    let read = |p: &str| -> Result<String, String> {
        std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"))
    };
    let config = match find_flag(args, "--config") {
        Some(p) => read(&p).and_then(|t| verify::VerifyConfig::parse(&t)),
        None => Ok(verify::VerifyConfig::default()),
    };
    let config = match config {
        Ok(config) => config,
        Err(error) => {
            eprintln!("[twin] {error}");
            return ExitCode::from(2);
        }
    };
    let observation = read(path).and_then(|t| {
        serde_json::from_str::<verify::Observation>(&t)
            .map_err(|e| format!("{path} is not an observation: {e}"))
    });
    let observation = match observation {
        Ok(observation) => observation,
        Err(error) => {
            eprintln!("[twin] {error}");
            return ExitCode::from(2);
        }
    };
    let outcome = match find_flag(args, "--check").as_deref() {
        None | Some("pick-and-place") => verify::verify_pick_and_place(&config, &observation),
        Some("grasp") => verify::verify_grasp(&config, &observation),
        Some("placement") => verify::verify_placement(&config, &observation),
        Some(other) => {
            eprintln!("[twin] --check must be grasp, placement or pick-and-place, not {other}");
            return ExitCode::from(2);
        }
    };
    let codes: Vec<&str> = outcome.reasons.iter().map(|r| r.code()).collect();
    match outcome.verdict {
        verify::Verdict::Verified => {
            println!("VERIFY=VERIFIED");
            ExitCode::SUCCESS
        }
        verify::Verdict::Failed => {
            println!("VERIFY=FAILED reasons={}", codes.join(","));
            ExitCode::from(1)
        }
        // not a pass and not a failure of the task: the data could not support a verdict
        verify::Verdict::Unverified => {
            println!("VERIFY=UNVERIFIED reasons={}", codes.join(","));
            ExitCode::from(3)
        }
    }
}

fn run_sweep_command(args: &[String]) -> ExitCode {
    let usage = "usage: hydra-umc-twin sweep [<sweep.json>] [--verify-config <verify.json>] [--format markdown|csv] [--output <file>]";
    let positional = args.first().filter(|a| !a.starts_with("--"));
    let read = |p: &str| -> Result<String, String> {
        std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"))
    };
    let known = ["--verify-config", "--format", "--output"];
    let mut rest = if positional.is_some() {
        &args[1..]
    } else {
        args
    };
    while let Some(flag) = rest.first() {
        if !known.contains(&flag.as_str()) || rest.len() < 2 {
            eprintln!("[twin] {usage}");
            return ExitCode::from(2);
        }
        rest = &rest[2..];
    }
    let config = match positional {
        Some(path) => read(path).and_then(|t| sweep::SweepConfig::parse(&t)),
        None => Ok(synthetic::default_sweep()),
    };
    let verify = match find_flag(args, "--verify-config") {
        Some(p) => read(&p).and_then(|t| verify::VerifyConfig::parse(&t)),
        None => Ok(verify::VerifyConfig::default()),
    };
    let csv = match find_flag(args, "--format").as_deref() {
        None | Some("markdown") => false,
        Some("csv") => true,
        Some(other) => {
            eprintln!("[twin] --format must be markdown or csv, not {other}");
            return ExitCode::from(2);
        }
    };
    let (config, verify) = match (config, verify) {
        (Ok(config), Ok(verify)) => (config, verify),
        (Err(error), _) | (_, Err(error)) => {
            eprintln!("[twin] {error}");
            return ExitCode::from(2);
        }
    };
    let scenario = synthetic::Scenario::default();
    let report = match sweep::run_sweep(&config, &mut |case: &sweep::Case| {
        synthetic::evaluate(&scenario, &verify, case)
    }) {
        Ok(report) => report,
        Err(error) => {
            eprintln!("[twin] {error}");
            return ExitCode::from(2);
        }
    };
    let text = if csv {
        report.to_csv()
    } else {
        report.to_markdown()
    };
    match find_flag(args, "--output") {
        Some(path) => {
            use std::io::Write;
            // a report is never written over a file that exists
            let written = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .and_then(|mut f| f.write_all(text.as_bytes()));
            if let Err(error) = written {
                eprintln!("[twin] cannot write {path}: {error}");
                return ExitCode::from(2);
            }
        }
        None => print!("{text}"),
    }
    // an aborted sweep is not a result: the data could not support one
    if report.is_complete() {
        eprintln!("SWEEP=COMPLETE rows={}", report.rows.len());
        ExitCode::SUCCESS
    } else {
        eprintln!("SWEEP=ABORTED rows={}", report.rows.len());
        ExitCode::from(3)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    if let Some(command) = args.first() {
        if let Some(problem) = argument_problem(command, &args[1..]) {
            eprintln!("[twin] {problem}");
            return ExitCode::from(2);
        }
    }

    match args.first().map(|s| s.as_str()) {
        Some("family-status") => run_family_status(&args[1..]),
        Some("family-sync") => run_family_sync(&args[1..]),
        Some("validate-state") => run_validate_state(&args[1..]),
        Some("family-health") => run_family_health(&args[1..]),
        Some("serve") => run_serve(&args[1..]),
        Some("keygen") => run_keygen(&args[1..]),
        Some("verify-grasp") => run_verify_grasp(&args[1..]),
        Some("sweep") => run_sweep_command(&args[1..]),
        _ => {
            println!("{PROJECT_NAME} v{VERSION}");
            println!("{ROLE}");
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod main_tests;

#[cfg(test)]
mod workspace_bound_tests {
    use super::default_workspace_bound;

    #[test]
    fn the_served_workspace_bounds_the_overrides_unless_they_are_allowed_anywhere() {
        let dir = std::env::temp_dir();
        assert_eq!(
            default_workspace_bound(&dir, false),
            dir.canonicalize().ok()
        );
        assert_eq!(default_workspace_bound(&dir, true), None);
        assert_eq!(
            default_workspace_bound(&dir.join("no-such-folder-here"), false),
            None
        );
    }
}
