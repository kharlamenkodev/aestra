# 04: `run` — launch a job with attach/detach

**Status:** resolved

**Blocked by:** 01, 02, 03

**What to build:** `sls run <scenario-id>` admits and launches a job, then **attaches** — blocks,
shows progress, and exits 0 (succeeded), 2 (failed), or 3 (cancelled). `--detach` prints the job id
and returns immediately; `-q` prints the bare id. This is the Docker-`run`-style heart of the CLI.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

`run` composes the pieces from 02 and 03: resolve the project root (global `--project` or cwd
discovery), `POST /v1/projects` to obtain the project id (idempotent), `POST
/v1/projects/{id}/scenarios/{scenario}/jobs` to launch, then either detach or attach. Attach polls
`GET /v1/projects/{id}/jobs/{job}` every ~1s until terminal. This is also where the exit-code
contract from 01 first pays off.

## Files to change

- `crates/sls-cli/src/client.rs` — add `open_project(root) -> project_id`, `launch(project_id,
  scenario_id) -> job`, and a `poll_job(project_id, job_id) -> job` plus an attach loop.
- `crates/sls-cli/src/lib.rs` — add `run <scenario-id>` with `--detach`, `-q`, `--json`; add
  `Action::Run { scenario, project, detach, quiet, json }`.
- `crates/sls-cli/src/application.rs` — handle `Action::Run` (resolve → open → launch → attach or
  detach → print id / exit code).

## Code to write / remove

```rust
// client.rs
pub fn open_project(port: u16, root: &Path) -> Result<String, Failure>;   // POST /v1/projects
pub fn launch(port: u16, project_id: &str, scenario_id: &str) -> Result<Value, Failure>;
pub fn poll_job(port: u16, project_id: &str, job_id: &str) -> Result<Value, Failure>;
```

Attach loop: poll every ~1s; while `queued`/`running`, render one updating progress line
(`completed / total` points) when the job carries a total; on terminal, print the state (and the
error when failed) and map to `ExitCode` (succeeded→0, failed→2, cancelled→3).

## Tests to write

- Parse: `sls run two-ue`, `--detach`, `-q` all map to the right `Action`.
- Execution against the fake server (prior art: `tests/application.rs`): assert the requests —
  `POST /v1/projects` then `POST .../jobs` then (attach) repeated `GET .../jobs` — and assert exit
  codes 0/2/3 from staged `succeeded`/`failed`/`cancelled` responses; `--detach` prints the id and
  exits 0; `-q` prints the bare id.
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `run`.

## Acceptance criteria

- [x] `sls run <id>` blocks to terminal and exits 0/2/3; `--detach` returns immediately with the id; `-q` prints only the id.
- [x] Progress is shown while running; the final state (and failure error) is printed.
- [x] The project is opened idempotently and the scenario is launched by slug id.
- [x] `mise run ci` passes.

## Comments

### Implementation notes (2026-12-03, Kimi implementation child)

