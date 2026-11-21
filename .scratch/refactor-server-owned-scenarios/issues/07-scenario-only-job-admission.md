# 07: Make scenario ID the only public job admission

**What to build:** A client launches a catalog scenario with an empty JSON object and follows the returned job to completion. Submitting a configuration or uploading tick frames returns HTTP 404 with problem code `route_not_found`.

**Blocked by:** 06, Exercise job lifecycle and both trajectories through scenario launch. The remaining live callers also gate removal: spec 04's browser submission and Playwright job setup, spec 05's CLI submission and its tests, and spec 06's milestone launch fixture. Each dependency is satisfied when that caller stops using the routes. Dashboard presentation and prose edits can land separately.

**Status:** ready-for-agent

## Architecture

The write path is HTTP route recognition → catalog lookup → `Scenario::admission` → `Jobs::submit_scenario` → worker enqueue → `NumericalEvaluation` reading catalog frames → the existing result writer. The catalog supplies configuration, provenance and total points before enqueue. A new job already has all its input when the POST returns 202.

Historical reads have a different contract. `StoredRun::decode` uses `Configuration` and `Workload` to validate prior snapshots. Reopening a project can encounter ingredient records, a queued timeline without a tick count, or a prior job's tick file. Preserve the existing read and recovery rules while closing new admissions. In particular, an interrupted prior-boot job is recovered as failed and never re-enqueued.

## Implementation order and files

1. **Verify the callers have moved.** Inspect `crates/sls-ui/web/tests/helpers/sls.ts` as well as the browser UI. Its helpers seed failed jobs, admit timelines and upload frames. Inspect `crates/sls-cli/src/submission.rs` and `crates/sls-cli/tests/support/scenario.rs` for the old milestone launch. Search for POST call sites and `Streaming` across the workspace. GET job listing legitimately uses the same collection URL. Complete the prerequisite caller work in its owning spec.
2. **Recognize routes before decoding their bodies.** In `crates/sls-server/src/service.rs`, keep the loopback Host check first. `Routes::reply` currently calls `JsonBody::json` for almost every POST before matching it. Decode a JSON body only for a recognized mutation (open project, shutdown, scenario launch, cancel). Reject the retired method/path combinations before project lookup, content-type checks, request-size checks or reads of upload bytes. Reuse the existing unknown-route problem. Keep normal JSON size, media type and action-body validation on the four live mutations.
3. **Remove both admission branches together.** Narrow `canonical_jobs` to job collection GET, job detail GET and job cancel POST. Keep the separate scenario launch matcher. Delete the configuration POST arm, the streamed-body exception, `Routes::stream_ticks` and its imports. Preserve the existing atomic scenario launch handler, list pagination, job lookup and cancellation.
4. **Remove writes for incomplete jobs.** In `crates/sls-server/src/jobs.rs`, delete `Submission`, the legacy `JobRecords::submit` operation, tick completion trait/implementation, and `TickCompletionError`. Keep `submit_scenario` as the single writer of admission sequence, tick count, identity and queued state. Remove only unused error variants after checking `workload/`, which also uses admission errors for validation. Keep locking and final publication for running/cancelled jobs. In `Jobs::all`, keep recognizing old UUID-named tick artifacts when listing existing projects.
5. **Remove disk-backed evaluation input.** In `crates/sls-server/src/evaluation.rs`, a timeline job selects its parsed scenario by its stored `scenario_id`. Missing or unresolvable identity during execution should reach the existing damaged-record/error path without opening a file. Delete the `TickStore` fallback, its module and store-only tests in `src/tick_store.rs` and `src/tick_store/tests.rs`. Update `src/lib.rs`, `src/workload.rs`, `src/jobs.rs` and `src/evaluation_tests.rs` for removed imports and storage-only failure variants. Remove the upload client in `src/lib.rs` once its remaining callers have migrated. Keep `Exchange` and the ordinary HTTP client behavior.
6. **Preserve the scientific and persistence code.** In `src/workload/timeline.rs`, retain catalog TOML parsing, `FrameContract`, dynamic-node checks, ordered frames and per-tick budget evaluation. Migrate valid numerical and cancellation cases in `src/workload/timeline_tests.rs` to in-memory frames. Audit `src/jobs/tests.rs`, `src/run_record.rs`, `tests/run_records.rs` and `tests/fixtures/persisted-element.json` against the read contract. Do not delete ingredient implementations, independent fixtures or persisted-observation schemas when removing HTTP request types.
7. **Publish the reduced admission contract.** Update the `/v1/server` supported-workload list and the implemented API documents in `docs/api/implemented-openapi.json` (served at runtime) and `docs/api/openapi.yaml`. Remove POST from the jobs collection and the entire upload operation. Remove unused submission schemas and their references after tracing each reference. Preserve schemas needed for historical job detail, resolved configuration and provenance. Keep the scenario launch, list, detail and cancel contracts in both documents. Describe model revisions accurately wherever they identify scientific provenance.
8. **Move the remaining tests to their owning boundary.** Inspect `crates/sls-server/tests/http.rs`, its `http/{arrays,sweeps,budget,propagation,distance,timeline}.rs` modules, `tests/e2e/distance.rs`, `tests/client_bound.rs` and their support code. Retire assertions that require successful legacy admission or upload. For each independent scientific quantity that was asserted there, locate the corresponding assertion in `crates/sls-core/tests/` or the internal workload tests. Move any unique numerical assertion there with its existing reference and tolerance. Keep coverage for unrelated HTTP limits, worker lifecycle and old records at their existing boundaries.

