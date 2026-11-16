# 16: Stream results out incrementally

**Blocked by:** [14: Run the per-tick simulation loop](14-run-per-tick-simulation-loop.md).

**Status:** ready-for-agent

> Read first: the ticket 13/14/15 briefs, `service.rs` (`/result`, `Reply`), `export.rs`
> (flatten/CSV), `run_record.rs` (`StoredResult::validate`), `jobs.rs` (`finish`), and
> `executor.rs`.

## Goal & non-goals

**Goal.** Stop holding a giant time-series result in memory: the timeline result is written
incrementally per tick and read back incrementally on `/result` and JSON/CSV export, so arbitrarily
large outputs stay memory-bounded.

**Non-goals.** No changes to the seven existing workloads' result path (they keep the buffered
in-record result). No streaming _in_ (15). No new result semantics.

## Architecture

- **Result store** — a job-owned file `.sls/jobs/<job_id>.result` (JSON Lines, one row per line),
  the output mirror of the ticket-15 tick store. Written incrementally during execution.
- **Incremental write** — the timeline's `controlled()` loop appends each row to the result store
  (via the same directory/collaborator mechanism as ticket 15) instead of accumulating a `Vec`; on
  success it returns a **summary** `{"rows": <count>}` that `finish` stores in the job record. The
  full table lives only in the store.
- **Incremental read** — `/result` and JSON/CSV export for the timeline stream rows from the result
  store (a streaming response path added to `Reply`/`SendReply`), rather than buffering the whole
  table.
- **Consistency** — a `succeeded` timeline record whose result store is missing/corrupt is an error
  (mirror the existing "succeeded record missing its result" rule), so a terminal record can never
  silently point at an absent table.

## Files

- `crates/sls-server/src/result_store.rs` — **new**: an append/read `ResultStore` over
  `.sls/jobs/<id>.result` (JSONL), mirroring the ticket-15 `TickStore`.
- `crates/sls-server/src/workload/timeline.rs` — append each row to the store during the loop;
  `controlled()` returns the `{"rows": N}` summary.
- `crates/sls-server/src/evaluation.rs` / `executor.rs` — pass the result-store collaborator (reuse
  the ticket-15 directory parameter).
- `crates/sls-server/src/jobs.rs` — `finish` stores the summary for the timeline; the full result is
  not embedded in the record.
- `crates/sls-server/src/service.rs` — `/result` and the export route stream timeline rows from the
  store (add a streaming `Reply` variant).
- `crates/sls-server/src/export.rs` — the timeline `Flatten`/CSV path reads rows from the store
  incrementally instead of an in-memory `rows` array.
- `crates/sls-server/src/run_record.rs` — validate the timeline result by summary + store
  consistency (row count matches; store readable), rather than an embedded `rows` array.
- `crates/sls-cli/src/...` — the wait/export paths consume the streamed result.
- `docs/api/*` + `server-api.md` — document the streamed timeline result.
- Tests: `crates/sls-server/tests/http/timeline.rs`, `crates/sls-server/src/result_store.rs`.

## Implementation order

1. Add `ResultStore` (append/read) + its unit tests.
2. Rewrite the timeline loop to append rows to the store and return the `{"rows": N}` summary;
   update `run_record` validation to the summary + store-consistency rule.
3. Add the streaming `Reply` path; make `/result` and export read the timeline result incrementally.
4. Update the CLI wait/export to consume the streamed result.
5. HTTP integration tests (large result; bounded memory; export agreement).
6. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Code & config

Result store = JSONL, one row per line (the ticket-14 row shape). `controlled()` becomes:

```text
for each tick:
    checkpoint(tick)
    row = budget(tick)
    result_store.append(row)          // not rows.push(row)
checkpoint(count)
Ok(Complete(json!({"rows": count}))) // summary only
```

`finish` then publishes the job record with `result: {"rows": N}`; the store holds the actual table.
`/result` returns the envelope (job_id/configuration/provenance) plus a **streamed** `observation`
whose rows are emitted from the store line-by-line. Export reuses the ticket-14 column table but
feeds the CSV writer from the store reader (bounded memory).

## Test suite

**Unit** (`result_store.rs`): `appends_and_reads_rows_in_order`, `rejects_a_malformed_row_line`,
`reads_rows_one_at_a_time_without_buffering`.

**Integration** (`tests/http/timeline.rs`): `returns_the_streamed_time_series_from_result`,
`exports_a_large_timeline_with_bounded_memory`, `fails_a_succeeded_record_with_a_missing_result_store`,
`keeps_json_and_csv_export_row_for_row_equal`.

**E2E**: the ticket-17 evaluation scenario (20 000 ticks) is the ultimate streaming-out proof.

## Acceptance criteria & definition of done

- [ ] Result rows are appended incrementally per tick, not held as one in-memory table.
- [ ] `/result` and JSON/CSV export read the result incrementally.
- [ ] A large result exports with bounded memory.
- [ ] `mise run fmt` + full `mise run ci` green; explicit EO/Angry audit documented.