- `crates/sls-cli/src/client.rs`: reusable job/project client contracts as stateful objects with
  trait contracts and code-free constructors — `Projects`/`RemoteProjects` (`POST /v1/projects`,
  accepting the server's 200/201 idempotent replies and returning the served id) and
  `Jobs`/`RemoteJobs` (`launch`: `POST /v1/projects/{p}/scenarios/{s}/jobs` expecting 202; `job`:
  `GET /v1/projects/{p}/jobs/{j}` expecting 200). `Job`/`JobState` decode the actual served record
  read from the route definitions (`state` queued/running/succeeded/failed/cancelled,
  `progress.completed_points`/`total_points`, `error.message`) plus the verbatim record, so
  `--json` never drops unmodeled fields. No new routes; no numerical or physical changes.
- `crates/sls-cli/src/attach.rs`: the `Attachment`/`Polling` attach loop (poll → terminal return,
  otherwise render `completed / total points` to the bound progress boundary and pause ~1s),
  factored so ticket 07 `wait` reuses it without duplicating the loop.
- `crates/sls-cli/src/application.rs`: `Action::Run` resolves the project through the shared
  `ProjectSelection` BEFORE any online work, then opens → launches → detaches (no poll, prints the
  admitted id, exit 0) or attaches (terminal state mapped to `ExitCode` 0/2/3; operational errors
  stay on the `Failure`/1 path). `Application` now binds a second `diagnostics: Box<dyn Report>`
  capability; `main.rs` supplies `StandardOutput`/`StandardError` (new in `output.rs`), so progress
  never pollutes stdout. Constructors remain bind-only.
- Output contract: default attached prints the id then the terminal summary
  (`job <id> succeeded|cancelled`, `job <id> failed: <served message>`); `-q` prints ONLY the bare
  job id (attached too); `--json` prints exactly one raw structured job record — the admitted job
  detached, the terminal job attached; `-q`/`--json` are mutually exclusive (clap conflict).
- `crates/sls-cli/src/lib.rs`: `run <scenario-id>` subcommand with `--detach`, `-q`, `--json`,
  `Action::Run { scenario, project, detach, quiet, json }`, and parse tests for the attach default,
  each flag, the quiet/json conflict, the global `--project` interaction, and the missing-scenario
  error. The retired-run parse test was removed because the surface is intentionally reintroduced.
  `crates/sls-cli/tests/fixtures/long-help.txt` regenerated (lists `run`).
- Tests (`crates/sls-cli/tests/application.rs`): the approved dominant seam — a controlled
  `tiny_http` listener plus a written discovery record and an initialized temp project selected via
  `--project`. `RunProbe` answers health/open/launch and staged job polls in order; an unstaged
  poll fails the serving thread and surfaces through `OwnedHttp::finish`, so fixture mismatches
  stay separate from the expected command `Outcome` (`Exit(i32)`/`Failed`). Fifteen
  single-assertion tests cover the request sequences (open → launch, no poll when detached), exit
  codes 0/2/3 from staged succeeded/failed/cancelled replies, the id + terminal summary (including
  the served failure message), stderr progress (`3 / 12 points`), bare-id quiet output, both JSON
  modes with unknown fields preserved, and projectless failure with zero online requests. Raw wire
  reply literals only; no JSON-building fixture constructors, no shared mutable fake state, no
  error-wording assertions, no polling-schedule tests.
- CI evidence: the full `mise run ci` after the final frozen edit passed all 23 stages, exit 0;
  log `/tmp/sls-cli-orchestration/04-ci.log` (ends `CI_EXIT=0`), stages
  `/tmp/sls-cli-orchestration/04-final-stages.tsv` (verified identical to `target/ci/stages.tsv`).
  The pre-edit baseline was the ticket-03 post-review gate. Focused checks before the gate:
  `cargo test -p sls-cli` (38 unit, 22 application, 3 contract, plus project and smoke suites) and
  `cargo clippy -p sls-cli --all-targets -- -D warnings`, all clean. EO/Angry Tests compliance was
  reviewed separately by hand (bind-only constructors including delegating secondary constructors,
  trait-contract behavior, single-assertion verb-led tests, typed outcome categories); automated
  success does not certify it. DeepSeek review attempt 1 passed Standards and Spec.

### Independent review (2026-12-03)

- PASS on attempt 1 of 5: @thread:thr_a3j75inpy8 (DeepSeek V4.1 Flash 1017). Standards, Spec, and final Validation have no blockers.
- Current full local `mise run ci`: 23/23 stages PASS, CI_EXIT=0 (`/tmp/sls-cli-orchestration/04-ci.log`); stage report `04-final-stages.tsv`.
- Implementation: @thread:thr_xeeb5nvugn (kimi-for-coding, low reasoning). Full report: `/tmp/sls-cli-orchestration/04-review-1.md`. Optional suggestions remain non-blocking.
