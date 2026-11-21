# 06: Exercise job lifecycle and both trajectories through scenario launch

**What to build:** A developer can verify that a catalog job can be listed, inspected, cancelled and reopened, and that the crossing scenario still produces its expected SNR curve. These checks must work with the legacy submission mechanism removed.

**Blocked by:** 03, Atomic scenario launch route (completed).

**Status:** ready-for-agent

## Architecture

This is the test migration before removing either input path. A project has one URL for launching a particular scenario and another for reading its jobs. A fixture that stores only a jobs URL and posts every action there will exercise the wrong contract. Bind the project ID, use the catalog ID at launch, and use the returned job UUID for subsequent reads and cancellation.

Use the real HTTP service and project store. Use the existing controllable evaluator for schedules that must stop at an exact boundary. Use the real numerical evaluator for the CSV and trajectory checks. The catalog scenarios contain 20,000 and 30,000 frames. A handshake for every frame would turn a queue-ordering check into a long numerical test.

## Files and code to write

1. Start with `crates/sls-server/tests/http/scenarios.rs`. Its `LaunchService::launch_scenario`, `terminal` and `csv` already demonstrate the request, terminal polling and result decoding. Share the applicable fixture behavior with the crossing test in the HTTP target's existing `tests/support/` layout. Let the fixture own its temporary root and server until the last read. Keep protocol failures diagnostic by returning the status and problem body.
2. In `crates/sls-server/tests/fixtures/controlled.rs` and `tests/runtime.rs` in that crate, migrate the lifecycle cases that construct element or sweep configurations solely to obtain jobs. Change `ControlledServer::submit` and the direct posts inside `Ordering`, including the client-disconnect branch. For a rejected admission followed by a valid one, use an unknown scenario ID. The next admitted sequence must still demonstrate that the rejected launch consumed no sequence number.
3. Keep deterministic start, selected progress, and pre-commit gates for FIFO, failure and cancellation races. Release the first job only after the second has been admitted for the queued case. For tests that need the real evaluator to finish, forward all progress to the worker but pause only at the boundaries the test controls. Update expected events to those observed boundaries and use the admitted total for final progress. Keep the existing controlled failure/panic mechanism for failure cases.
4. In `crates/sls-server/tests/e2e/persistence.rs`, follow `TerminalHistory`, `IsolatedHistory`, the crash/recovery setup and `RetainedCsv`. Use a catalog job for newly created history. Compare the job UUID, terminal snapshot or CSV bytes before and after a real restart, according to the existing test's purpose. Exercise a failed job with the controlled evaluator or a valid historical failed record. A negative antenna angle cannot be supplied to scenario launch. Keep historical-format and corrupt-record fixtures for tests that specifically depend on those formats.
5. In `crates/sls-server/tests/http/presets.rs`, replace `CommittedCrossing`, configuration admission and `stream_ticks` with a launch of `perpendicular-crossing`. Read the completed job's CSV as before. Consolidate with the scenario HTTP tests or rename the module and update `tests/http.rs`. This step releases a consumer of both the asset files and the POST routes.

The wire sequence for a newly admitted job is:

```text
POST /v1/projects                                      {"root":"<owned temporary project>"}
POST /v1/projects/{project}/scenarios/move-away/jobs   {}  -> 202, job UUID
GET  /v1/projects/{project}/jobs                          -> list containing that UUID
GET  /v1/projects/{project}/jobs/{job}                    -> same job
POST /v1/projects/{project}/jobs/{job}/cancel          {}  -> observe terminal cancellation
```

## Tests to write or adapt

| Contract                                   | Setup and independent observation                                                                                                                                                                                                                         |
| ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| List and detail address the admitted job   | Launch in project A. Find the returned UUID in A's list and read its scenario ID from detail. A lookup through project B must still conceal it. Use separate tests for listing and isolation.                                                             |
| Cancellation wins at the intended boundary | Hold one worker at its start, queue a second job, cancel the second, then release the first. Observe the second job's terminal state and retain the existing check that it never starts. Exercise running cancellation at a controlled progress boundary. |
| Recovery preserves history                 | Stop and reopen a completed job's project. Compare the original terminal record and CSV in their respective tests. For a forced interruption, retain the observed progress and the existing `server_interrupted` outcome on reopening.                    |
| Crossing still has its physical signature  | Launch `perpendicular-crossing`, wait for success, and find `snr_db [dB]` by its CSV header. Compare ticks 0, 15,000 and 29,999. The middle SNR exceeds both endpoints, and the endpoints agree within the existing 1e-8 dB tolerance.                    |

Keep one final assertion per test with the observed ID, state or samples in the failure message. Reuse existing tests where they already prove the contract. Run the affected HTTP, runtime and persistence cases while developing. Reserve real full-trajectory and restart checks for their existing deep suites.

## Acceptance criteria

- [ ] The migrated lifecycle fixtures exercise the scenario POST with an empty JSON object. Listing, detail and cancellation use the job UUID returned by that POST.
- [ ] FIFO, isolation, rejected admission, cancellation and restart cases retain their distinguishing observations. They can run with the legacy route and preset files unavailable.
- [ ] The crossing CSV check passes on catalog frames and has no dependency on the preset generator, JSON/JSONL inputs or tick upload.
- [ ] The production API still supports both admission paths at this migration step. Existing ingredient reference coverage is preserved.
- [ ] After the final implementation edit, run `mise run fmt` and `mise run ci`. Record the gate result and separately review changed fixtures against Elegant Objects and tests against Angry Tests.
