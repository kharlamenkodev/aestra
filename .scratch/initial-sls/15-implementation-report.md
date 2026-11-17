# Ticket 15 implementation report: Stream large scenarios into job storage

## Review remediation (round 2): finding → fix mapping

Blocking findings from the independent review and their fixes (all verified by the final gate):

- **S1 (truncated stream accepted silently).** The stream now requires an `X-Tick-Count: N`
  (N ≥ 1) header declaring the exact frame count; a line count that differs from the
  declaration — including any truncation at a line boundary, where tiny_http returns EOF
  rather than an error from both `EqualReader` and the chunked `Decoder` — is rejected with
  422 and the partial store is discarded. Missing/invalid header → 400 `invalid_tick_count`.
  New tests abort a valid Content-Length body (declared above tiny_http's 1024-byte
  eager-read threshold, where the lazy path applies) and a valid chunked body at a line
  boundary; both prove `[422, invalid_configuration, store absent, queued]`. The
  corrupt chunk-size case survives only as the malformed-line test, which asserts the
  decoded-chunk failure detail.
- **S2 (store write failures must be 500).** The admission loop classifies three outcomes:
  body read/parse/frame/consistency failures → 422 `invalid_configuration`; store
  create/write/sync failures → 500 `job_storage_error`; completion races → 409
  `ticks_refused`. A new unit test injects ENOSPC by pointing `StreamedTicks` at a pending
  path symlinked to `/dev/full` and asserts the `Storage` classification; route-level 500
  mapping is covered by the unwritable-store and unpublishable-store HTTP tests.
- **S3 (timeline TOML without `[[ticks]]` hung).** The CLI rejects such configurations
  locally before contacting any service (`timeline configurations require a [[ticks]]
  array`), and cancels the admitted job when streaming fails.
- **S4 (1 s global deadline = de-facto tick cap).** The streaming client no longer sets a
  total-time deadline; it bounds only per-read stalls (30 s), so transfer time does not cap
  the tick count. (`HttpClient::agent(global, per_read)` builds both bounded and unbounded
  agents.)
- **T1 (ignored `_ticks` through 7/8 workloads).** `CooperativeEvaluation::controlled`
  reverted to `(progress)`; the timeline gains a narrow `TimelineEvaluation` contract whose
  `controlled(&TickStore, progress)` binds the job-owned store collaborator at the
  evaluation site. `Workload::controlled` retains a defensive arm for a timeline without a
  store.
- **T2 (procedural 90-line route).** The streaming admission is now the `StreamedTicks`
  object (`accept(&mut dyn BufRead) -> Result<u64, TickRejection>`) over `TickAppender`;
  the route only selects/ translates outcomes. The "awaiting ticks" predicate lives in one
  place (`TickAdmission::admit_ticks`), which runs under the job lock.
- **T3 (three over-length tests).** The tick generation/mutation/snapshot-stripping moved
  into fixture behaviors (`Scenario::large`, `Scenario::completed_static_wire`,
  `Streamed::refused_ticks_evidence`, `StreamedService::foreign_ticks_evidence`,
  `StreamedProject::noncanonical_ticks_status`, `two_line_body`, `AdmittedJob::large_stream`);

- **T4 (Streamed god-object).** Split into `StreamedService` (boot, raw requests, open),
  `StreamedProject` (bound route path, admission, store path, teardown cancel),
  `AdmittedJob` (per-job evidence), and `TickStream` (cross-project streaming). The mutable
  path reassignment is gone: each project binds its route path at open.
- **T5 (weak oracles).** The four frame tests assert the exact contract message; the
  job-owned-store test asserts an observation tuple `[true, 2]`; abort/malformed/empty
  tests assert `[status, code, store-absent, state]` tuples.
- **S5 (empty stream left the store file).** With the pending-store design the empty/mismatch
  path always discards; the empty-stream test observes store absence.
