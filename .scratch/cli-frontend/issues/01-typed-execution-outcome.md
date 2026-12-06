# 01: Typed execution outcome

**Status:** resolved

**Blocked by:** None (can start immediately)

**What to build:** Give `sls` a typed exit-code contract — 0 success, 1 operational error, 2 job
failed, 3 job cancelled — instead of today's binary 0/1. No new commands yet; existing behaviour is
preserved. This is a prefactor so the later `run`/`wait` tickets can return 2/3 without reworking
every already-landed command.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

`Execution` (`Application::execute`) is the single seam between argument parsing and the OS process.
Today it returns `Result<(), Failure>` and `main.rs` prints the error and exits 1. Introduce an
`ExitCode` enum so a command can signal "job failed" (2) or "job cancelled" (3); operational errors
stay on the `Failure` path (exit 1).

## Files to change

- `crates/sls-cli/src/application.rs` — change the `Execution` trait and `Application::execute`
  return type; update each match arm from `Ok(())` to `Ok(ExitCode::Success)`.
- `crates/sls-cli/src/main.rs` — map the outcome to `std::process::exit`.
- `crates/sls-cli/tests/application.rs` — update the shutdown-rejection test to the new signature.

## Code to write / remove

```rust
// application.rs — replace Result<(), Failure> with a typed outcome
pub enum ExitCode { Success, Failed, Cancelled }
impl ExitCode {
    pub fn as_i32(self) -> i32 {
        match self { Self::Success => 0, Self::Failed => 2, Self::Cancelled => 3 }
    }
}
pub trait Execution {
    fn execute(&self) -> Result<ExitCode, Failure>;
}
```

```rust
// main.rs — replace the if-let that always exits 1
match result {
    Ok(code) => std::process::exit(code.as_i32()),
    Err(error) => { eprintln!("sls: {error}"); std::process::exit(1); }
}
```

## Tests to write

- A unit test asserting `as_i32()` maps Success→0, Failed→2, Cancelled→3.
- `crates/sls-cli/tests/application.rs` and `tests/cli_contract.rs` must stay green (the
  `Failure`/exit-1 path is unchanged).

## Acceptance criteria

- [x] `execute` returns `Result<ExitCode, Failure>`.
- [x] `main.rs` exits 0 on success, 1 on `Failure`, and 2/3 for the new codes.
- [x] Existing CLI tests pass; no user-visible behaviour change.
- [x] `mise run ci` passes.

## Comments

### Implementation notes (2026-12-03)

- `crates/sls-cli/src/application.rs`: added the public `ExitCode` enum
  (`Success`/`Failed`/`Cancelled`); `Execution::execute` and
  `Application::execute` now return `Result<ExitCode, Failure>`; every match
  arm maps its `()` success to `ExitCode::Success`. The ticket's illustrative
  inherent `as_i32()` became `impl From<ExitCode> for i32` because the EO
  policy limits a concrete type's public inherent methods to construction;
  the trait implementation carries the identical 0/2/3 mapping contract.
- `crates/sls-cli/src/main.rs`: the binary maps `Ok(code)` to
  `std::process::exit(i32::from(code))` and keeps the `Failure` path at exit 1.
- `crates/sls-cli/src/lib.rs`: re-exports `ExitCode`.
- `crates/sls-cli/tests/application.rs`: unchanged; the shutdown-rejection
  observation (`result.is_err()`) is signature-compatible and still passes.
- Tests added (unit, in `application.rs`): `maps_success_to_exit_zero`,
  `maps_a_failed_job_to_exit_two`, `maps_a_cancelled_job_to_exit_three` — one
  assertion each over the public `From<ExitCode> for i32` contract; each
  catches a wrong exit-code constant for its variant.
- EO/Angry Tests review: `ExitCode` is an immutable domain choice enum with
  trait-based behavior (no inherent public methods, no getters); `main.rs`
  stays a mechanical adapter at the executable boundary. New tests are
  verb-led, single-assertion with failure messages, fast, and isolated. No
  rule weakened, no suppression added.

### CI evidence

- Baseline `mise run ci` before any edit: PASS, all 23 stages (stage log
  preserved by the orchestrator at `/tmp/sls-cli-orchestration/01-baseline-stages.tsv`).
- Final `mise run ci` after the last source/test edit: PASS, all 23 stages
  (`target/ci/stages.tsv`), 267/267 instrumented coverage tests including the
  three new `application::tests::maps_*` cases; integration 157 s, E2E 302 s,
  ui-e2e 168 s, coverage PASS (workspace lines 73.74%). No retries, no worker
  overrides.

### Independent review (2026-12-03)

- PASS on attempt 1 of 5: @thread:thr_6b9tzd6k5x (DeepSeek V4.1 Flash 1017).
- No blocking Standards or Spec findings. Full review: `/tmp/sls-cli-orchestration/01-review-1.md`.
- Implementation: @thread:thr_s3rbvk6sp5 (kimi-for-coding, low reasoning).
- Final local `mise run ci`: all 23 stages PASS; saved log and stage report in `/tmp/sls-cli-orchestration/`.
