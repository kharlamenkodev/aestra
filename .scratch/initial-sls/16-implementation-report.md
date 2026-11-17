# Ticket 16 implementation report: stream results out incrementally

Status: implemented; review HOLD findings fixed; UNCOMMITTED in worktree `thr_m6978sgkfp-1`
for independent re-review.
Contract: [.scratch/initial-sls/issues/16-stream-results-out-incrementally.md](../initial-sls/issues/16-stream-results-out-incrementally.md).
Baseline: `9887c12e74f45d624fed8f9c5e35984501c9a8fd` (ticket 15 integrated; main `mise run ci` verified by parent).

## Review finding → fix mapping (HOLD rounds)

### Second HOLD round (N1/N2)

- **N1** — thorough validation now applies the persisted `TimelineRow` schema to every stored
  row (`self.schema.validate("TimelineRow", &row)?`) alongside the flattening check, so a
  flattenable-but-schema-invalid row (missing conventions, extra fields, negative `t_s`) is
  rejected as 500 `invalid_run_record`. Regression: `rejects_a_succeeded_record_with_a_schema_invalid_store_row`
  (removes `bandwidth_convention` from a stored row).
- **N2** — five focused regression tests for the previously unexecuted fault modes:
  - `rejects_a_succeeded_record_with_an_unflattenable_store_row` — record-level non-flattenable
    row through the public read path (`Jobs::job` → `StoredRun` thorough validation), not the
    export unit test;
  - `classifies_a_mid_body_fault_as_connection_local` — asserts `Delivery::of(Err(InvalidData))`
    classifies as `Delivery::BodyFault` (the variant, not just the error text);
  - `publishes_the_failed_record_and_keeps_the_worker_when_the_store_cannot_be_discarded` —
    occupies the `.result` path with a directory so `finish` observes both an evaluation fault
    and a failing discard; asserts the failed record is published and the worker serves the
    next job to success;
  - `rejects_a_listing_when_a_timeline_result_store_is_missing` — the light listing validation
    (`StoredRun::listed`) rejects a project whose succeeded timeline lost its store (500
    `job_storage_error`);
  - `discards_the_partial_result_store_when_recovery_interrupts_a_timeline` — a gated timeline
    left running with a partial store when its service dies is recovered by a fresh boot: the
    record becomes `failed`/`server_interrupted` and the partial `.result` is discarded.
- The N2 discard test surfaced a latent contract bug predating ticket 16: `finish` classifies
  runtime/collaborator faults as `worker_evaluation_failed`, but the persisted and public
  `JobError` enums did not admit that code, so such a record failed every later read. Fixed by
  adding `worker_evaluation_failed` to both enums (and documenting it in `server-api.md`).

### First HOLD round (P1–P8, A1–A6, S1–S5)

- **P1** — a JSON-valid but non-flattenable stored row killed the server mid-export. Fixed both
  halves: thorough record validation now flattens every stored row through the export contract
  (`StoredRow::values` in `run_record.rs`), so such a record fails as 500 `invalid_run_record`
  before streaming; and a mid-body read fault (`ErrorKind::InvalidData` from `StreamedBody`) is
  classified by `Delivery::of` as a connection-local `Delivery::BodyFault` (logged, service
  continues) instead of propagating through `serve`.
- **P2** — `finish` published after a fallible discard. Now the terminal record is published
  first and the partial store discard is best-effort (`let _ =`), matching the tick-store
  convention; a removal fault can no longer strand the job as running.
- **P3** — the bytes-only public `RunRecord` validated timeline records without store context.
  The limit is now stated on the type: structural validation only; the directory-bound
  `StoredRun` applies the full store-consistency contract.
- **P4** — the bounded-memory claim did not hold for HTTP/1.0 (framework buffers unknown-length
  bodies). Documented in `server-api.md`: chunked framing requires HTTP/1.1, which all
  first-party clients speak.
- **P5** — result-store creation did not synchronize the parent directory. `appender` now
  fsyncs the owning directory when creating the store.
- **P6** — job listings streamed every stored row for validation. `StoredRun::listed` (structure,
  summary↔snapshot, store existence) now serves `Jobs::all`; the thorough per-row check remains
  on single-record reads (`Jobs::job`, result/export).
- **P7** — recovery left a partial `.result` on interrupted timelines. `Jobs::recover` now
  best-effort discards it after committing the interrupted record.
- **A1** — the two over-length damaged-record tests: the damage moved into `DamagedStore`
  fixtures (`truncated`/`reordered_ticks` constructors, `rejection` observation); test bodies
  are now one assertion well under twelve lines.