- **S6 (no serialization with cancellation/second stream).** Streams write to a unique
  `<uuid>.pending` file (a recognized job-store artifact, ignored by listings and retained
  like other pending files); completion takes the job lock, re-verifies the job is still
  awaiting ticks, publishes by atomic rename, records `tick_count` and enqueues — a racing
  cancellation or second stream now gets 409 `ticks_refused`, not 500.
- **S7 (durability + store errors boot-fatal).** `TickStore::publish`/`discard`
  synchronize the parent directory like `LocalRecord::publish`; a missing/damaged store at
  execution is classified as `EvaluationFailure::TickStore`, finishing the job with
  `worker_evaluation_failed` instead of terminating the worker.
- **S8 (record contract changed within record_version 1).** Documented in
  `server-api.md` (unreleased; pre-change development records are not re-readable; no
  migration implied).
- **S9 (non-canonical `/ticks` bypassed the cap).** The uncapped body path is selected only
  for the exact canonical route shape (method, `v1/projects/{uuid}/jobs/{uuid}/ticks`);
  other paths ending in `/ticks` go through the capped `JsonBody` boundary (test asserts
  415 for a trailing-slash variant).
- **S10 (single-line memory exposure).** Documented explicitly in the OpenAPI `/ticks`
  description and `server-api.md`: the body is buffered one line at a time, so a single
  tick line must fit in memory; no explicit line-length cap is enforced.
- **T6 (fixture constructors acquiring resources; ignored fields).** `StoreSpace` binds a
  prefix and acquires its directory through an `acquire()` behavior; the HTTP `Scenario`
  stores its frames per instance and `series()`/`failure_evidence` use the fixture's own
  frames.
- **T7 (dead fallbacks and duplication).** The `resolved["ticks"]` fallbacks in `jobs.rs`
  and `run_record.rs` are removed; static-node and frame range validation share the
  `NodeLimits` object; the three ureq agent constructions are deduplicated behind
  `HttpClient::agent(global, per_read)`.

## Review remediation (round 4): finding → fix mapping

- **F1 (four tests over the 12-line limit).** The bodies moved into fixture behaviours:
  a shared `execute_configuration` for the CLI configuration tests, a recording/dropping
  `peer` fixture with `rejection_evidence`/`cancels` observations for the CLI cancel
  tests, `timeline_with_store`/`complete_rows` for the evaluation test,
  `AdmittedJob::missing_declared_evidence` for the header test, and
  `AcquiredStore::full_device_pending`/`one_line_body` for the ENOSPC test. Precise
  claim, verified by a string-aware audit over every `#[test]` body in the workspace
  after this round: **every new ticket-15 test body is at or below eleven nonblank
  lines.** The only two bodies above eleven anywhere are the pre-existing
  ticket-13 tests `rejects_a_scenario_missing_the_gnb_node` and
  `rejects_a_scenario_missing_the_ue_node` (12 lines each, byte-identical to the
  ticket-13 baseline), which the ticket-13/14 reviews accepted under the repo's
  ≤12-line convention; they are outside ticket-15 scope and were left untouched.
- **F2 (tests passing for the wrong reason).**
  - Nonfinite ticks: the client now validates finiteness explicitly (`finite` walk over
    the parsed TOML frames) _before_ serialization and before admission, with the exact
    `timeline ticks must be finite numbers` observable through `execute()` against an
    unreachable port — proving no client contact. (serde_json alone was not a reliable
    guard: nonfinite TOML floats serialize as `null`.)
  - Cancel observation: the peer fixture records every request; the 422 test asserts
    exactly one `POST /cancel`, and a new transport-failure variant (peer drops the
    `/ticks` request unanswered) asserts the cancel is still issued exactly once after
    admission.
  - Timeline evaluation: the assertion now compares the observed row identity
    (`[[tick, ue_position_m]] == [[0, [100.0, 0.0, 1.5]]]`), distinguishing "evaluated
    the stored tick" from "zero ticks".
