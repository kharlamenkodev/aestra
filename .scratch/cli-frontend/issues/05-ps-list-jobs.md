# 05: `ps` — list jobs

**Status:** resolved

**Blocked by:** 01, 02, 03

**What to build:** `sls ps` lists a project's jobs — id, state, progress, scenario label, created
time — as a table, all states by default. `--state <s>` narrows the list; `--json` emits raw data;
`-q` prints bare job ids. This is the terminal counterpart of the web UI's simulation list.

**Before starting:** read `CONTRIBUTING.md` and the standards it links (Elegant Objects, Angry
Tests), then run `mise run ci` before and after.

## Architecture

Resolve + open the project, then page through `GET /v1/projects/{id}/jobs` (the server paginates via
`cursor`; the web UI's `listAllJobs` is the prior art for walking pages). `--state` can be passed to
the server or applied client-side; both are valid — prefer the server's `state` query parameter.

## Files to change

- `crates/sls-cli/src/client.rs` — add `list_jobs(project_id, state)` that pages through to a full
  list.
- `crates/sls-cli/src/lib.rs` — add `ps` with `--state`, `-q`, `--json`; add
  `Action::Ps { project, state, quiet, json }`.
- `crates/sls-cli/src/application.rs` — handle `Action::Ps`.
- `crates/sls-cli/src/output.rs` — the jobs table (reuse the renderer from 03).

## Code to write / remove

```rust
// client.rs
pub fn list_jobs(port: u16, project_id: &str, state: Option<&str>) -> Result<Vec<Value>, Failure>;
```

Table columns: `ID`, `STATE`, `PROGRESS`, `SCENARIO`, `CREATED`. `-q` prints one id per line.

## Tests to write

- Parse: `sls ps`, `--state running`, `-q`, `--json`.
- Execution against the fake server: assert the `GET .../jobs` request carries the right `state`
  query and that paging is followed; assert table, `-q` ids, and `--json` output.
- Update `crates/sls-cli/tests/fixtures/long-help.txt` — `sls --help` now lists `ps`.

## Acceptance criteria

- [x] `sls ps` lists all jobs by default; `--state` narrows to that state.
- [x] `--json` emits the raw items; `-q` emits ids only.
- [x] Paging walks every page without looping on a repeated cursor.
- [x] `mise run ci` passes.

## Comments

### Implementation (2026-12-03)

- `crates/sls-cli/src/client.rs`: `Jobs::list(project, state)` on `RemoteJobs` pages through the
  real server envelope (`{items, next_cursor}`, `state`/`cursor` query names per
  `sls-server/src/service.rs` and the web `listAllJobs` prior art), preserves server order, keeps
  the `state` filter on every request, percent-encodes query values (`QueryValue`), aggregates raw
  items with unmodeled fields intact, and turns a repeated/cyclic cursor into an operational
  `Failure`. `Job` gained required `created_at` (mandatory in the served contract,
  `run_record.rs:262`) and optional `label`; `JobState` gained `Display`; malformed pages surface
  via `ListingDecodeError`.
- `crates/sls-cli/src/lib.rs`: `sls ps` with `--state`, `-q`, `--json` (quiet/JSON mutually
  exclusive), global `--project` → `Action::Ps`.
- `crates/sls-cli/src/application.rs`: `Action::Ps` resolves the project before any online work,
  then discover → open → list; table `ID STATE PROGRESS SCENARIO CREATED` via shared
  `Table`/`Render` (`-` only for the genuinely optional scenario label); `-q` prints one bare id
  per line and zero bytes when empty; `--json` prints one aggregate raw array (`[]` when empty).
- Tests at the approved seams: 6 parse tests plus 15 execution tests in
  `crates/sls-cli/tests/application.rs` via `PsProbe` (tiny_http listener, discovery record, owned
  temp project, exact-URL staged pages, unstaged requests fail the serving thread, `OwnedHttp::finish`
  propagates handler/join failures separately from command `Failure`): request sequence and paging,
  filter on every page, percent-encoded cursor, table values/order, quiet ids, zero-byte empty
  quiet, raw JSON with unmodeled fields, empty JSON `[]`, repeated-cursor failure, rejected and
  malformed pages as `Outcome::Failed`, missing-`created_at` failure, projectless listing failing
  before any request. Run fixtures gained realistic `created_at`. `long-help.txt` regenerated.
- Stale `CatalogExercise::run` doc reference corrected to `CommandExercise::run`.

### CI blocker: `test:web` dashboard race (ticket-05 CI work, not ticket 10)

- The first full gate failed at `test:web`:
  `Dashboard > renders_and_resumes_polling_after_a_fetch_that_outlives_several_intervals` expected
  `SUCCEEDED`/`30 000 / 30 000 ticks`, received `RUNNING`/`12 300 / 30 000` (`05-ci.log`, ci_exit=1).
- Diagnosis (diagnosing-bugs skill): 90 recorded non-reproducing runs (isolated/full/CPU-saturated;
  statuses retained, limits disclosed — non-reproduction only, not flakiness proof). A controlled
  deferred-event probe (`05-web-probe-1.log`, removed after) deterministically reproduced the
  mechanism: the test awaited `findByText(PROJECT_ROOT)`, already satisfied by the first (running)
  snapshot's render, so the final assertion raced the un-awaited second `setDetail` chain. The probe
  proves the mechanism under a controlled schedule, not the exact natural trigger.
- Fix (test-only, no production change): await `findByText("SUCCEEDED")` — text only the terminal
  snapshot renders — and restructure the changed test to one assertion with an explicit failure
  message over a composed `HeldJobFeed` observation: readonly bound inputs, two independent native
  deferred responses, explicit unexpected-poll failure, per-observation owned Storage request log
  (unique key, actual URLs, own-key cleanup), owned container/render/timers/fetch released in one
  `finally` opened before all acquisitions, with nested releases so one cleanup failure cannot
  block the rest.

### Validation history (accurate distinctions)

- `05-ci.log`: actual FAILED gate (test:web; later stages not run), ci_exit=1.
- Superseded PARTIAL runs (stopped for review corrections, never passes):
  `05-after-review-1-ci-superseded-partial.log`, `05-review-2-superseded-partial.log`,
  `05-review-2-superseded-2-partial.log`, `05-review-3-superseded-partial.log`.
- Final gate on the frozen candidate: `05-after-review-3-ci.log`, real ci_exit=0, all 23 stages
  PASS (`05-final-stages.tsv`), including full `test:e2e` and coverage.
- Historical uncertainty: one earlier broad `cargo test -p sls-cli` run failed
  `scenario::writes_the_csv_with_the_expected_columns_and_every_tick_row`; its assertion text and
  cargo exit status were lost to a grep/head pipeline, a standalone rerun passed (exit 0), and the
  cause was never established. It did not recur in the final unfiltered gate.
- Independent review: attempts 1–3 FAILED and were corrected (required `created_at` vs `-`
  sentinel; mutable fake fixture state; silent nullable release; missing assertion message; global
  storage key ownership; acquisition-outside-cleanup-scope). Attempt 4: Standards/Spec clear.

### Independent review acceptance

Accepted after DeepSeek review attempt 4 (@thread:thr_nn6gkxee35), with no Standards or Spec blockers and final `VERDICT: PASS`. Implementation: @thread:thr_a87tctgz68. Current-source `mise run ci` passed all 23 stages with `ci_exit=0`; evidence: `/tmp/sls-cli-orchestration/05-after-review-3-ci.log` and `05-final-stages.tsv`. Historical CSV uncertainty remains as documented above.