- **A2** — the summary↔`tick_count` half of the consistency rule is now executed and observed by
  `rejects_a_succeeded_record_whose_summary_differs_from_its_snapshot` (damages `result.rows`
  to 1, asserts 500 `invalid_run_record` with the exact cause message).
- **A3** — partial-store discard is now observed: `failure_evidence` and the cancelled-timeline
  evidence assert `try_exists(<id>.result) == false` for failed and cancelled timelines.
- **A4** — `exports_a_large_timeline_with_bounded_memory` renamed to
  `exports_a_large_timeline_through_the_chunked_path`; boundedness is structural (and left to
  the ticket-17 scenario), the test observes the chunked path.
- **A5** — `appends_the_evaluated_row_to_the_job_owned_result_store` is now a single assertion
  over the `completed_store_rows` fixture (evaluation + store read moved into the fixture).
- **A6** — the deep export session's ureq agent budget raised 1 s → 10 s in
  `tests/support/export.rs` (both launch paths), matching the deep integration classification.
- **S1/S2** — `TimelineTable` slimmed to `new` + `columns` with the three row iterators behind
  the `StreamingRows` trait; the stateless per-row flattening moved to the row-bound `StoredRow`
  object (no self-clone workaround). `Routes::invalid_run_record`/`result_envelope` replaced by
  `Reply::invalid_run_record`, `ObservationEnvelope` and the `StreamedTimelineResult` /
  `StreamedTimelineExport` objects, each acting on its own state.
- **S3** — `Csv::header`/`record` are no longer public inherent behaviours; they sit behind the
  `CsvEncoding` trait (private inherent implementations).
- **S4** — `Reply`'s three-way payload with `Value::Null`/`None` sentinels replaced by
  `enum Payload { Json(Value), Attachment(Attachment), Stream(Box<StreamedReply>) }`; problem
  documents are composed via `Problem::document`/`document_with` and `FailureProblem::document`
  instead of post-hoc body mutation.
- **S5** — the policy-bearing free `deliver` removed: `send` normalizes every payload to
  `Response<Box<dyn Read + Send>>` (known length ⇒ Content-Length, unknown ⇒ chunked), and
  delivery classification is `Delivery::of`, an associated constructor.
- **P8** — `server-api.md` now states that the job store recognizes the transient
  `.pending`/`.lock`/`.progress` sidecars in addition to the two job-owned stores and the record.

## Pre-chosen contract (fixed before implementation)

- Result store: job-owned `.sls/jobs/<job_id>.result`, JSON Lines, one row per line, mirroring the
  ticket-15 `TickStore` (append session + streaming reader + discard).
- Incremental write: the timeline `controlled()` loop appends each row to the result store instead of
  accumulating a `Vec`, checkpoints unchanged, and returns the summary `{"rows": N}` which `finish()`
  stores in the job record.
- Incremental read: `/result` and JSON/CSV export for the timeline emit rows from the store one at a
  time through a new streaming `Reply` variant (chunked transfer framing); wire shapes unchanged.
- Consistency: run-record validation for a succeeded timeline checks the summary against
  `configuration.tick_count`, requires the store to be readable, its row count to equal the summary,
  and every row's `tick` to equal its zero-based index. Missing/corrupt store ⇒ invalid run record.
- The seven buffered workloads' result path is untouched; ticket-15 streaming-in behavior and tests
  unchanged (all still green); no evaluation scenario (ticket 17).
- `finish()` discards a partial `.result` store for failed/cancelled timeline jobs, so no partial
  table is ever exposed.

## Files changed

- `crates/sls-server/src/result_store.rs` + `result_store/tests.rs` — **new**: `ResultStore`
  (append/read/discard), `RowAppender`, `ResultRows`; unit tests including the three contracted names.
- `crates/sls-server/src/service_tests.rs` — **new**: `StreamedBody` framing/failure unit tests.
- `crates/sls-server/src/workload/timeline.rs` — append each row; summary result; `controlled()` gains
  the `results: &ResultStore` collaborator.
- `crates/sls-server/src/workload.rs` — `EvaluationFailure::ResultStore` variant (cause-preserving).
- `crates/sls-server/src/evaluation.rs` — bind the `.result` store for timeline jobs.
- `crates/sls-server/src/jobs.rs` — recognize the `.result` artifact; `finish` stores the summary
  (existing path) and discards the partial store on non-succeeded timelines; classify result-store
  faults as `worker_evaluation_failed`; `StoredRun` validation receives the job directory.
- `crates/sls-server/src/run_record.rs` — `StoredRun`/`StoredResult` validate summary + store
  consistency (row count, tick order, readability) with causes preserved; the bytes-only public
  `RunRecord` contract validates structure but cannot check the store (no directory context).
