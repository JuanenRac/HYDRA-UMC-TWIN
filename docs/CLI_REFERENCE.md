# HYDRA-UMC-TWIN — CLI Reference

`hydra-umc-twin` is a single Rust binary (`src/main.rs`). It is the Digital
Twin's integration-parent role, not a physics/rendering engine itself yet:
`family-status`/`family-sync` run this project's actual v0 readiness checks
against its 3 real children (`src/family.rs`), reading each child's own
`hydra-umc.project.json` manifest rather than a second hand-maintained list.
Every example below was captured from a real, built release binary, run
against a real sibling-checkout workspace (`<workspace-root>` below
stands for that real absolute path, not a placeholder value the binary
itself prints) — the output shown is real, not illustrative.

## Usage

```
$ ./run.sh family-status
$ ./run.sh family-sync
```

`run.sh` execs `target/release/hydra-umc-twin` and forwards all arguments
unchanged. The examples below invoke the release binary directly, which is
equivalent.

Bare invocation (no arguments) prints identity/version/role and exits `0`:

```
$ hydra-umc-twin
HYDRA-UMC-TWIN v0.0.8
Digital Twin integration hub: family readiness and state-sync contract for PHYSICS-REPLICA, HIL-BRIDGE and SYNTHETIC-DATA-GEN (physics engine planned).
```

## Workspace resolution

Both real subcommands accept `--workspace PATH`; without it, the default is
this binary's own parent directory — the real sibling-checkout layout this
whole ecosystem uses (every repo is a sibling folder under one workspace
root), since `run.sh` `cd`s into this repo's own directory first.

## The 3 expected children

`src/family.rs`'s `EXPECTED_CHILDREN` names exactly 3 real children:
`HYDRA-UMC-PHYSICS-REPLICA`, `HYDRA-UMC-HIL-BRIDGE`, and
`HYDRA-UMC-SYNTHETIC-DATA-GEN`.

## Commands

### `family-status [--workspace PATH]`

For each expected child, reports whether it's checked out and, if so, its
real reported version/maturity/role — read live from that child's own
`hydra-umc.project.json`.