- **F3 (job not cancelled on post-admission tick failure).** Tick shape, finiteness and
  serialization now run _before_ the job is admitted (`tick_lines` ahead of
  submission), and `stream_ticks` attempts the cancel on _any_ post-admission error —
  transport failures included, not only non-202 statuses. Both the 422 path and a
  genuine transport-failure path are tested with cancel-count observations.
- **N1 (predicate stated as living once).** Corrected: the "awaiting ticks" predicate is
  enforced authoritatively once, under the job lock, in `TickAdmission::admit_ticks`;
  the route additionally keeps a pre-check so obviously ineligible jobs (unknown,
  non-timeline, not awaiting) are refused before their request body is drained. The
  round-2 report text overstated this as a single location.
- **N2 (stale claims corrected).** The minimum per-file _line_ coverage in the last
  green gate is `sls-server/src/service.rs` 90.53% (`sls-cli/src/main.rs` is 90.32% in
  _regions_; its lines are 100%). The abort wording now reads: genuine aborts are the
  Content-Length and chunked truncation tests; the corrupt chunk-size case remains only
  as the malformed-line test.
- **N3 (discard oracle scope).** The HTTP-level discard oracles observe absence of the
  final `<id>.ticks` store; discard of the intermediate `<uuid>.pending` store is
  covered by the `StreamedTicks` unit tests. Stated explicitly here.
- **N4 (client-side memory bound).** The CLI materializes one JSON line per tick in
  memory before streaming (server-side memory stays one line at a time). This
  client-side bound is now documented in `server-api.md`.

## Coverage-driven additions (round 3)

The post-remediation gate surfaced two per-file coverage drops in the new paths;
both are now covered by focused tests:

- `sls-cli/src/submission.rs`: a unit test rejects nonfinite (NaN) TOML tick frames
  before streaming (the serialization error arm), and a unit test drives the
  cancel-on-failure path against a real loopback peer that answers 422, asserting the
  `tick streaming failed (422)` outcome. Tick serialization now converts the TOML frame
  directly to JSON (TOML floats include NaN/Infinity, which cannot enter JSON).
- `sls-server/src/evaluation.rs`: unit tests drive a complete timeline through
  `NumericalEvaluation` from a real job-owned store in an owned directory, and assert a
  missing store classifies as `EvaluationFailure::TickStore` (job-level
  `worker_evaluation_failed`, not boot-fatal). `EvaluationOutcome` gained `Debug` for
  diagnostics.

## Baseline and scope

- Worktree: this bb thread's dedicated ticket-15 checkout (thread id `eyawgxut49`).
- Baseline: `main` at `3b925d178db07506c5572d0d583e079747aace89` (ticket 14 integrated).
- Scope delivered: streaming scenario admission (streaming in only). No incremental result
  streaming (ticket 16), no evaluation scenario (ticket 17). The seven existing workloads keep
  the capped JSON body admission unchanged; sls-core, persistence/recovery and scientific
  fixtures are untouched except where the timeline record contract required it.
- Everything is left UNCOMMITTED for independent review.

## Pre-chosen contract (from `.scratch/initial-sls/issues/15-stream-large-scenarios-into-job-storage.md`)

Adopted literally:

1. **Two-phase admission.** `POST /v1/projects/{id}/jobs` with the static configuration
   (no `ticks`, or empty) → 202 + job id, recorded `queued` with zero total points and **not
   enqueued**. `POST /v1/projects/{id}/jobs/{job}/ticks` with a streamed JSON Lines body (no
   65536-byte cap, no tick-count limit) → each line validated and appended to the job-owned
   `.sls/jobs/<id>.ticks` store; on stream completion the server records `tick_count`,
   synchronizes the store and only then enqueues the job.
2. **Bounded memory.** The ticks body is read line-by-line through a `BufReader`; the tick
   store appends one line at a time; the worker reads ticks one at a time through a streaming
   line reader (memory stays bounded to one tick frame).
3. **Worker reads ticks from the store.** `JobEvaluation::evaluate` receives the job
   directory; the timeline workload opens `<directory>/<job_id>.ticks` and iterates.

