# 05: Server-side CSV result replaces the HTTP result endpoints

**Blocked by:** 04: Polymorphic result writer (CSV).

**Status:** ready-for-agent

> **Read first (your source of truth):**
>
> - `crates/sls-server/src/evaluation.rs` — `NumericalEvaluation::evaluate` (the timeline branch you
>   rewrite) and `with_scenarios`/`bundled` (the writer is threaded through here).
> - `crates/sls-server/src/workload/timeline.rs` — `TimelineWorkload::table` / `controlled`
>   (`TimelineEvaluation`), the per-tick `LinkBudget::budget(..)` body you keep, `TickFrames`.
> - `crates/sls-server/src/export.rs` — the whole file; you carve it up this ticket.
> - `crates/sls-server/src/result_store.rs` — the artifact being superseded (deleted).
> - `crates/sls-server/src/jobs.rs` — `JobRecords::complete`'s non-success `.result` cleanup.
> - `crates/sls-server/src/service.rs` — the `canonical_jobs` gate (≈line 788), the `/result` block
>   (≈1049) and `/manifest`+`/export` block (≈949), the serving types (≈494–658), the `/v1/server`
>   capability reply (≈703), and the `with_scenarios` construction (≈136).
> - `crates/sls-server/tests/http/presets.rs` + `docs/science/reference/scenario/independent.json` —
>   the committed numeric reference (`1e-8` dB tolerance).

## Goal & non-goals

**Goal.** A successful timeline job writes exactly one job-owned CSV result file through the
ticket-04 seam — provenance + resolved configuration as a metadata section, a unit-bearing header,
and one row per tick — and results stop being reachable over HTTP. The JSON-Lines result store is
removed. Job list, detail, and cancel keep working unchanged.

**Non-goals.** No change to the seven non-timeline admission kinds (spec-03 keeps them; only their
`/export` serving surface is removed here). Job list/detail/cancel behavior, the `job["result"]`
row-count summary, and the `/ticks` route are unchanged.

## Why this is one ticket (do not split)

Three things force a single atomic change, not a sequence of separately-green tickets:

1. **Runtime coupling.** `/result`, `/export`, `/manifest` are the only readers of the JSON-Lines
   `.result` store. The evaluation cannot stop writing that store (and start writing CSV) while the
   endpoints still read it — and the endpoints cannot be removed first while the store is still the
   only result artifact.
2. **Dead-code lint.** The timeline flattening (`StoredRow`, `TimelineTable::columns`) is consumed
   either by the serving surface (removed here) or by the evaluation (switched here). The
   `clippy -D warnings` stage fails if it is left momentarily unconsumed between two tickets.
3. **Flattening dependency graph.** The timeline row flattening depends on the shared
   `Budget*`/`Propagation*` column/observation helpers, which the non-timeline kinds also use. They
   must be kept and relocated together, not deleted wholesale.

This is the _contract_ step of an expand–contract pair: ticket 04 added the writer beside the old
path; this ticket deletes the old path and wires the new one.

## Architecture

**Result path (a decision this ticket pins):** the CSV lives at `<job_id>.csv` in the job's own
directory (sibling to the job record), replacing `<job_id>.result`. The milestone E2E and docs
(spec-06) read this path.

### 1. Evaluation writes CSV through the seam

`NumericalEvaluation` gains `writer: Arc<dyn ResultWriter>` (add `Send + Sync` supertraits to
`ResultWriter` so it fits the `Send + Sync` `JobEvaluation`). `bundled` constructs
`Arc::new(CsvResultWriter)`; `with_scenarios` takes the writer so `service.rs` shares it. The
timeline branch opens the writer at `<id>.csv` with the job's provenance and configuration.

`TimelineWorkload::table` / `controlled` replace their `&ResultStore` parameter with the writer +
destination path + provenance + configuration. Each computed row is flattened (`TimelineRow`) and
handed to the session one row at a time. Cancellation keeps the existing
`progress.checkpoint(..) == false` early return: the session drops without `finish`, leaving a
partial that the terminal cleanup discards. `jobs.rs`'s non-success cleanup calls
`result_writer::discard(&<id>.csv)`.

### 2. Retire the HTTP result endpoints