**All 3 children present** (this machine's real workspace; exit `0`):

```
$ hydra-umc-twin family-status
Digital Twin family status (workspace: <workspace-root>):
  HYDRA-UMC-PHYSICS-REPLICA: v0.0.6, maturity=functional, role=library
  HYDRA-UMC-HIL-BRIDGE: v0.0.8, maturity=functional, role=service
  HYDRA-UMC-SYNTHETIC-DATA-GEN: v0.0.9, maturity=established, role=tool

All 3 children present.
```

**No children checked out** — a real empty `--workspace` directory (exit
`1`):

```
$ hydra-umc-twin family-status --workspace /empty/workspace
Digital Twin family status (workspace: /empty/workspace):
  HYDRA-UMC-PHYSICS-REPLICA: NOT FOUND (expected at /empty/workspace/HYDRA-UMC-PHYSICS-REPLICA)
  HYDRA-UMC-HIL-BRIDGE: NOT FOUND (expected at /empty/workspace/HYDRA-UMC-HIL-BRIDGE)
  HYDRA-UMC-SYNTHETIC-DATA-GEN: NOT FOUND (expected at /empty/workspace/HYDRA-UMC-SYNTHETIC-DATA-GEN)

Some children are missing - see NOT FOUND lines above.
```

### `family-sync [--workspace PATH]`

The next real question beyond `family-status`: for each checked-out child,
would this Twin actually trust its manifest enough to sync state with it —
the real `contract.rs` gate (`src/contract.rs`). Two gates, both required:
maturity must be at least `functional`, and the child's reported major
version must not exceed `0` (`MAX_COMPATIBLE_MAJOR`, since every child in
this ecosystem is still pre-1.0).

**All 3 children sync-ready** (this machine's real workspace; exit `0`):

```
$ hydra-umc-twin family-sync
Digital Twin family sync contract (workspace: <workspace-root>):
  HYDRA-UMC-PHYSICS-REPLICA: READY (v0.0.6, maturity=functional)
  HYDRA-UMC-HIL-BRIDGE: READY (v0.0.8, maturity=functional)
  HYDRA-UMC-SYNTHETIC-DATA-GEN: READY (v0.0.9, maturity=established)

All 3 children are sync-ready.
```

**No children checked out** — `family-sync` reports `MISSING`, a distinct
outcome from a checked-out-but-rejected child (exit `1`):

```
$ hydra-umc-twin family-sync --workspace /empty/workspace
Digital Twin family sync contract (workspace: /empty/workspace):
  HYDRA-UMC-PHYSICS-REPLICA: MISSING (not checked out)
  HYDRA-UMC-HIL-BRIDGE: MISSING (not checked out)
  HYDRA-UMC-SYNTHETIC-DATA-GEN: MISSING (not checked out)

Not every child is sync-ready - see the lines above.
```

A child that *is* checked out but fails a contract gate is reported
differently — `REJECTED (immature) - ...`, `REJECTED (incompatible
version) - ...`, or `REJECTED (unparseable manifest) - ...` — naming the
specific gate that failed (see `src/contract.rs`'s `assess()`); this
machine's real siblings are all at least `functional` at major version `0`, so none
of those rejection paths could be captured from a real run today.

### `family-health [--workspace PATH] [--physics-replica-bin PATH] [--hil-bridge-addr HOST:PORT] [--timeout-ms N]`

The active check: instead of reading what each child says about itself it asks the child to do something and checks the answer.

- **HYDRA-UMC-PHYSICS-REPLICA** — its built binary (`--physics-replica-bin`, or `HYDRA_UMC_TWIN_PHYSICS_REPLICA_BIN`, or the one under `target/release` or `target/debug` of the child in the workspace) is run as `fk --urdf <probe> --joints turn=0.5 --json` on a two-joint probe URDF; the pose of the second joint must be (cos 0.5, sin 0.5, 0) within 1e-6.
- **HYDRA-UMC-HIL-BRIDGE** — `GET /stats` at `--hil-bridge-addr` (default `127.0.0.1:8113`, or `HYDRA_UMC_TWIN_HIL_ADDR`) must answer `200` with a JSON body whose `role` is the bridge's own.
- **HYDRA-UMC-SYNTHETIC-DATA-GEN** — a Python project with no service or binary to run: `NOT PROBED`, never `HEALTHY`.

Each line is `HEALTHY`, `UNHEALTHY` (it ran or answered, and the answer was wrong), `UNREACHABLE` (no binary, nothing listening, no answer within `--timeout-ms`, 100 to 60000, default 5000; a child that does not end is killed) or `NOT PROBED`. Exit `0` when no probed child is unhealthy or unreachable, `1` otherwise, `2` for a bad option.

## `serve [--addr ADDR] [--port PORT] [--workspace PATH]`

Starts a real, blocking HTTP JSON server (`src/server.rs`, `tiny_http`, no
async runtime) that exposes the exact same `check_family_status()`/
`assess_family_sync()` logic the `family-status`/`family-sync`
subcommands run above — closes the "only reachable as a one-shot CLI
invocation" gap. `ADDR` defaults to `127.0.0.1`, `PORT` to `8111`,
`WORKSPACE` to this repo's own parent directory (same default as the
other two subcommands). This is the same binary
`systemd/hydra-umc-twin.service` runs on a deployed CM5
(`hydra-umc-twin serve --addr 127.0.0.1 --port 8111 --workspace /opt/hydra-umc/twin/workspace`).

```
$ hydra-umc-twin serve --addr 127.0.0.1 --port 8111
[twin] HTTP API listening on 127.0.0.1:8111 (workspace=<workspace-root>)
[twin] GET /family-status, GET /family-sync, GET /stats
```

**`GET /family-status`** and **`GET /family-sync`** — same real check as
the CLI subcommands, as JSON; both accept an optional `?workspace=` query
parameter that overrides the server's own default for that one request:

```bash
$ curl http://127.0.0.1:8111/family-status
{"allPresent":true,"children":[{"manifest":{"maturity":"functional","name":"HYDRA-UMC-PHYSICS-REPLICA","role":"library","version":"0.0.3"},"name":"HYDRA-UMC-PHYSICS-REPLICA"},...],"workspace":"<workspace-root>"}
```

Both always answer HTTP `200` for a well-formed `GET` — a child being
missing or contract-rejected is real data in the response body
(`allPresent`/`allReady: false`), not an HTTP-level error.

**`GET /health`** — closed by default: it answers `404` like a route that does not exist. With `serve --health-open` (or `HYDRA_UMC_TWIN_HEALTH_OPEN=1`) it answers `200` `{"status": "ok", "service": ..., "version": ...}` to a caller on loopback; a caller that is not on loopback must present the certify token (`401` otherwise), and a twin started without one never answers it. It carries no path, configuration or secret.

**`GET /stats`** — `{"workspace": "<the server's own default workspace>"}`, `200`.

**`GET /family-health`** (only with `serve --health-probes`, or `HYDRA_UMC_TWIN_HEALTH_PROBES=1`; otherwise `404`) — the report of `family-health` as `{"workspace", "children": [{"name", "probe": {"state": "healthy|unhealthy|unreachable|not_probed", ...}}], "allHealthy", "cached"}`. It runs a binary and calls a service, so the binary and the address are the ones of the configuration (`--physics-replica-bin`, `--hil-bridge-addr`, `--timeout-ms`), a `?workspace=` of the request is ignored, and the answer is cached for `--health-cache-ms` (default 5000) so a client that asks in a loop cannot make the server run a process in a loop. `allHealthy` is true when no probed child failed.

Any other path is `404`, and any non-`GET` request (but the certify route) is `405`.

`serve --workers N` (default 8, from 1 to 256) sizes the pool that serves requests: eight threads for each. A request that is slow (a
`?workspace=` on a network file system that does not answer, a client that does not finish its body) holds one thread of the pool; a body
has 15 seconds to arrive and `GET /health` never waits for the pool.

Every command takes a closed list of options: an unknown command or option, an option with no value or a stray argument ends with status `2`.
With no argument at all the identity is printed.

There is no
authentication — same as every other loopback-only internal API on the
CM5 (see the systemd unit's own hardening for what it relies on instead).

### `--strict-workspace-root PATH` and `--allow-any-workspace`

By default every `?workspace=` override must resolve inside the served
workspace (the one `--workspace` sets, the root itself or a real
subdirectory of it) or the request gets a `400` naming exactly that, so the
answers cannot be used to probe which directories exist elsewhere on the
machine. `--strict-workspace-root PATH` bounds the overrides to `PATH`
instead; a `PATH` that doesn't exist is a real, loud startup error (exit
`2`), not a silent always-reject once the server is already listening.
`--allow-any-workspace` turns the check off: an override can then point at
any real, existing directory the process can read (for comparing two
working trees during development). The two flags cannot be combined. The
server's own default workspace is never affected, only what a
caller-supplied override is allowed to point at.

```bash
$ hydra-umc-twin serve --workspace /opt/hydra-umc/twin/workspace --strict-workspace-root /opt/hydra-umc/twin/workspace
[twin] --strict-workspace-root set: ?workspace= overrides are bounded to /opt/hydra-umc/twin/workspace
```

## `validate-state FILE`

Checks a twin state (the `TwinState` contract of the SDK) against its JSON Schema: `source` (`real` or `simulated`, so that a reading of the
robot and one of a simulation are never taken for each other), `frame`, `timestamp_utc`, the `joint_states` and the optional named `poses`. Besides
the schema it refuses a pose whose quaternion is not of length 1 and a joint named twice. It prints each problem and `TWIN_STATE=PASS` or
`TWIN_STATE=FAIL`; the exit status is `0` (valid), `1` (invalid) or `2` (the file cannot be read or is not JSON).

```
$ hydra-umc-twin validate-state state.json
TWIN_STATE=PASS source=simulated
```

The manifests of the children are validated the same way: a `hydra-umc.project.json` that declares a `schema_version` must match the project
manifest schema of the SDK as a whole (the schemas are vendored under `schemas/`), and `family-status` / `family-sync` report the violations as
`UNUSABLE`. A manifest without `schema_version` keeps the three fields this Twin has always needed.

## Exit codes

| Code | Meaning |
|------|---------|
| `0` | ok — `family-status`: every expected child is present; `family-sync`: every expected child is sync-ready |
| `1` | `family-status`: at least one expected child is missing; `family-sync`: at least one expected child is missing or rejected by the sync contract |
| `2` | `serve`: the HTTP server failed to bind the requested address/port, or an option is invalid |

`family-health` exits `0` when no probed child is unhealthy or unreachable and `1` otherwise.

## Not yet wired in

`family-status`/`family-sync` are real local manifest checks, not a live
network sync — there is no real Bevy engine or physics backend, and no
actual state-sync transport between this Twin and its children yet (see
`src/family.rs`'s and `src/contract.rs`'s own module docs). `SyncSnapshot`
is a real, typed fixture representing what a future sync transport would
exchange, not live simulation tick data.

## `keygen --key-file PATH` and `POST /interlock/certify`

`keygen` writes a new Ed25519 signing key (one line of 64 hexadecimal characters, mode 0600 on Unix) and prints its key id and public key. It never
overwrites a file. `serve --signing-key-file PATH --certify-token-file PATH` (or `HYDRA_UMC_TWIN_SIGNING_KEY_FILE` and `HYDRA_UMC_TWIN_CERTIFY_TOKEN`) turns on
`POST /interlock/certify`; see `docs/INTERLOCK_CERTIFICATE.md` for the format, the vector and what the bridge checks.

## `POST /interlock/state`, `GET /interlock/state` and `--require-fresh-state-ms`

The twin keeps the newest report of every real joint that HYDRA-UMC-HIL-BRIDGE sends it. Both routes use the token of `--certify-token-file` and exist only when
the signing is configured (otherwise `404`).

`serve --report-token-file PATH` (or `HYDRA_UMC_TWIN_REPORT_TOKEN`) gives the reporter of the joints a token of its own (16 characters or more, not the certify token): it is accepted on `/interlock/state` only and cannot ask for a signature. The certify token stays accepted there until `--report-token-only` is given. HYDRA-UMC-HIL-BRIDGE takes the report token with `--twin-state-token-file`.

```json
{"joint":"shoulder","position":0.5,"seq":7,"stamp_ms":1700000000000,"source":"measured"}
```

`source` is `commanded` (what the bridge ordered), `measured` (what the controller read back) or `simulated`. A simulated position never replaces a joint that has been measured. `seq` must be newer than the last one of that joint (`409` with `last_seq`
otherwise, so a late or replayed message cannot move the twin back); an empty or over-long joint name or a position that is not finite is a `400`; the twin follows at most
256 joints; a body is at most 2 KiB; a request with an `Origin` header or not declared as JSON is refused as on `/interlock/certify`. `GET /interlock/state` answers the
last report of every joint with its `age_ms` counted from its arrival, and `requireFreshStateMs`.

`serve --require-fresh-state-ms N` (1 to 3600000; off by default) makes `POST /interlock/certify` answer `409` for a joint with no report or whose last report is older
than N ms, or is not `measured`, so the real mode of the bridge blocks while the twin is blind. `--accept-commanded-state` (off by default) also takes `commanded` positions, here and in a dry run; `simulated` ones never count. It needs the signing key and the token.

## `serve --collision-predict` and `POST /predict/collision`

Off by default. With `--collision-predict`, `--collision-urdf PATH`, `--collision-zones PATH` and `--collision-config PATH` (and the signing key and the token of the interlock routes) the server adds `POST /predict/collision`: a body `{"states": [{"joint": position, ...}, ...]}` is answered with whether the trajectory is predicted to enter a zone of the zones file or touch the robot itself, by asking HYDRA-UMC-PHYSICS-REPLICA (`--physics-replica-bin`, `--collision-timeout-ms` from 100 to 60000, default 5000; `--collision-max-states` from 1 to 256, default 64). The joints a state leaves out come from the last reports of `POST /interlock/state`; a report older than `--collision-base-max-age-ms` (default 2000, `0` takes any age) does not count and the answer is `422` (also for `POST /dryrun/trajectory` when the prediction is on). Errors are `400`, `422`, `502`, `503` and `504` and never read as "clear". The options of the prediction without the switch stop the start. Information only: the certificates and `/interlock/*` do not read it. See `docs/COLLISION_PREDICTION.md`. Not tried with a real robot.

## `serve --sim-config FILE`: a simulated robot, `/sim/...` and `GET /metrics`

Off by default. `--sim-config FILE` (with the signing key and the token of the interlock routes, which these routes use) gives the twin a **simulated robot**: a model in which
every joint follows the position it is ordered to with a top speed, a top acceleration and the two ends of its travel. By default it is not a rigid-body model (no masses, gravity
or motors): it is what the hardware-in-the-loop bridge needs to be run without a robot. A joint with a `rigid` block is a rigid link instead (below). A joint accelerates, cruises, brakes and stops on its target without overshooting
it and without a jump of speed; a new order that sends it back brakes it first; a position outside the travel is pulled back to the nearest end (and the answer says so); the same
orders and the same time steps give the same positions every time. The file is where the numbers of the robot belong:

```json
{"joints":[{"name":"elbow","lower":-1.5,"upper":1.5,"max_velocity":1.0,"max_acceleration":4.0,"initial":0.0}]}
```

Unknown fields, a name used twice, a travel that is not `lower < upper`, a non-positive limit or a start outside the travel stop the server with the reason.

### A rigid link: the `rigid` block of a joint

```json
{"joints":[{"name":"elbow","lower":-1.5,"upper":1.5,"max_velocity":5.0,"max_acceleration":4.0,"initial":0.0,
  "rigid":{"inertia":0.2,"damping":0.05,"gravity_torque":2.0,"kp":50.0,"kd":5.0,"max_torque":20.0}}]}
```

The joint is then a link with an inertia (kg m^2, above zero), a viscous `damping` (N m s/rad), the largest torque that gravity makes on it (`gravity_torque`, N m, zero for a horizontal axis),
and a motor that pulls it to its target with a proportional-derivative law (`kp` N m/rad, `kd` N m s/rad) that saturates at `max_torque` (N m, above zero). The equation is
`inertia * acceleration = motor torque - damping * velocity - gravity_torque * sin(position)`, with the position measured from the hanging-down rest of the link, integrated with the
fourth-order Runge-Kutta rule: the same equation and rule as one joint of the articulated engine of HYDRA-UMC-PHYSICS-REPLICA. `max_velocity` is still a hard ceiling on the speed and the
travel is still never left; `max_acceleration` is not used by a rigid link. A rigid joint rests where it stops, which under gravity is below its target by what the stiffness leaves
(`moving` is false when its speed and acceleration are both near zero); `stop` holds it where it is and the motor brakes it. A motor too stiff for the step of the simulation (`kp / inertia`
above 160000, or `(kd + damping) / inertia` above 400) stops the server with the reason, because it would not be stable. What it does not model: the coupling between joints (each rigid
joint is its own link unless the `coupled` block below is given), contacts, friction other than viscous, and flexible parts. The numbers are those of a model, not measurements of a robot.

### Joints that pull on each other: the `coupled` block (off unless given)

```json
{"coupled":{"urdf":"robot.urdf","binary":"/usr/local/bin/hydra-umc-physics-replica","timeout_ms":5000},
 "joints":[{"name":"shoulder","lower":-3,"upper":3,"max_velocity":2,"max_acceleration":4,"rigid":{"inertia":0.2,"kp":50,"kd":5,"max_torque":20}},
           {"name":"elbow","lower":-2,"upper":2,"max_velocity":2,"max_acceleration":4,"rigid":{"inertia":0.1,"kp":30,"kd":3,"max_torque":10}}]}
```

With the block, the joints that have a `rigid` block stop being links of their own and become the joints of the robot of `urdf`: the articulated engine of HYDRA-UMC-PHYSICS-REPLICA
(`simulate`, with the targets and the `kp`, `kd` and `max_torque` of each joint) works out the mass matrix and the bias of the whole arm from the inertial blocks of the URDF and gravity, so
the motion of one joint pulls on the others. The program is started once for each interval the simulation advances (one `POST /sim/step`, or one tick), never once per integration step.
The `inertia`, `damping` and `gravity_torque` of a joint are not used then (the URDF gives the masses; the engine has no joint damping); the motor numbers are. The rigid joints of the file must be
exactly the movable joints of the URDF: a joint of the URDF with no rigid joint, or the other way round, is an error that names the problem. A child that fails, ends after `timeout_ms`
(100 to 60000, 5000 by default), refuses the state or answers something that is not finite is an error of the step, and the simulated robot is left where it was. The program and the URDF come
from the file, never from a request. The travel and the top speed of each joint still hold after the step. Joints without a `rigid` block follow their limits as before. A model, not a
measurement of a robot: evidence is the simulator.

| Route | What it does |
|---|---|
| `POST /sim/command` | `{"joint","position"}` orders a joint; or `{"joint","stop":true}` brakes it where it can (the target becomes the position it reaches braking with its top deceleration). Answers the target that was kept and whether it was `clamped`. |
| `POST /sim/step` | `{"seconds": 0.01}` (0 to 60) lets that much simulated time pass and answers every joint: `position`, `velocity`, `target`, `moving`. |
| `GET /sim/state` | the same, without moving time, and the simulated `clock_s`. |

All three need the bearer token. After every step the simulated joints are reported to the store of the joints as `simulated`, so `GET /interlock/state` and the poses
follow the simulated robot; they never count as a measured position for a certificate, a dry run or the drift. `--sim-tick-ms N` (5 to 1000) makes the simulated time follow the wall clock instead of
moving only on `POST /sim/step`. The bridge delivers its commands to this robot with `serve --sim-robot` (see the bridge's reference).

`GET /metrics` answers the counters of the service in the text format of Prometheus (version 0.0.4 of the exposition format): the version, the uptime, the requests, the answers
by class of status, the refusals for a missing token, the certificates signed, the state reports accepted and refused, the joints followed and, with a simulated robot, its
joints, its clock and the orders and steps it took. Only numbers about the service: no position, token, key, path or address. It needs no token, like `GET /stats`.

## `serve --poses`, `--dryrun`, `--drift`, `--uav-input`, `--ws` with `--twin-config FILE`: the kinematic twin

Off by default, each with its own switch; all need the signing key and the token of the interlock routes and a `--twin-config FILE` that holds every number (the URDF, the freshness of the reports, the limits of a request, the drift thresholds, the log and the data lake; the sentences of the answers exist in the eight languages). `--poses` adds `GET /twin/poses` (the pose of every joint frame, as a `TwinState`, from the last reports of the joints and the forward kinematics of HYDRA-UMC-PHYSICS-REPLICA), `--dryrun` adds `POST /dryrun/trajectory` (a trajectory run in simulation and a verdict signed with the key of the twin; only `pass` allows anything) and `--drift` adds `POST /drift/observe` and `GET /drift` (the difference between the real and the simulated joints, with `--drift-datalake` to also send it to HYDRA-UMC-DATALAKE, over plain HTTP on a loopback address or over HTTPS with the certificate named in the configuration), `--uav-input` adds `POST /twin/uav` and `GET /twin/uav` (the position and attitude of an unmanned vehicle, from its bridge) and `--ws` opens a WebSocket on its own listener that pushes the state of the robot and of the vehicles (it needs `--poses` or `--uav-input`). A switch without the file, the file without a switch, or a route without the token stops the start. See `docs/KINEMATIC_TWIN.md`. Not tried with a real robot.

## The identity of HYDRA-UMC-SERVER (`serve --identity-key-file`)

`serve --identity-key-file FILE` (or `HYDRA_UMC_TWIN_IDENTITY_KEY_FILE`; off by default) gives the signing key of the server (its `JWT_SECRET`, 32 characters or more, read from a file and never printed). A signed token of the server (HS256 with `username`, `role` and `exp`) is then accepted next to the certify token: a viewer may read but not change, and a request with no credential is refused even on loopback, `GET /health` and `GET /metrics` included. The routes of the interlock (certify, state, predict, simulation) keep asking for the certify token after that, because they sign and move a robot model. Without the switch nothing changes.

## `verify-grasp <observation.json> [--config <verify.json>] [--check grasp|placement|pick-and-place]`

Judges a grasp and a placement only from measured poses. Exit `0` verified, `1` failed, `3` unverified (the data cannot support a
verdict: not a pass), `2` a wrong command line, file or configuration. See `docs/VERIFICATION.md`.

## `sweep [<sweep.json>] [--verify-config <verify.json>] [--format markdown|csv] [--output <file>]`

Runs a sweep of the sensitivity to physical parameters (`mass`, `friction`, `grip_force`, `noise`) and to the misalignment of the
mounting (`forward`, `lateral`, `yaw`) over a synthetic pick and place, and writes the table as Markdown (default) or CSV, to the
standard output or to a new file (never over an existing one). Without a file it runs a built-in sweep. Exit `0` ran in full, `3`
aborted (a case that cannot be evaluated is never a pass; the table says which), `2` a wrong command line, file or configuration.
A model, not a measurement of a robot. See `docs/VERIFICATION.md`.