Design decisions made inside the contract:

- The persisted timeline configuration no longer carries `ticks`; it carries a server-recorded
  `tick_count` once the stream completes. `StoredRun` validation strips `tick_count` before
  re-resolution (identical-bytes replay preserved), allows a zero total only for a queued
  timeline awaiting ticks, and validates succeeded result rows against `tick_count`.
- A non-empty inline `ticks` sequence at admission returns 422 `invalid_configuration`
  (the single-phase path is replaced, not silently kept).
- `POST /ticks` requires an `X-Tick-Count: N` header (N ≥ 1). Responses: 202 + updated job on
  success; 400 `invalid_tick_count` for a missing/invalid header; 404 `job_not_found` for
  unknown or wrong-project jobs; 409 `ticks_refused` for non-timeline jobs or jobs not
  awaiting ticks; 422 `invalid_configuration` for an empty, truncated, malformed or
  inconsistent stream (the partial store is discarded and the job is never enqueued);
  500 `job_storage_error` when the job-owned store cannot be created, written, synchronized
  or published.
- Streams land in a unique `<uuid>.pending` store and are published by atomic rename under
  the job lock together with the `tick_count` record update, so cancellation and concurrent
  streams are serialized at completion.
- `Jobs::all` recognizes `.ticks` and `.pending` as known job-store artifacts (UUID stem
  parsed; other unknown files still fail the listing like before).

## Files changed

Production:

- `crates/sls-server/src/tick_store.rs` (new) + `tick_store/tests.rs`: append-only JSON Lines
  tick store with a buffered `TickAppender` append session (`append`, `sync`; handle closed on
  drop), `discard`, and a streaming one-line-at-a-time `reader`. The appender buffers each
  serialized frame instead of issuing per-token writes to the file.
- `crates/sls-server/src/workload/timeline.rs`: static-only admission (`ticks` rejected when
  non-empty, `tick_count` rejected from clients), `FrameContract` for per-frame streamed
  validation, execution reads ticks one at a time from the store.
- `crates/sls-server/src/workload.rs`, `workload/array/sweep.rs`,
  `workload/array/budget/distance.rs`: `CooperativeEvaluation::controlled` gains the job-owned
  ticks-store path (ignored by non-timeline workloads).
- `crates/sls-server/src/evaluation.rs`: `JobEvaluation::evaluate(job, directory, progress)`;
  `NumericalEvaluation` opens `<directory>/<job_id>.ticks` for timelines.
- `crates/sls-server/src/executor.rs`: passes the job directory through.
- `crates/sls-server/src/jobs.rs`: admission records timeline total 0 without enqueue decision
  (service splits enqueue), `.ticks` recognized in listings, new narrow `TickAdmission`
  trait (`complete_ticks`) on `JobState`.
- `crates/sls-server/src/service.rs`: `/ticks` route with streaming body, submit no longer
  enqueues timelines, `JsonBody` skipped only for the ticks route.
- `crates/sls-server/src/run_record.rs`: `tick_count`-aware validation for timeline records.
- `crates/sls-server/src/lib.rs`: `Streaming` client trait (incremental line body sender);
  `StreamedLines` reader adapter.
- `crates/sls-cli/src/submission.rs`: timeline kind submits the static config, then streams
  the parsed `[[ticks]]` entries line-by-line, then waits as usual.
- `crates/sls-cli/src/timeline.rs`: monitor table validates row count against `tick_count`.

Tests and fixtures:

- `crates/sls-server/src/tick_store/tests.rs` (new unit tests, all three contract names).
- `crates/sls-server/src/workload/timeline_tests.rs`: loop tests now drive execution from a
  store-backed reader; frame-contract tests cover streamed validation.
- `crates/sls-server/tests/http/timeline.rs`: two-phase integration suite.
- `crates/sls-server/tests/support/export.rs`: `streamed_job` export path.
- `crates/sls-server/tests/{support,endpoints,fixtures,e2e}/…`: `JobEvaluation` fakes gain the
  directory parameter.