- Remove the `/result`, `/export`, `/manifest` route blocks and the serving types
  (`StreamedTimelineResult`, `ObservationEnvelope`, `StreamedTimelineExport`, `ExportQuery`,
  `ExportFormat`). Tighten the `canonical_jobs` gate so a retired endpoint falls through to
  `404 route_not_found`. Drop the `"exports":true` feature from `/v1/server`.
- Job list, detail (`GET .../jobs/{id}`), and cancel stay exactly as they are.

### 3. Carve up `export.rs` (no dead code, no duplicates)

| What                                                                                                                                                                                                                                                                                                                                                                                                                            | Where it goes                                                    |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| `Column`, `ColumnKind`, `Csv` (drop `encode`), `CsvEncoding` (drop `encode`), `Reading`                                                                                                                                                                                                                                                                                                                                         | `result_writer.rs` (make `Reading` and its methods `pub(crate)`) |
| `StoredRow` → `TimelineRow`, `TimelineTable::columns` → free `timeline_columns()`                                                                                                                                                                                                                                                                                                                                               | `workload/timeline.rs`                                           |
| `BudgetColumns`, `BudgetEndpointColumns`, `BudgetEndpoint`, `BudgetObservation`, `PropagationColumns`, `PropagationObservation`                                                                                                                                                                                                                                                                                                 | `workload/timeline.rs`                                           |
| `TimelineTable` (struct + `new` + `StreamingRows`), `StreamedRowBytes`, `StreamingRows`, `Rows`, `Record`, `Recording`, `Rendering`, `Manifest`, `ConfigurationHash`, `Fingerprinting`, `Flatten`, `Flattened`, `Selecting`, `Export`, `Exporting`, `ArrayEndpoint`, `Coefficient`, `PhaseMatrix`, `ElementFlatten`, `EndpointFlatten`, `ArrayFlatten`, `AngularSweepFlatten`, `LosFlatten`, `BudgetFlatten`, `DistanceFlatten` | **delete**                                                       |

Then delete `src/export.rs`, `src/export/`, and `mod export;` in `lib.rs`.

## Files to change

- `crates/sls-server/src/result_writer.rs` — add `Send + Sync` supertraits; add `discard` and a
  `read` helper; remove the `#[allow(dead_code)]` markers (the writer now has production callers);
  absorb `Column`, `ColumnKind`, `Csv`, `CsvEncoding`, `Reading`.
- `crates/sls-server/src/workload/timeline.rs` — `table`/`controlled` take the writer; absorb the
  timeline CSV shape (`TimelineRow`, `timeline_columns`, `Budget*`, `Propagation*`).
- `crates/sls-server/src/evaluation.rs` — hold the writer; open the CSV in the timeline branch.
- `crates/sls-server/src/run_record.rs` — `StoredResult::validate` thorough timeline branch reads the
  CSV (not the `.result` store); `use crate::export::StoredRow` → the relocated `TimelineRow`;
  `use crate::result_store::ResultStore` → removed.
- `crates/sls-server/src/jobs.rs` — **two** non-success cleanup sites (≈line 472 in `complete` and
  ≈line 615 in `recover`) discard `.csv` instead of `.result`.
- `crates/sls-server/src/result_store.rs` — **delete**.
- `crates/sls-server/src/export.rs` + `src/export/` — **delete** (after relocating survivors).
- `crates/sls-server/src/lib.rs` — drop `mod export;` and `mod result_store;`.
- `crates/sls-server/src/service.rs` — remove endpoints + serving types; tighten the gate; drop
  `exports`; pass `Arc::new(CsvResultWriter)` to `with_scenarios`.
- Tests: `src/workload/timeline_tests.rs`, `src/evaluation_tests.rs`, `src/jobs/tests.rs`,
  `tests/http.rs` (drop `mod export;` + `mod export_support;`), `tests/http/{scenarios,presets,timeline}.rs`,
  `tests/http/support/export.rs`, `tests/{records,run_records}.rs`, `tests/e2e/persistence.rs`.

## Code to write

### A. `result_writer.rs` — supertraits + `discard` + absorbed encoding

1. Change the trait bounds and add `discard`:

