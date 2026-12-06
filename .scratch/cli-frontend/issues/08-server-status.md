# 08: `server status`

**Status:** resolved

**Blocked by:** 01, 03

**What to build:** `sls server status` reports whether a server is running and, if so, its id, port,
and version; otherwise it prints `stopped`. It discovers only and never starts a server, so a status
check has no side effects.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

Use the server crate's discover-only path — `LocalService::current()` (which probes `server.json`
and `GET /v1/health` without starting). On success, call `GET /v1/server` for the id/version and
print the port from the service record; on a stale/unavailable record, print `stopped`. `--json`
emits the raw `GET /v1/server` body (or `{"state":"stopped"}`).

## Files to change

- `crates/sls-cli/src/lib.rs` — add a `server status` subcommand with `--json`; add
  `Action::ServerStatus { json }`.
- `crates/sls-cli/src/application.rs` — handle `Action::ServerStatus`.
- `crates/sls-cli/src/client.rs` — add `server_info(port)` (reuse the `get_json` helper).

## Code to write / remove

```rust
// client.rs
pub fn server_info(port: u16) -> Result<Value, Failure>;   // GET /v1/server
```

Output: `running   server_id: <id>   port: <port>   version: <ver>`, or `stopped`.

## Tests to write

- Parse: `sls server status`, `--json`.
- Execution: with a written `server.json` + fake server answering `GET /v1/health` and
  `GET /v1/server`, assert the running line; without a live record, assert `stopped` — and assert
  the fake server was never asked to start (no spawn).
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `server status`.

## Acceptance criteria

- [x] `sls server status` prints running id/port/version, or `stopped` when absent.
- [x] It never auto-starts a server.
- [x] `--json` emits the structured form.
- [x] `mise run ci` passes.

## Comments

### Implementation (ticket 08)

- `crates/sls-cli/src/lib.rs`: `server status [--json]` subcommand, `Action::ServerStatus { json }`,
  parse mapping, `RemoteServer`/`ServerInfo` exports; parse tests
  `selects_a_discover_only_server_status`, `captures_the_status_json_flag`.
- `crates/sls-cli/src/client.rs`: `ServerInfo` trait + `RemoteServer` issuing `GET /v1/server`,
  returning the verbatim body and preserving non-200 replies as failures.
- `crates/sls-cli/src/application.rs`: the `ServerStatus` arm discovers only, through
  `Discovery::live_record()` on `<runtime>/server.json` — the exact probe `LocalService::current()`
  delegates to. `live_record()` was chosen over `current()` because `current()` collapses
  absent/stale records and genuine IO/protocol failures into one indistinguishable `Err`, while the
  ticket requires absent/stale → `stopped` but genuine failures preserved. `connect()` is never
  called and no spawn is reachable from this arm. Running line:
  `running   server_id: <id>   port: <port>   version: <ver>` (port from the discovery record,
  version from the served `server_version`; a missing version is an error, never fabricated).
  `--json` emits the raw `/v1/server` body, or `{"state":"stopped"}` when absent/stale.
- `crates/sls-cli/tests/application.rs`: `StatusProbe` fixture (controlled tiny_http listener, real
  discovery record, owned temp output/request files; `OwnedHttp::finish` propagates handler/join
  failures before outcomes, `Drop` is fallback only). `CommandRun` gained the bound listener `port`.
  Execution tests cover: running line, health→info request sequence, raw JSON with unmodeled
  fields, absent record → `stopped` with zero requests and exit 0 against an unusable executable
  (discriminates any autostart attempt), stale boot identity → `stopped` with a health-only probe,
  `--json` stopped form, and a rejected `/v1/server` → `Outcome::Failed` rather than `stopped`.
- Long-help fixture intentionally unchanged: `status` nests under `server`, so `sls --help` is
  byte-identical; the `explains_the_browser_surface_in_help` contract test passes without
  regeneration. Root regenerated the top-level help from the current binary
  (`/tmp/sls-cli-orchestration/08-regenerated-long-help.txt`) and verified it byte-identical to the
  fixture with `cmp`.

### Validation

- Baseline: ticket 07 final gate, all 23 stages PASS (`/tmp/sls-cli-orchestration/08-baseline-stages.tsv`);
  not duplicated.
- Focused checks after edits (full outputs, real exits): `cargo test -p sls-cli --lib` 56/56,
  `--test application` 72/72, `--test cli_contract` 3/3, `cargo clippy -p sls-cli --all-targets`
  clean, `mise run fmt` applied.
- Final full gate after the last edit: `mise run ci` — all 23 stages PASS, real exit 0
  (`/tmp/sls-cli-orchestration/08-ci.log`, `08-ci-exit.txt`, `08-final-stages.tsv`). Root
  independently verified the log and exit marker and saved the final stages file.
- Historical disclosure carried forward unchanged: the ticket 05 broad CSV E2E failure whose
  assertion/status were lost to worker filtering remains unexplained (its later isolated pass does
  not explain it) and is not labeled flaky.

### EO / Angry Tests assessment

Compliant by explicit self-review of the whole changed production and test support: constructors
only bind (`RemoteServer::new`, `StatusProbe::new`; `running` is a delegating secondary
constructor); behavior lives behind trait contracts (`ServerInfo`, `CommandExercise`); no utility
functions, getters, receiverless JSON builders, hidden-I/O constructors, or interior mutability;
errors preserve causes and status/body context; the wire `Value` stays at the serialization
boundary. Tests are single-assertion expressions, verb-led, under 40 nonblank lines, with explicit
diagnostic messages, typed `Outcome` distinguishing command failure from fixture/handler/join
failure, owned per-test resources with RAII cleanup on success and failure paths, ephemeral ports,
no process-global cwd mutation, and no unspecified-wording assertions. Each test discriminates a
named incorrect behavior (autostart, swallowed 500, wrong request order, dropped unmodeled JSON
fields, stale-record reuse). Automated success is not claimed as design certification; independent
review remains with the root thread.

### Independent review acceptance

Accepted after DeepSeek review attempt 1 (@thread:thr_6rq9kf9az3): final `VERDICT: PASS` for Standards, Spec, and Validation. Implementation: @thread:thr_xrw6idtrzv. Current-source `mise run ci`: 23/23 stages PASS, `exit=0`; evidence `/tmp/sls-cli-orchestration/08-ci.log`, `08-ci-exit.txt`, and `08-final-stages.tsv`.
