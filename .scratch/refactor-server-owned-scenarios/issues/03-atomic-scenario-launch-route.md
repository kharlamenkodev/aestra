# 03: Atomic scenario launch route

**Blocked by:** 01: Scenario catalog and scenario listing; 02: Timeline evaluation consumes
in-memory tick frames.

**Status:** completed

> **Carry-forward from ticket 02** (review-deferred items you must close here): (N2) add a
> constructor to `MemoryTicks` and re-export it from `workload` so `crate::workload::MemoryTicks::new(..)`
> compiles; (P3) reconcile the in-memory frame failure category (no longer mislabel it as
> "tick store failure"); (N1) consolidate `Scenario::memory_rows()`/`rows()` into one observation
> behavior fed a `&dyn TickFrames`; (P2) prove production-form parity in the launch/HTTP test.

> Read first: `crates/sls-server/src/service.rs` (`Routes::reply` dispatch, the `/v1/projects`
> open route, `stream_ticks`, and the `_` fallback's project/job resolution),
> `crates/sls-server/src/jobs.rs` (`Jobs::submit`, `JobState`, `admit_ticks`),
> `crates/sls-server/src/run_record.rs` (the `Record` struct and `representation()`),
> `crates/sls-server/src/evaluation.rs` (`NumericalEvaluation::evaluate`),
> `docs/api/persisted-observations-v1.json` (the record schema), and
> `crates/sls-server/tests/http/presets.rs` (the launch-and-poll-and-read-result harness).

## Goal & non-goals

**Goal.** A client launches a scenario by id within a project. The server admits it atomically —
resolves the configuration from the parsed scenario, records the scenario id and label, sets the
known tick count, and enqueues immediately — then evaluates from the in-memory frames (ticket 02) to
a succeeded timeline result. An unknown scenario id or unknown/unopened project returns a clear 404.

**Non-goals.** No removal of the legacy config-admission + `/ticks` path (item 3 of the plan). No
result-path change (item 2). No UI/CLI change (later items). The legacy path keeps working unchanged
alongside the new route.

## Architecture

The scenario route is a new path through the existing request lifecycle, reusing the pieces built in
tickets 01 and 02:

- **Route** `POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs` (7 segments): resolve the
  project (404 if unknown), look up the scenario in the catalog (404 if unknown), admit atomically,
  enqueue, return 202.
- **Admission** — a new `Jobs::submit_scenario` that mirrors `submit` but takes an already-resolved
  configuration + provenance + tick count, stamps the `scenario_id`/`scenario_label`, sets
  `total_points` to the tick count, and does **not** create an "awaiting ticks" state.
- **Job record** — two new optional top-level fields `scenario_id` and `scenario_label` (in the
  `Record` struct, its `representation()`, and the persisted schema). `tick_count` stays inside
  `configuration`, exactly as the legacy `admit_ticks` writes it.
- **Evaluation** — `NumericalEvaluation` now holds the catalog; for a timeline job carrying a
  `scenario_id` it feeds `MemoryTicks` from the catalog instead of reading a `.ticks` store. No
  per-job `.ticks` file is written for scenario-launched jobs.

The result still lands in the job-owned `.result` store and is served by the existing `/result`
path (item 2 of the plan replaces that with CSV later — not here).

## Files

- `crates/sls-server/src/service.rs` — construct the catalog once (ticket 01 already added it to
  `Routes`); pass it into `NumericalEvaluation`; add the launch-route branch.
- `crates/sls-server/src/jobs.rs` — add `submit_scenario` to the `JobRecords` trait and `Jobs`.
- `crates/sls-server/src/run_record.rs` — `Record` gains `scenario_id`/`scenario_label`
  (`Option<String>`); `representation()` emits them when present.
- `docs/api/persisted-observations-v1.json` — allow optional `scenario_id`/`scenario_label`.
- `crates/sls-server/src/evaluation.rs` — `NumericalEvaluation` holds `Arc<ScenarioCatalog>` and
  selects the frame source by `scenario_id`.
- `crates/sls-server/src/lib.rs` — make `ScenarioCatalog` (and its accessors) usable from
  `evaluation` and `service` (`pub(crate)` is sufficient).
- `crates/sls-server/tests/http/scenarios.rs` — **new**: the launch contract + parity.
- (`docs/api/implemented-openapi.json` / `openapi.yaml` — document the new route and job fields; the
  full docs pass is a later item, but keep the OpenAPI truthful here.)

## Code to write

Admission, in `jobs.rs`:

```rust
fn submit_scenario(
    &self,
    project: &str,
    boot: Uuid,
    scenario_id: &str,
    scenario_label: &str,
    configuration: Value, // resolved, from the catalog (no tick_count yet)
    provenance: Value,    // from the catalog
    tick_count: u64,
    order: &dyn AdmissionOrder,
) -> Result<Value, AdmissionError> {
    let sequence = order.sequence().map_err(AdmissionError::Storage)?;
    let now = OffsetDateTime::now_utc().format(&Rfc3339).map_err(...)?;
    let id = Uuid::new_v4();
    let mut configuration = configuration;
    configuration["tick_count"] = json!(tick_count);
    let job = json!({
        "id": id, "project_id": project, "submitted_server_id": boot,
        "record_version": 1, "state": "queued", "cancellation_requested": false,
        "admission_sequence": sequence,
        "progress": {"completed_points": 0, "total_points": tick_count},
        "created_at": now, "configuration": configuration, "provenance": provenance,
        "scenario_id": scenario_id, "scenario_label": scenario_label,
    });
    std::fs::create_dir_all(self.directory).map_err(...)?;
    LocalRecord::new(&self.directory.join(id.to_string()), &serde_json::to_vec(&job)?).publish()?;
    Ok(job)
}
```

Route, in `Routes::reply` (a new branch alongside the existing `/v1/projects` open route; resolve the
project with the same `Projects::new(self.projects).project(parts[3])` pattern, then):

```rust
if method == "POST" && parts.len() == 7 && parts[4] == "scenarios" && parts[6] == "jobs" {
    let scenario_id = parts[5];
    let Some(scenario) = self.scenarios.definition(scenario_id) else {
        return Problem::new(404, "scenario_not_found", "Unknown scenario").reply();
    };
    // ... resolve project (404 project_not_found), compute directory = root/.sls/jobs ...
    let jobs = Jobs::new(&directory, self.schema);
    match jobs.submit_scenario(
        project_id,
        self.record.server_id,
        scenario_id,
        &scenario.metadata.label,
        scenario.definition.configuration.clone(),
        scenario.definition.provenance.clone(),
        scenario.definition.tick_count,
        &Projects::new(self.projects),
    ) {
        Ok(job) => match self.worker.enqueue(directory.clone(), job["id"].as_str()?.to_owned()) {
            Ok(()) => Reply::new(202, job, false),
            Err(error) => Problem::new(500, "worker_unavailable", &error.to_string()).reply(),
        },
        Err(error @ AdmissionError::Storage(_)) => FailureProblem::new(500, "job_storage_error", &error).reply(),
        Err(error) => FailureProblem::new(422, "invalid_configuration", &error).reply(),
    }
}
```

Evaluation, in `evaluation.rs`:

```rust
pub struct NumericalEvaluation<'a> {
    version: &'a str,
    scenarios: Arc<crate::scenario::ScenarioCatalog>,
}
// in evaluate(), for Configuration::Timeline(input):
let results = ResultStore::new(&directory.join(format!("{id}.result")));
if let Some(scenario_id) = job["scenario_id"].as_str() {
    let definition = self.scenarios.definition(scenario_id)
        .ok_or_else(|| EvaluationFailure::Runtime("unknown scenario id in job record".into()))?;
    let frames = crate::workload::MemoryTicks::new(&definition.frames);
    return TimelineWorkload::new(input).controlled(&frames, &results, progress);
}
let store = TickStore::new(&directory.join(format!("{id}.ticks")));
return TimelineWorkload::new(input).controlled(&store, &results, progress);
```

`NumericalEvaluation::new` takes the catalog; `HttpService::binding` builds
`Arc::new(ScenarioCatalog::bundled())` once and shares it with both `Routes` and
`NumericalEvaluation`.

## Implementation order

1. Extend the record schema (`scenario_id`/`scenario_label`) + `Record` + `representation()`; make
   `ScenarioCatalog` accessible from `evaluation`/`service`.
2. Add `Jobs::submit_scenario` + unit tests.
3. Wire the catalog into `NumericalEvaluation` and select the frame source by `scenario_id`.
4. Add the launch route in `service.rs`.
5. HTTP tests: launch, 404s, recorded fields, no `.ticks` file, result parity.
6. `mise run fmt`, full `mise run ci`, EO/Angry audit.

## Test suite

**Unit** (`jobs` / `run_record`): `submit_scenario_records_scenario_id_label_and_tick_count`,
`submit_scenario_sets_total_points_to_tick_count`, `record_round_trips_scenario_fields`.

**Integration** (`tests/http/scenarios.rs`): `launches_a_scenario_and_reaches_a_succeeded_result`
(admit → poll → succeeded → result row count equals `tick_count`),
`records_scenario_id_and_label_on_the_job`,
`returns_404_for_an_unknown_scenario`,
`returns_404_for_an_unknown_project`,
`launches_the_same_scenario_independently_multiple_times`,
`does_not_materialize_a_per_job_ticks_store` (assert no `<id>.ticks` file after success).

**Parity** (deep): launch a scenario via the route and assert its per-tick SNR matches the committed
reference (reuse the numeric expectations already asserted by `tests/http/presets.rs` /
`docs/science/reference/scenario/independent.json`), proving the in-memory path computes the same
numbers as the legacy streamed path.

## Acceptance criteria & definition of done

- [ ] `POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs` returns 202 with a job id.
- [ ] The admitted job records `scenario_id` and `scenario_label`, and its `tick_count` and
      `total_points` are set at admission (no "awaiting ticks" state).
- [ ] The job enqueues and runs to a succeeded timeline result whose per-tick SNR matches the
      previous config+stream path.
- [ ] Launching the same scenario multiple times yields distinct, independent jobs.
- [ ] An unknown scenario id returns 404; an unknown/unopened project returns 404.
- [ ] Scenario-launched jobs do not materialize a per-job `.ticks` copy.
- [ ] Unit + HTTP + parity tests cover the above; `mise run fmt` + full `mise run ci` green.

## Review & handoff

Independent review (DeepSeek V4.1 Flash, three rounds) ended **ACCEPT** — resolved 7, open 0, new 4
(worst severity MINOR). Committed.

Documented deviations and follow-ups (non-blocking):

- **NEW-1 (MINOR)** — `NumericalEvaluation::bundled(version) -> Result<Self, Failure>` is a factory
  that performs parse work (the ticket-01 S1 shape); only test/embedding call sites use it. Follow-up:
  a bind-only constructor.
- **NEW-2 (MINOR)** — the parity assertion compares Booleans and hides the observed/expected dB
  values; surface them in the failure message.
- **NEW-3 (NIT)** — `HttpService::with_evaluation` stores a `version: ""` sentinel; replace with a
  two-variant field.
- **NEW-4 (NIT)** — `returns_404_for_an_unknown_project` uses `unwrap()` and re-builds the launch
  fixture; route through the `Result` fixture.
- **Supersession** — `MemoryTicks` was removed from production (the in-memory frame source is now
  `impl TickFrames for Scenario`); the ticket-02 carry-forward `N2` is superseded, not literally
  implemented.
- **Deviation** — `docs/api/persisted-observations-v1.json` was intentionally left unchanged (it holds
  observation shapes only; the run-record envelope lives in `Record` + OpenAPI `Job` + `server-api.md`).