- `crates/sls-server/src/export.rs` — `TimelineTable` (store-backed flattening: columns, values, and
  three one-row-at-a-time byte iterators), `Record` (column-keyed row object), `Csv::header`/`record`
  reused by `encode`; buffered `TimelineFlatten` removed from `Selecting` (timeline exports stream).
- `crates/sls-server/src/service.rs` — streaming `Reply` variant (`StreamedReply`/`StreamedBody`),
  `deliver` helper, `streamed_timeline_result`, `streamed_timeline_export`, consolidated
  `invalid_run_record` arm.
- Tests: `timeline_tests.rs`, `evaluation_tests.rs`, `export/tests.rs` fixtures updated to the
  summary + store contract; `tests/http/timeline.rs` gained the four contracted integration tests plus
  manifest/format contract tests; `tests/support/export.rs` reports `Transfer-Encoding` and aligns two
  bounded-readiness waits with the 10 s integration classification.
- `.config/nextest.toml` — integration slow-timeout 1 s → 10 s (identical split to main `d5c1b02`,
  requested by the parent; unit stays 1 s); the threshold descriptions in `docs/development.md`,
  `docs/local-pipeline.md` and `docs/smoke-tests.md` were updated with the identical wording main
  used for the same change. `_typos.toml` registers this thread's opaque id, as prior tickets did.
- Docs: `docs/api/openapi.yaml` + regenerated identical `implemented-openapi.json` (streamed timeline
  result documented, `TimelineResultSummary` schema, `Job.result` oneOf), `persisted-observations-v1.json`
  (`TimelineObservation` becomes the row-count summary; `TimelineRow` retained as the store-row shape),
  `docs/api/server-api.md` (result store, summary, streaming, consistency rule, compatibility note).

## Acceptance evidence

- Result rows appended per tick, not held in memory: `timeline.rs` loop appends via `RowAppender`;
  `appends_the_evaluated_row_to_the_job_owned_result_store` (unit) and
  `appends_and_reads_rows_in_order` / `reads_rows_one_at_a_time_without_buffering` (store unit tests).
- `/result` and export read incrementally: `returns_the_streamed_time_series_from_result`
  (asserts chunked framing + full ordered series), `keeps_json_and_csv_export_row_for_row_equal`,
  `exports_the_timeline_as_json_and_csv` (unchanged expectations through the new path),
  `serves_the_timeline_manifest_from_the_result_summary`, `rejects_an_unknown_timeline_export_format_before_streaming`.
- Large result through the chunked path: `exports_a_large_timeline_through_the_chunked_path`
  (2 000 ticks, response chunked, all rows intact); boundedness is structural — the server holds
  one row at a time (store reader) and tiny_http emits chunked framing over HTTP/1.1;
  `StreamedBody` unit tests prove incremental emission and that a row failure aborts with its
  cause instead of fabricating bytes; the row failure is delivered as a connection-local
  `BodyFault` (P1) and, pre-flight, non-flattenable rows are rejected by record validation.
- Consistency: `fails_a_succeeded_record_with_a_missing_result_store`,
  `rejects_a_persisted_timeline_with_a_missing_row`, `rejects_a_persisted_timeline_with_an_out_of_order_tick`
  (all 500 `invalid_run_record`); failed/cancelled timelines expose no store
  (`classifies_zero_distance_ticks_as_invalid_link_budget_input`,
  `returns_409_for_a_cancelled_timeline` still green).
- Ticket-15 streaming-in suite unchanged and green (`streams_many_ticks_without_a_request_size_cap`,
  all admission/rejection/enqueue tests).

## Final gate

`mise run fmt` clean; complete plain `mise run ci` after the final edit: **all 18 stages PASS**
(preflight, fmt:check, check, test:smoke, clippy, docs, lint:workflows, lint:shell, lint:spelling,
machete, deny, lint:commits, test:unit, test:integration, test:e2e, test:doc, coverage,
ci:artifacts — unchanged workers/deadlines/thresholds, no retries to green).

- Tests: **1077 passed, 0 skipped** (unit + integration + e2e + smoke, as counted by nextest).
- Coverage totals (final, corrected): lines **96.45 %**, functions 95.98 %,
  regions 92.99 %; every measured file ≥ 90 % lines, including `result_store.rs` and
  `service.rs`.
- New tests: 3 contracted store unit tests + 2 store discard tests + 3 `StreamedBody`/
  `Delivery` unit tests; 4 contracted integration tests (`returns_the_streamed_time_series_from_result`,
  `exports_a_large_timeline_through_the_chunked_path`,
  `fails_a_succeeded_record_with_a_missing_result_store`,
  `keeps_json_and_csv_export_row_for_row_equal`) plus timeline manifest, export-format,
  summary-consistency, listing-summary, schema-invalid and unflattenable store rows, discard-fault
  publication, missing-store listing, recovery discard, store-discard-observation (failed and
  cancelled), and adapted store-consistency tests; evaluation unit tests for the summary and the
  appended row.