- `crates/sls-cli/tests/smoke/main.rs` + `tests/support/timeline.rs`: ticket-14 smoke now
  proves the two-phase path (observes one `.ticks` store file in the project job store).
- `crates/sls-cli/tests/timeline_table.rs`: `tick_count` contract.

Docs:

- `docs/api/openapi.yaml` + byte-identical `docs/api/implemented-openapi.json`: `/ticks`
  endpoint, timeline admission/streaming description, `tick_count` in the resolved snapshot,
  progress bounds corrected for unbounded streamed scenarios.
- `docs/api/server-api.md`: two-phase admission section, uncapped ticks path, job-owned store
  persistence note, CLI streaming note.

## Acceptance evidence

- Client streams tick entries over HTTP: `Streaming` trait + CLI `submission.rs`; integration
  `admits_a_scenario_in_two_phases`, `streams_many_ticks_without_a_request_size_cap`
  (67,580-byte streamed body > 65536 cap, 620 ticks stored and counted).
- Server stores ticks with bounded memory: `TickStore` line appends; unit
  `reads_ticks_one_at_a_time_without_holding_the_whole_stream` (a reader observes appends made
  after it opened); service reads the body through `BufReader::lines` with no `JsonBody` cap.
- Worker reads ticks one-by-one: `TimelineWorkload::table` iterates the store reader; unit
  timeline loop tests (incl. per-tick cooperation traces) run from a store fixture.
- Many-tick scenario without the cap: `streams_many_ticks_without_a_request_size_cap`.
- Enqueue only after ticks: `enqueues_only_after_ticks_complete` (notification channel shows
  no evaluation before the stream, evaluation after it).
- Invalid tick without enqueueing: `rejects_an_invalid_tick_during_streaming_without_enqueueing`
  (+ `rejects_an_empty_tick_stream_without_enqueueing`).
- Unknown/wrong-project jobs: `rejects_ticks_for_an_unknown_or_wrong_project_job` (+ 409
  `ticks_refused` coverage for non-timeline/completed jobs).
- Ticket-14 tiny timeline smoke submits through the two-phase path and observes the job-owned
  `.ticks` store.

## Final gate

- `mise run fmt` clean, then the complete plain `mise run ci` after the final edit:
  **18/18 stages PASS** (preflight, fmt:check, check, test:smoke, clippy, docs,
  lint:workflows, lint:shell, lint:spelling, machete, deny, lint:commits, test:unit,
  test:integration, test:e2e, test:doc, coverage, ci:artifacts). Unchanged workers,
  deadlines and thresholds; no overlapping collectors; no retries to green.
- Instrumented full run: **1055 tests, 1055 passed, 0 skipped**
  (target/nextest/ci/junit.xml).
- Coverage totals: lines **96.28%** (gate ≥95), functions **95.70%** (gate ≥95), regions
  **93.07%** (gate ≥90); every measured file ≥90% lines. Lowest per-file lines:
  `sls-server/src/service.rs` 90.53% (`sls-cli/src/main.rs` is 90.32% in regions; 100%
  lines).
- New/changed hot spots: `tick_store.rs` 96.52% lines, `workload/timeline.rs` 94.21%,
  `jobs.rs` 95.45%, `run_record.rs` 98.79%, `evaluation.rs` 96.43%,
  `sls-cli/src/submission.rs` 95.56%.
- Stage measurements: `target/ci/stages.tsv` (coverage 25 s; all others ≤6 s).
- Artifacts: JUnit, HTML/LCOV/Cobertura/JSON coverage, and stages TSV all present and
  nonempty. EO/Angry Tests review is documented in the remediation rounds above and
  remains a human gate.

## Manual EO / Angry Tests audit

