# 15: Stream large scenarios into job storage

**Blocked by:** [14: Run the per-tick simulation loop](14-run-per-tick-simulation-loop.md).

**Status:** ready-for-agent

> Read first: the ticket 13/14 briefs, `crates/sls-server/src/service.rs` (admission, `JsonBody`,
> the 65536-byte cap), `jobs.rs` (submit/`JobLifecycle`), `record.rs` (`LocalRecord`/`Publish`),
> `executor.rs`/`evaluation.rs`, and `crates/sls-cli/src/submission.rs`.

## Goal & non-goals

**Goal.** Remove the scenario-size ceiling: the client streams tick entries to the server over HTTP,
the server stores them in job-owned storage with bounded memory, and the worker reads ticks one-by-one
during execution. The ordinary request-size cap no longer applies to the scenario path and there is no
tick-count limit.

**Non-goals.** No incremental _result_ streaming (16). No changes to the seven existing workloads'
admission (they keep the capped JSON body). No multi-node.

## Architecture

- **Tick store** — a job-owned companion file `.sls/jobs/<job_id>.ticks` (JSON Lines: one tick frame
  per line), written incrementally at admission and read incrementally at execution. It is job-owned
  data and must survive restart exactly like the job record; the boot reclaim must only handle
  recognized `.ticks` files and never delete unknown files.
- **Two-phase admission**:
  1. `POST /v1/projects/{id}/jobs` with the _static_ configuration (no `ticks` field, or empty) →
     202 + job id; the job is recorded as `queued` but **not yet enqueued**.
  2. `POST /v1/projects/{id}/jobs/{job}/ticks` with a streamed body (one tick JSON object per line) →
     the server reads the body **incrementally** (no 65536-byte cap), validates and appends each tick
     to the store, then **enqueues the job** when the stream completes.
- **Worker reads ticks** — `TimelineWorkload::controlled()` reads ticks one at a time from the store
  instead of from the JSON `configuration`. Give the evaluator access to the job directory: extend
  `JobEvaluation::evaluate` to also receive the job directory (or a narrow `TickSource` collaborator,
  per EO) so the timeline can open `<directory>/<job_id>.ticks`.

## Files

- `crates/sls-server/src/service.rs` — add the `/ticks` route; the route body is read as a stream
  (line-buffered, no `Content-Length` cap) rather than through `JsonBody`.
- `crates/sls-server/src/jobs.rs` — split admission so the static config is recorded first (queued,
  not enqueued) and a new `JobLifecycle`-adjacent operation appends ticks and flips the job to
  enqueue-ready; the submit path no longer enqueues the timeline immediately.
- `crates/sls-server/src/record.rs` (or a new `tick_store.rs`) — a small append-only, line-delimited
  tick store (`append(tick)` / `reader()`) over `.sls/jobs/<id>.ticks`, reusing `LocalRecord`'s
  fsync/rename ownership where it applies.
- `crates/sls-server/src/evaluation.rs` — extend `JobEvaluation::evaluate` with the directory/tick
  source; update `NumericalEvaluation` and `evaluation_tests.rs`.
- `crates/sls-server/src/executor.rs` — pass the directory through `evaluate`.
- `crates/sls-server/src/workload/timeline.rs` — read ticks from the store lazily instead of
  `TimelineInput.ticks`.
- `crates/sls-cli/src/submission.rs` — for the timeline kind: submit the static config, then stream
  the parsed ticks line-by-line over HTTP, then wait as usual.
- `crates/sls-server/src/lib.rs` — the HTTP client gains a streaming body sender.
- `docs/api/openapi.yaml` + `implemented-openapi.json` + `server-api.md` — document the `/ticks`
  endpoint and that the timeline path is uncapped.
- Tests: `crates/sls-server/tests/http/timeline.rs` (streaming admission), `tests/support/*`.

## Implementation order

1. Add the tick store (append/reader) + the `JobEvaluation` directory parameter (mechanical; keep all
   seven workloads compiling unchanged).
2. Two-phase admission: static submit (no enqueue) → `/ticks` streams into the store → enqueue.
3. Rewire `TimelineWorkload::controlled()` to read ticks from the store.
4. CLI: stream ticks for the timeline kind.
5. HTTP integration tests (large streamed scenario; bounded-memory path).
6. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Code & config

`/ticks` body is JSON Lines; each line is one tick frame (the `BTreeMap<String, TickState>` from
ticket 13):

```text
{"ue":{"position_m":[100,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}
{"ue":{"position_m":[100.005,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}
```

The admission split (in `service.rs`, replacing the current submit-then-enqueue for the timeline):

```text
POST /jobs            -> record static config (queued, ticks_pending), return 202 + id
POST /jobs/{id}/ticks -> stream body line-by-line: validate each tick, append to .ticks store;
                         on stream end, mark ticks_complete and enqueue the job to the worker
```

The tick store is append-only and job-owned:

```rust
// crates/sls-server/src/tick_store.rs (new)
pub(crate) struct TickStore<'a> { path: &'a std::path::Path }
impl<'a> TickStore<'a> {
    pub(crate) fn new(path: &'a std::path::Path) -> Self { Self { path } }
    pub(crate) fn append(&self, tick: &Value) -> Result<(), Failure> { /* append one line + newline */ }
    pub(crate) fn reader(&self) -> Result<impl Iterator<Item = Result<Value, Failure>>, Failure> { /* line reader */ }
}
```

`JobEvaluation::evaluate` becomes (update `NumericalEvaluation` + `evaluation_tests.rs`):

```rust
fn evaluate(&self, job: &Value, directory: &Path, progress: &dyn EvaluationProgress)
    -> Result<EvaluationOutcome, EvaluationFailure>;
```

`TimelineWorkload::controlled()` then opens `directory.join(format!("{}.ticks", job_id))` and iterates
its reader; each tick is the frame that ticket 14 already turns into a link-budget row. Memory stays
bounded to one tick at a time.

## Test suite

**Unit**: `appends_and_reads_ticks_in_order` (store round-trip), `rejects_a_malformed_tick_line`,
`reads_ticks_one_at_a_time_without_holding_the_whole_stream`, plus the existing timeline loop tests
now driven from a store-backed reader.

**Integration** (`tests/http/timeline.rs`): `admits_a_scenario_in_two_phases`,
`streams_many_ticks_without_a_request_size_cap`, `enqueues_only_after_ticks_complete`,
`rejects_an_invalid_tick_during_streaming_without_enqueueing`,
`rejects_ticks_for_an_unknown_or_wrong_project_job`.

**Smoke/E2E**: extend the ticket-14 tiny timeline smoke to submit through the two-phase path.

## Acceptance criteria & definition of done

- [ ] The client streams tick entries to the server over HTTP rather than one in-memory body.
- [ ] The server writes ticks to job-owned storage with bounded memory.
- [ ] The worker reads ticks one-by-one during execution.
- [ ] A many-tick scenario submits without hitting the request-size cap.
- [ ] `mise run fmt` + full `mise run ci` green; explicit EO/Angry audit documented.