```rust
pub(crate) trait ResultWriter: Send + Sync {
    fn open(&self, path: &Path, provenance: &Value, configuration: &Value,
            columns: &[Column]) -> Result<Box<dyn ResultSession>, Failure>;
}

/// Remove a partial or superseded result, tolerating absence, syncing the parent directory.
pub(crate) fn discard(path: &Path) -> Result<(), Failure> {
    match std::fs::remove_file(path) {
        Ok(()) => sync_parent(path),
        Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(cause.into()),
    }
}
```

2. Delete every `#[allow(dead_code)]` added in ticket 04 (the writer is now used by `evaluation.rs`).

3. Move `Column`, `ColumnKind`, `Csv`, `CsvEncoding`, `Reading` from `export.rs` into this file,
   verbatim, with three edits:
   - Delete the `CsvEncoding::encode` method and its `Rows` parameter (both die with `Export`).
   - Make `Reading` and its methods `pub(crate)` (it is now consumed from `workload/timeline.rs`).
   - Update `Csv::new`/`CsvEncoding`/`Reading` to drop any reference to the now-deleted `Rows` type.

### B. `workload/timeline.rs` — writer seam + relocated flattening

Replace the imports: drop `use crate::result_store::ResultStore;`, add
`use crate::result_writer::{Column, Reading, ResultWriter};` and `use std::path::Path;`.

Change the two signatures:

```rust
fn table(
    &self,
    ticks: &dyn TickFrames,
    writer: &dyn ResultWriter,
    path: &Path,
    provenance: &Value,
    configuration: &Value,
    progress: &dyn crate::EvaluationProgress,
) -> Result<Option<Value>, EvaluationFailure>;
```

and `TimelineEvaluation::controlled` likewise (drop `&ResultStore`).

Rewrite the `table` body — keep the per-tick computation, change only the sink:

```rust
fn table(&self, ticks, writer, path, provenance, configuration, progress)
    -> Result<Option<Value>, EvaluationFailure>
{
    let radio = Radio::new(self.input.radio.as_ref()).resolved();
    let slot_s = 15.0 / radio.subcarrier_spacing_hz;
    let columns = timeline_columns();
    let mut session = writer
        .open(path, provenance, configuration, &columns)
        .map_err(EvaluationFailure::ResultStore)?;
    let mut count: u64 = 0;
    for line in ticks.frames().map_err(|cause| ticks.frame_failure(cause))? {
        let frame: BTreeMap<String, TickState> =
            serde_json::from_value(line.map_err(|cause| ticks.frame_failure(cause))?)
                .map_err(|cause| ticks.frame_failure(cause.into()))?;
        let index = count;
        count += 1;
        let order =
            u32::try_from(index).map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        if !progress.checkpoint(index).map_err(EvaluationFailure::Runtime)? {
            return Ok(None); // cancelled: session drops without finish → partial, discarded later
        }
        // ... UNCHANGED: gnb = self.state("gnb", &frame)?, ue = self.state("ue", &frame)?,
        //     link = ArrayLink::new(..), row = LinkBudget::new(..).budget(&TimelineReport::new(..))
        //     .map_err(EvaluationFailure::Budget)?;
        let values = TimelineRow::new(&row).values().map_err(EvaluationFailure::ResultStore)?;
        session.row(&values).map_err(EvaluationFailure::ResultStore)?;
    }
    if !progress.checkpoint(count).map_err(EvaluationFailure::Runtime)? {
        return Ok(None);
    }
    session.finish().map_err(EvaluationFailure::ResultStore)?;
    Ok(Some(json!({"rows": count})))
}
```

Append the relocated timeline CSV shape to `timeline.rs` (move from `export.rs`, verbatim):

- `TimelineRow` (rename of `StoredRow`) — `new(row: &Value)` + `values() -> Result<Vec<Value>, Failure>`.
- `fn timeline_columns() -> Vec<Column>` (rename of `TimelineTable::columns`).
- `BudgetColumns`, `BudgetEndpointColumns`, `BudgetEndpoint`, `BudgetObservation`,
  `PropagationColumns`, `PropagationObservation` — unchanged bodies, `use crate::result_writer::{Column, Reading};`.

### C. `evaluation.rs` — hold the writer, open the CSV

