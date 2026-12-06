# 07: `wait` — re-attach to a job

**Status:** resolved

**Blocked by:** 01, 02, 03, 04

**What to build:** `sls wait <job-id>` blocks until an existing job reaches a terminal state and
exits 0 (succeeded), 2 (failed), or 3 (cancelled). `--progress` renders a live updating progress
line. It re-attaches to jobs started elsewhere (a detached `run`, the web UI, or a previous
session).

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

This reuses the attach/poll loop built in ticket 04: resolve the project, open it, then poll
`GET /v1/projects/{id}/jobs/{job}` until terminal, mapping the terminal state to `ExitCode`. The only
new surface is `--progress` and the fact that the job already exists (no launch).

## Files to change

- `crates/sls-cli/src/lib.rs` — add `wait <job-id>` with `--progress` and `--json`; add
  `Action::Wait { job, project, progress, json }`.
- `crates/sls-cli/src/application.rs` — handle `Action::Wait`, reusing the poll loop from `run`.

## Code to write / remove

Factor the attach loop from ticket 04 into a shared helper (e.g. `attach(port, project_id, job_id,
progress) -> Result<ExitCode, Failure>`) so `run` (attach mode) and `wait` both call it.

## Tests to write

- Parse: `sls wait <id>`, `--progress`.
- Execution against the fake server: poll until terminal and assert exit 0/2/3; assert `--progress`
  emits updating lines; assert a missing job is an operational error (exit 1).
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `wait`.

## Acceptance criteria

- [x] `sls wait <id>` blocks to terminal and exits 0/2/3; `--progress` shows live progress.
- [x] It reuses the same attach loop as `run`, not a duplicate.
- [x] `mise run ci` passes.

## Comments

### Implementation evidence (2026-12-03, ticket 07)

- `crates/sls-cli/src/lib.rs`: added `wait <job-id>` with `--progress` and `--json` (no `-q`);
  `Action::Wait { job, project, progress, json }`; parse tests for defaults, flag binding, the
  project override, `-q` rejection, and the missing job id.
- `crates/sls-cli/src/application.rs`: `Action::Wait` resolves the project (offline failure before
  any online work), opens it, and polls the existing job through the ticket-04 `Polling`/`Attachment`
  loop — no duplicated loop, no launch, `Jobs` trait unchanged at four methods. The new immutable
  `Terminal` object maps the terminal record to `(ExitCode, summary)` and is shared by attached
  `run` and `wait`. `--json` prints exactly the raw terminal record (unmodeled fields preserved);
  the default prints the human summary; `--progress` routes progress to the diagnostics stream and
  the default is silent via the `Silent` discard `Report` in `crates/sls-cli/src/output.rs`.
- `crates/sls-cli/tests/application.rs`: `WaitProbe` at the approved `Application::execute` seam
  (controlled `tiny_http` service, real discovery record, owned temp project/output files; staged
  sequential polls; any launch or unstaged request fails the serving thread; `OwnedHttp::finish`
  propagates handler/join errors before outcomes are observed). Eleven tests cover the request
  route/no-launch, terminal exit 0/2/3, default stderr silence, `--progress` lines, the raw JSON
  record, a 404 missing job as an operational failure (exit 1), and the projectless failure with
  zero online contact.
- `crates/sls-cli/tests/fixtures/long-help.txt`: regenerated; `sls --help` lists `wait`.

### CI evidence

- Baseline: ticket 06 final gate validated the exact pre-edit source
  (`/tmp/sls-cli-orchestration/06-ci.log`, `06-ci-exit.txt` = 0); not duplicated.
- Focused checks after the final edit: `cargo test -p sls-cli --lib` (54 passed),
  `--test application` (61 passed), `--test cli_contract` (3 passed), `mise run fmt`,
  `mise run clippy` clean.
- Full gate after the final edit: one `mise run ci` run, all 23 stages PASS, real exit 0
  (`/tmp/sls-cli-orchestration/07-ci.log`, `07-ci-exit.txt`, `07-final-stages.tsv`).

### EO / Angry Tests assessment

Explicit self-review of all changed production and test-support code: constructors only bind;
`Terminal`, `Polling`, and `Silent` are immutable small objects with contract-based behaviors;
no private/static utility helpers, receiverless builders, hidden-I/O constructors, getter-based
domain objects, or shared mutable fake memory were introduced. Tests use one final assertion each,
verb-led names, explicit diagnostic messages, no comments or hidden fixture assertions, no
unspecified-wording assertions, typed `Outcome` separating command failure from fixture failure,
owned cleanup on success and failure paths, and no process-global cwd mutation. No violations
found.

### Independent review acceptance

Accepted after DeepSeek review attempt 1 (@thread:thr_yr6tru8wc3): final `VERDICT: PASS` for Standards, Spec, and Validation. Implementation: @thread:thr_nf38g8p8cc. Current-source `mise run ci`: 23/23 stages PASS, `ci_exit=0`; evidence `/tmp/sls-cli-orchestration/07-ci.log`, `07-ci-exit.txt`, and `07-final-stages.tsv`.