## Manual EO / Angry audit

- Objects: `ResultStore`/`RowAppender`/`ResultRows` mirror the accepted `TickStore` design (immutable,
  bind-only constructors, no getters, errors preserve causes). `TimelineTable` owns its store path and
  exposes `columns` plus the three `StreamingRows` behaviours; per-row flattening lives on the
  row-bound `StoredRow`. `StreamedTimelineResult`/`ObservationEnvelope`/`StreamedTimelineExport` act on
  their own bound state; `Reply` selects one of three `Payload` variants; delivery classification is
  `Delivery::of`. `Record`, `Csv` (behind `CsvEncoding`), and `StreamedBody` are small boundary
  objects; `StreamedBody` mutation is internal pull-state of an HTTP body adapter, like
  `TickAppender`'s buffered writes. No statics, no interior mutability, no downcasting, no
  unwrap/expect in production paths (`usize::try_from`/`u64::try_from` map errors).
- Terminal cleanup (`finish`, recovery) publishes the record before best-effort store discard, so a
  cleanup fault cannot strand a job or end the worker.
- Tests: verb-led, one assertion, expected AND observed values, fixtures own runtime/project/process
  resources and return raw observations, ephemeral ports, bounded readiness (1 s unit waits; 10 s deep
  waits matching the suite classification). New support methods only observe (no fixture assertions);
  damaged-store damage moved into `DamagedStore` fixture constructors.
- Known limits (deliberate): the public bytes-only `RunRecord` contract cannot verify store
  consistency (stated on the type; the directory-bound `StoredRun` carries the full contract); single
  record reads validate the store O(rows) with bounded memory while listings check summary and store
  existence; HTTP/1.0 clients would be buffered by the framework (documented; first-party clients use
  HTTP/1.1).

## Failure history / limits

Hold-round fixes and earlier iterations:

0. (N2) The discard-fault regression test surfaced a latent schema gap: the persisted/public
   `JobError` enums lacked `worker_evaluation_failed`, which `finish` has always produced for
   runtime/collaborator faults; the enums (and docs) now admit it.
1. (P1) A JSON-valid but non-flattenable stored row failed mid-export as an unclassified io error
   that terminated the service; now rejected by record validation (flattening contract) and, for a
   mid-stream fault, delivered as a connection-local `BodyFault`.
2. (P2) `finish` discarded the partial store before publishing; now publishes first and discards
   best-effort.
3. (S1–S5) EO shape rework: `StoredRow`, `StreamingRows`, `Payload` enum, `Delivery::of`,
   `ObservationEnvelope`/`StreamedTimelineResult`/`StreamedTimelineExport`, `CsvEncoding` surface.
4. Envelope suffix had one extra `}` (invalid streamed JSON) — caught by
   `returns_the_full_time_series_from_result`, fixed.
5. Clippy `type_complexity` — factored into the `StreamedRows`/`StreamedRowBytes`/`ResponseBody`
   aliases.
6. Clippy `result_large_err` after `Reply` grew — the streamed reply is boxed (`Payload::Stream`).
7. `typos`: a misspelling of "unparsable" in `server-api.md` — fixed; this thread's opaque id is
   registered in `_typos.toml` per project convention.
8. Clippy `redundant_pattern_matching` in a unit test — `is_err()`.
9. Coverage gate: per-file line thresholds regressed while defensive error arms accumulated; fixed
   by adding real contract tests and consolidating duplicated `invalid_run_record` construction
   into `Reply::invalid_run_record`.
10. The buffered-response test caught tiny_http's 32 KiB chunked threshold after the `Response::new`
    normalization; restored by forcing `with_chunked_threshold(usize::MAX)` for known-length bodies.
11. The 2 000-tick export test exceeds the old 1 s integration timeout; the suite uses the 10 s
    integration classification (same change as main `d5c1b02`), and the shared export fixture's
    readiness waits and ureq agent budget were aligned to it.
12. Mid-run timeouts observed once under heavy parallel load from other host processes; not
    reproducible in isolation and unrelated to the change (baseline test confirmed unaffected).

Remaining deliberate limits: `Jobs::all` listing validation checks summary + store existence
without per-row streaming (single-record reads stay thorough); the bytes-only public `RunRecord`
boundary cannot verify store consistency (stated on the type); record reads validate the store
O(rows) with bounded memory; HTTP/1.0 clients would be buffered by the framework (documented, all
first-party clients use HTTP/1.1).