```rust
use crate::result_writer::{CsvResultWriter, ResultWriter};
use std::sync::Arc;

pub struct NumericalEvaluation<'a> {
    version: &'a str,
    scenarios: Arc<ParsedScenarios>,
    writer: Arc<dyn ResultWriter>,
}

pub fn bundled(version: &'a str) -> Result<Self, Failure> {
    Ok(Self::with_scenarios(
        version,
        ScenarioCatalog::bundled().parse()?,
        Arc::new(CsvResultWriter),
    ))
}

pub(crate) fn with_scenarios(
    version: &'a str,
    scenarios: Arc<ParsedScenarios>,
    writer: Arc<dyn ResultWriter>,
) -> Self {
    Self { version, scenarios, writer }
}
```

In `evaluate`, replace the timeline branch:

```rust
if let Configuration::Timeline(input) = &configuration {
    let csv_path = directory.join(format!("{id}.csv"));
    let writer: &dyn ResultWriter = self.writer.as_ref();
    if let Some(scenario_id) = job["scenario_id"].as_str() {
        let scenario = self.scenarios.definition(scenario_id).ok_or_else(|| {
            crate::EvaluationFailure::Runtime("unknown scenario id in job record".into())
        })?;
        return TimelineWorkload::new(input).controlled(
            scenario, writer, &csv_path, &job["provenance"], &job["configuration"], progress);
    }
    let store_path = directory.join(format!("{id}.ticks"));
    let store = TickStore::new(&store_path);
    return TimelineWorkload::new(input).controlled(
        &store, writer, &csv_path, &job["provenance"], &job["configuration"], progress);
}
```

Drop `use crate::result_store::ResultStore;`. The non-timeline branch
(`Workload::new(configuration).controlled(progress)`) is unchanged.

### D. `jobs.rs` — discard the CSV at both cleanup sites

Replace the non-success cleanup in `complete` (≈line 469–478):

```rust
if job["configuration"]["kind"] == "link.uma-los.timeline" && job["state"] != "succeeded" {
    // The terminal record is committed first; cleaning up the partial CSV is
    // best-effort so a removal fault cannot strand the job as running.
    let _ = crate::result_writer::discard(
        &self.directory.join(format!("{}.csv", Uuid::parse_str(id)?)),
    );
}
```

And the interrupted-run cleanup in `recover` (≈line 612–619), identically:

```rust
if interrupted["configuration"]["kind"] == "link.uma-los.timeline" {
    // An interrupted run may have appended partial rows; the record is terminal
    // without a result, so the partial CSV is best-effort cleanup.
    let _ = crate::result_writer::discard(
        &self.directory.join(format!("{id}.csv")),
    );
}
```

### D2. `result_writer.rs` — a `read` helper, and `run_record.rs` validation

Both the thorough job-detail validation and the tests need to read the CSV back. Add a small reader
next to the writer (same file):

```rust
/// The parsed shape of one CSV result, for validation and out-of-band consumers.
pub(crate) struct CsvResult {
    pub(crate) provenance: Value,
    pub(crate) configuration: Value,
    /// The unit-bearing column names, in order (RFC 4180 unquoted).
    pub(crate) header: Vec<String>,
    /// One row per tick, each cell an unquoted string.
    pub(crate) rows: Vec<Vec<String>>,
}

/// Read one CSV result back: metadata section, header, then one row per tick.
pub(crate) fn read(path: &Path) -> Result<CsvResult, Failure>;
```