- EO: new objects are immutable with bind-only constructors (`TickStore`, `FrameContract`,
  `StreamedLines`, fixture objects); `JobLifecycle` stays at four methods — tick completion is
  a separate narrow `TickAdmission` contract; errors preserve causes (`?` propagation into
  `Failure`, structured problem causes); no getters/statics/downcasting/interior mutability
  added; the worker/evaluator boundary gained a `directory` collaborator instead of globals.
  The earlier `ticks: &Path` parameter on `CooperativeEvaluation::controlled` was removed in
  round 2; the timeline now receives the `TickStore` collaborator through the narrow
  `TimelineEvaluation` contract.
- Angry: every new ticket-15 test is verb-led, single-assertion, and at or below eleven
  nonblank body lines after rustfmt (string-aware workspace audit; the only two bodies
  above eleven are the pre-existing ticket-13 node tests at 12, accepted by the
  ticket-13/14 reviews), with explicit expected-vs-observed diagnostics; fixtures own
  runtime/project/temp storage acquisition; the 620-tick stream is generated by a
  fixture; readiness/terminal waits are bounded; tests use ephemeral ports via owned
  loopback servers.
- Deliberate limit: `streams_many_ticks_without_a_request_size_cap` asserts admission and
  whole-store retention, not full execution of 620 ticks, because per-tick progress
  publication (fsync+rename sidecar, accepted ticket-10 contract) makes large-scenario execution
  exceed the 100 ms integration gate; execution speed at large tick counts is not a
  ticket-15 acceptance criterion (no tick-count limit concerns admission, not throughput).

## Failure history

1. First `mise run ci` failed at stage 4 (`clippy`): `redundant_closure`
   (`evaluation_tests.rs`) and `useless_conversion` (`timeline.rs`). Fixed; both lints clean.
2. Second `mise run ci` failed at stage 8 (`test:integration`):
   `streams_many_ticks_without_a_request_size_cap` exceeded the 100 ms gate. Root cause:
   `TickStore::append` serialized each frame directly to an unbuffered `File`
   (serde_json issues per-token write syscalls; ~80 µs per tick frame). Fixed by introducing
   the buffered `TickAppender` session opened once per stream (and once per fixture write).
3. Third `mise run ci` failed at stage 14 (`coverage`): all 1038 instrumented tests passed,
   but `service.rs` line coverage was 88.75% (<90%). The stream handler's honest error arms
   (store discard/open/sync failures, tick read/append failures, completion/enqueue races)
   were untested. Fixed with raw-socket HTTP tests covering each reachable arm
   (`rejects_a_ticks_stream_when_the_store_cannot_be_discarded` — a `.ticks` directory;
   `rejects_a_ticks_stream_when_the_store_cannot_be_created` — a read-only job store after
   the lock file exists; `discards_the_partial_store_when_the_client_aborts_the_stream` — a
   chunked body with an invalid chunk header proves the 422, the discarded partial store and
   the still-queued job; `rejects_a_malformed_tick_line_without_enqueueing` — an empty line
   plus a malformed JSON line) and by making `FrameContract::new` infallible (a non-object
   nodes section can only come from a validated record, so the contract now binds an empty
   dynamic set and rejects every frame at the contracted `frame()` operation with 422
   instead of an unreachable 500 arm). `service.rs` then measured 90.40% lines.
   Still-uncovered arms are the unreachable-by-contract ones: appender write/sync device
   errors and the complete/enqueue race arms, consistent with the existing codebase's
   treatment of equivalent storage/worker failure arms.
4. Instrumented/manual nextest runs on a contended host showed unrelated near-boundary tests
   (including pre-existing sls-core distance tests) exceeding the 100 ms gate; these are
   environmental. The authoritative gate is the complete undisturbed `mise run ci` run.
5. Earlier iterations: `complete_ticks` moved out of `JobLifecycle` into the separate narrow
   `TickAdmission` trait (<5-methods rule); test bodies over the 12-line limit refactored
   into fixture behaviors; the large-stream admission test asserts admission/storage, not full
   execution (per-tick checkpoint publication makes large-scenario execution slow; that is
   not a ticket-15 acceptance criterion).
