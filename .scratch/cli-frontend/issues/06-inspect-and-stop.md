# 06: `inspect` and `stop`

**Status:** resolved

**Blocked by:** 01, 02, 03

**What to build:** `sls inspect <job-id>` shows a job's full detail — state, scenario label,
progress, created/started/finished times, resolved configuration, provenance, and error — as text by
default and raw JSON with `--json`. `sls stop <job-id>` cancels a queued or running job and prints
the resulting state. Both share the same single-job-by-id path.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

Two verbs, one pattern: resolve the project, open it, then hit one job route —
`GET /v1/projects/{id}/jobs/{job}` for inspect, `POST /v1/projects/{id}/jobs/{job}/cancel` for stop.
Inspect's text view mirrors the web UI Dashboard's fields (the `MetaGrid` + `ConfigurationSection`
data, minus the browser styling).

## Files to change

- `crates/sls-cli/src/client.rs` — add `job(project_id, job_id)` and `cancel(project_id, job_id)`.
- `crates/sls-cli/src/lib.rs` — add `inspect <job-id>` (`--json`) and `stop <job-id>`; add
  `Action::Inspect { job, project, json }` and `Action::Stop { job, project }`.
- `crates/sls-cli/src/application.rs` — handle both actions.

## Code to write / remove

```rust
// client.rs
pub fn job(port: u16, project_id: &str, job_id: &str) -> Result<Value, Failure>;
pub fn cancel(port: u16, project_id: &str, job_id: &str) -> Result<Value, Failure>;
```

Inspect text layout: `State`, `Scenario`, `Progress`, `Created`/`Started`/`Finished`, the resolved
`Configuration`, `Provenance`, and `Error` (present only when the job failed).

## Tests to write

- Parse: `sls inspect <id>`, `sls stop <id>`, `--json`.
- Execution against the fake server: inspect asserts `GET .../jobs/{job}` and the text/`--json`
  output; stop asserts `POST .../jobs/{job}/cancel` and the printed resulting state. Also assert a
  missing job (404) surfaces as an operational error (exit 1).
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `inspect` and `stop`.

## Acceptance criteria

- [x] `sls inspect <id>` shows state/progress/configuration/provenance/error; `--json` emits the raw detail.
- [x] `sls stop <id>` cancels and prints the resulting state.
- [x] A missing job reports a clean operational error (exit 1).
- [x] `mise run ci` passes.

## Comments

### Implementation (2026-12-03)

- `crates/sls-cli/src/client.rs`: `Jobs::cancel(project, job)` posts to the existing
  `/v1/projects/{p}/jobs/{j}/cancel` route with an empty object, accepts the server's 200/202, and
  decodes the returned record; any other status (including 404) is an operational `Failure`. The
  `Job` wire decode gained `started_at`/`finished_at` (`Option<String>`), matching the server's
  actual run-record shape. Inspect reuses the ticket-04 `Jobs::job` GET.
- `crates/sls-cli/src/lib.rs`: `inspect <job-id> [--json]` and `stop <job-id>` subcommands;
  `Action::Inspect { job, project, json }` and `Action::Stop { job, project }`; the global
  `--project` flag binds to both. No `-q` (spec limits it to `run`/`ps`).
- `crates/sls-cli/src/application.rs`: both arms resolve the project via `ProjectSelection` before
  any online work, then discover the service, open the project, and call one job route. Inspect
  text renders State, Scenario, Progress, Created/Started/Finished (when served), the verbatim
  resolved Configuration and Provenance, and Error only when the record carries one — the CLI
  analogue of the Dashboard's MetaGrid/ConfigurationSection/ErrorCard fields. `--json` prints the
  verbatim served record. Stop prints `job <id> <state>` from the returned record; a running job
  whose cancellation is only requested (HTTP 202) prints `running`, never a fabricated `cancelled`.
- Tests: 5 parse tests (selection, `--json`, stop, project override, missing id) plus a `JobProbe`
  execution fixture (controlled `tiny_http` service, real discovery record, owned temp project and
  output files) with 12 tests covering the request routes, full text detail, failed-job error line,
  raw-JSON field preservation, cancelled vs running stop states, 404 → operational failure for both
  verbs, and projectless failure without any server contact. Fixtures mirror the real served record
  shape (`submitted_server_id`, `record_version`, `cancellation_requested`, `admission_sequence`,
  `configuration`, `provenance`, `error{code,message}` per `jobs.rs` and the web `JobDetail`).
  Unstaged requests fail the serving thread, so fixture mismatches cannot masquerade as command
  failures; `OwnedHttp::finish` propagates handler/join errors on the normal path.
- `crates/sls-cli/tests/fixtures/long-help.txt` regenerated; `sls --help` now lists `inspect` and
  `stop`. No new server routes, no numerical changes.

### Validation evidence

- Baseline: ticket-05 final full gate validates the exact pre-edit source
  (`/tmp/sls-cli-orchestration/06-baseline-stages.tsv`, `05-after-review-3-ci.log`); fixed review
  snapshot `/tmp/sls-cli-orchestration/06-before`.
- Focused checks with real exit codes and full retained logs (no status-masking pipelines):
  `mise run fmt` exit 0 (`06-fmt.log`); `cargo test -p sls-cli --lib` exit 0 (`06-lib.log`);
  `cargo test -p sls-cli --test application` exit 0, 50 passed (`06-application.log`);
  `cargo test -p sls-cli --test cli_contract` exit 0 (`06-contract.log`);
  `cargo clippy -p sls-cli --all-targets -- -D warnings` exit 0 (`06-clippy.log`).
- Final gate on the frozen candidate: single `mise run ci`, real `ci_exit=0`, all 23 stages PASS
  (`/tmp/sls-cli-orchestration/06-ci.log`, `06-ci-exit.txt`, `06-final-stages.tsv`), including
  full `test:e2e` and coverage.

### EO / Angry Tests assessment

- EO: constructors only bind (`JobProbe::new`, `Inspection::new`, `RemoteJobs`); behavior lives on
  trait contracts (`Jobs::cancel`, `CommandExercise::run`) or receiver-bearing objects
  (`Inspection::text`); wire records (`JobMetadata` extensions) stay at the serialization
  boundary; errors preserve the served status and body; no receiverless helpers, no interior
  mutable fake fields (staged routes move into the serving thread), no process-global cwd mutation.
- Angry Tests: one final assertion expression per test with an explicit diagnostic message,
  verb-led snake_case names, under 40 nonblank lines, no comments, typed `Outcome` distinguishing
  command failure from fixture/handler/join failure, owned tempdir/ephemeral-port resources with
  RAII cleanup on success and failure, and no assertions on unspecified error wording (404 cases
  assert only the `Failed` category). Automated success does not by itself certify these rules;
  this assessment is the explicit design review.

### Independent review acceptance

Accepted after DeepSeek review attempt 1 (@thread:thr_hcjkxz2ymz), final `VERDICT: PASS` for Standards, Spec, and Validation. Implementation: @thread:thr_nfueb5xfqz. Current-source `mise run ci`: 23/23 stages PASS, `ci_exit=0`; evidence `/tmp/sls-cli-orchestration/06-ci.log`, `06-ci-exit.txt`, and `06-final-stages.tsv`.