`read` must mirror the writer exactly: leading `# key: <json>` lines become the two metadata values
(parse each `key`'s value with `serde_json::from_str`), the first non-`#` line is the header
(comma-split with the same RFC 4180 quoting rules the writer used), and every remaining non-empty
line is one row. Return `CsvResult`. This is the single read path reused by `run_record` (below),
the ticket's tests, and the spec-06 milestone E2E.

In `run_record.rs`, `StoredResult::validate` (timeline branch, ≈335–372) now validates the CSV
instead of streaming the store:

```rust
if kind == "link.uma-los.timeline" {
    let summary = self.result["rows"].as_u64().ok_or("persisted timeline result has no row count")?;
    let ticks = self.configuration["tick_count"].as_u64().ok_or("persisted timeline has no tick_count")?;
    if summary != ticks {
        return Err("persisted result row count differs from snapshot".into());
    }
    if let Some(directory) = self.directory {
        let path = directory.join(format!("{}.csv", self.id));
        if !thorough && !path.is_file() {
            return Err("stored timeline result CSV is missing".into());
        }
        if thorough {
            let csv = crate::result_writer::read(&path)?;
            if csv.rows.len() as u64 != summary {
                return Err("stored result row count differs from the persisted summary".into());
            }
            // The leading `tick` column must be strictly increasing from 0.
            for (index, row) in csv.rows.iter().enumerate() {
                if row.first().and_then(|cell| cell.parse::<u64>().ok()) != Some(index as u64) {
                    return Err("stored result row tick mismatch".into());
                }
            }
        }
    }
}
```

Drop `use crate::export::StoredRow;` and `use crate::result_store::ResultStore;` from `run_record.rs`.
(The `TimelineRow` schema/flattenability check the store path performed is superseded: the CSV is
already the flattened, schema-conforming output; validation now checks the file's presence, row
count, and tick order.)

### E. `service.rs` — retire the endpoints

1. Delete the `use crate::export::{...}` import (line 4) and the serving types
   `StreamedTimelineResult`, `ObservationEnvelope`, `StreamedTimelineExport`, `ExportQuery`,
   `ExportFormat` (≈494–658).
2. In the `canonical_jobs` gate (≈788), remove the `GET` `["manifest","result","export"]` arm so it
   reads:

```rust
|| (parts.len() == 7
    && Uuid::parse_str(parts[5]).is_ok()
    && method == "POST"
    && ["cancel", "ticks"].contains(&parts[6]))
```

3. Delete the `/manifest`+`/export` block (≈949–1048).
4. Collapse the `/result` block (≈1049–1096) to job detail only:

```rust
if method == "GET" && parts.len() == 6 {
    return match jobs.job(project_id, parts[5]) {
        Ok(job) => Reply::new(200, job, false),
        Err(error) => StoredProblem::new(error).reply(),
    };
}
```

5. In `/v1/server` (≈703), drop `"exports":true` from `features` (keep `job_submission`,
   `cancellation`, `durable_jobs`).
6. At the `with_scenarios` construction (≈136), pass the writer:

```rust
None => Arc::new(crate::NumericalEvaluation::with_scenarios(
    self.version,
    Arc::clone(&scenarios),
    Arc::new(crate::result_writer::CsvResultWriter),
)),
```

### F. `lib.rs` — remove the dead modules

Delete `mod export;` and `mod result_store;` (keep `mod result_writer;` from ticket 04).

## Tests to write

**Unit — `result_writer/tests.rs`.** Add `read_round_trips_a_written_csv` — write a CSV through the
seam, read it back with `read`, and assert the metadata values, header, and rows round-trip exactly.

**Unit — `workload/timeline_tests.rs`.** Replace the store-vs-memory parity test with
`writes_the_csv_through_the_seam`: evaluate a fixture through the writer, read the file back, and
assert the metadata section, unit-bearing header, and one row per tick in order (single
`assert_eq!` over a composed observation, Angry-Tests style). Keep every existing frame/evaluation
test green (they now write CSV instead of appending to a store). Update `evaluation_tests.rs` call
sites for the new `controlled`/`with_scenarios` signatures.

**Integration — primary seam (`tests/http/scenarios.rs`).** Launch a scenario to `succeeded`, then
read `<job_id>.csv` (via `result_writer::read` or the file path) and assert:

- the metadata section round-trips the run's provenance and resolved configuration,
- the header carries each column's unit (`key [unit]`),
- the row count equals the scenario's tick count,
- specific per-tick `snr_db` values match `docs/science/reference/scenario/independent.json` within
  `1e-8` dB (reuse `CommittedCrossing` expectations from `presets.rs`, read from the file),
- no `<job_id>.result` file exists.

**Validation (`tests/run_records.rs` + `tests/records.rs`).** Update the timeline cases so a
succeeded record whose CSV is missing/corrupt (wrong row count or tick order) fails `validated()`,
and a valid CSV passes. Replace the old `.result`-store fixtures with CSV fixtures.

**HTTP reduction (`tests/http/{export,timeline,presets}.rs`; drop `tests/http.rs`'s `mod export`).**
`result_endpoint_returns_404`, `export_endpoint_returns_404`, `manifest_endpoint_returns_404` for a
succeeded job; `job_list_detail_and_cancel_still_work`. Remove (do not skip) the old `/result`/`/export`/`/manifest`
body assertions and the now-unused helpers in `tests/http/support/export.rs`.

**Lifecycle (`jobs/tests.rs` + `tests/http/scenarios.rs`).** `a_cancelled_job_publishes_no_csv`,
`a_failed_job_publishes_no_csv`, `an_unfinished_job_publishes_no_csv` — the `.csv` is absent and any
partial is discarded.

**Retention (`tests/e2e/persistence.rs`).** Assert a completed job's CSV is present and byte-identical
after a server restart (the `finish` fsync is what makes it durable).

## Implementation order (keeps the build compiling between steps)

1. `result_writer.rs`: add supertraits + `discard` + `read`; remove `#[allow(dead_code)]`.
2. Relocate the encoding into `result_writer.rs` and the flattening into `timeline.rs`; delete the
   rest of `export.rs` and `mod export;`. (Compile now; the serving types and `run_record.rs` still
   reference the old `export` paths — fix those imports as part of steps 4–5.)
3. Change `table`/`controlled` + `evaluation.rs` to write CSV; remove `ResultStore` from both.
4. Delete `result_store.rs` + `mod result_store;`; switch `jobs.rs` cleanup (both sites) to `.csv`;
   update `run_record.rs` to read the CSV via `result_writer::read`.
5. Remove the endpoints + serving types in `service.rs`; tighten the gate; drop `exports`; pass the
   writer. (This is where the last `export`/`result_store` references resolve.)
6. Update the unit/integration tests; add lifecycle + retention tests; drop the dead export test
   modules.
7. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Pitfalls for a junior

- `TimelineRow`/`timeline_columns` must reproduce the exact old `/export` shape — **move** the code,
  do not reimplement it. Rename `StoredRow`→`TimelineRow` and `TimelineTable::columns`→
  `timeline_columns()`; keep the byte output identical.
- `Csv::header`/`record` are private to `export.rs`; the writer and tests call them via the
  `CsvEncoding` trait (`CsvEncoding::header(&csv)`, `CsvEncoding::record(&csv, values)`).
- `Reading` travels with `Csv` into `result_writer` (it is used by `Csv::record`); make it
  `pub(crate)` because `TimelineRow` also needs it.
- `result_writer::read` must mirror the writer's exact format (`# ` metadata lines, header, CRLF
  rows) — write it against `result_writer`'s own tests, not against `run_record`'s expectations.
- `run_record.rs` has a second consumer you may miss: `StoredResult::validate` streams the `.result`
  store on **thorough** job-detail reads (`JobSnapshot::observation`). Update it, or `clippy` will
  fail on the dead `ResultStore`/`StoredRow` imports.
- Reuse `EvaluationFailure::ResultStore` for writer/flattening errors (jobs.rs already maps it to
  `worker_evaluation_failed`); a rename to `Result` is optional and not required.

## Acceptance criteria & definition of done

- [ ] A successful timeline job writes exactly one `<job_id>.csv` whose row count equals the tick
      count and whose per-tick values match the committed independent reference.
- [ ] The CSV embeds provenance + resolved configuration (metadata section) and a unit-bearing
      header, written one row at a time with bounded memory.
- [ ] A failed, cancelled, or unfinished job publishes no CSV (partial discarded).
- [ ] The CSV is durable across a server restart.
- [ ] `GET .../result`, `.../export`, and `.../manifest` return `404 route_not_found`; job list,
      detail, and cancel keep working; `/v1/server` no longer advertises `exports`.
- [ ] The JSON-Lines result store is removed (no `ResultStore`, no `.result` artifact, no `export`
      module); job-detail validation reads the CSV (`result_writer::read`).
- [ ] Unit + integration + validation + lifecycle + retention tests cover the above;
      `mise run fmt` + full `mise run ci` green.