## HTTP decision table

Use the path shape to decide which project mutations are live. The project branch already has `parts` from splitting the leading-slash URL. The two surviving project mutation shapes can be expressed as Rust slice patterns:

```rust
match (method.as_str(), parts.as_slice()) {
    ("POST", ["", "v1", "projects", _, "scenarios", _, "jobs"]) => { /* scenario launch */ }
    ("POST", ["", "v1", "projects", _, "jobs", job, "cancel"])
        if Uuid::parse_str(job).is_ok() => { /* cancel */ }
    // Retain the GET branches here. The fallback returns the existing route problem.
    _ => { /* existing fallback */ }
}
```

Put the JSON decode on the recognized action path and preserve the current error order for live routes. The two fixed paths outside this branch (open project and shutdown) need the same bounded decoder. Reuse the test-only `MemoryTicks` in `workload/timeline_tests.rs` for frame cases that used to open a store. For the retired upload probe, send `Content-Type: application/x-ndjson`, `X-Tick-Count: 1` and one newline-terminated frame.

| Method and path              | Input                                                                                                     | Expected observation                                            |
| ---------------------------- | --------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| POST project jobs collection | Formerly valid element configuration, then cases for the other six ingredient kinds and the timeline kind | 404, `route_not_found`, no job admitted                         |
| POST job ticks               | Realistic JSONL, with its original media type and tick count header                                       | 404, `route_not_found`                                          |
| POST either retired path     | Malformed JSON or body with an unsupported media type                                                     | Same route problem, including for an unknown project UUID       |
| GET project jobs collection  | Open project                                                                                              | 200 and a job page                                              |
| POST scenario jobs           | Known project, known scenario, `{}`                                                                       | 202, known tick count, terminal `succeeded`                     |
| POST scenario jobs           | Nonempty action body or unknown scenario                                                                  | Existing `invalid_action` or `scenario_not_found`, respectively |

## Tests to write or adapt

- Add HTTP cases alongside the scenario tests. Reuse previously accepted request fixtures for the seven kinds: `antenna.element.evaluate`, `antenna.endpoints.evaluate`, `antenna.array.evaluate`, `antenna.array.sweep`, `propagation.uma-los.evaluate`, `link.uma-los.evaluate` and `link.uma-los.sweep`. Check exact status and problem code. A table-driven observation can report each kind with its outcome. Exercise `link.uma-los.timeline` configuration submission too.
- For upload retirement, send raw bytes with the old headers, using the test HTTP agent. Assert the actual problem code. A JSON-only helper misses the regression where the router returns 415 first. Compare the list before and after rejected submissions in a separate side-effect test.
- Adapt the existing capability/served-schema tests in `tests/http.rs` to check the supported workload list and operations reachable from the public request schema. Check the jobs collection still has GET. Use the existing successful scenario-to-CSV and reference-SNR tests as positive controls.
- Reopen a project containing a valid schema-1 ingredient record. Verify public list/detail can read it. Cover an old interrupted timeline with no scenario ID and an old tick artifact using a real temporary store and the existing restart harness. Verify the established interruption outcome. These tests distinguish a route contraction from an incompatible on-disk change.

## Acceptance criteria

- [ ] Both retired POST routes return `404 route_not_found` before body parsing or record lookup. Neither can allocate a job or enqueue work.
- [ ] The scenario route is the sole advertised and functioning admission. A valid launch completes with its known tick count and existing CSV result. Job list, detail and cancel still work.
- [ ] Newly admitted jobs have no waiting-for-upload phase. No runtime evaluation opens a per-job tick input. Valid prior records and recognizable legacy artifacts can still be reopened under existing recovery rules.
- [ ] All seven ingredient modes remain covered by internal scientific tests. The served contract and its YAML counterpart agree about admission.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage. Separately review EO boundaries and Angry Tests coverage, including fixtures.
