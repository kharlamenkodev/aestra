# 13: Launch the milestone E2E through the scenario route

**What to build:** The milestone acceptance E2E launches `move-away` through `POST /v1/projects/{id}/scenarios/{scenario_id}/jobs` and reads the server-side CSV, keeping the independent-reference SNR and path-loss verification.

**Blocked by:** 03, Add the atomic scenario launch route; 05, Write the server-side CSV result.

**Status:** ready-for-agent

## Architecture

`crates/sls-cli/tests/support/scenario.rs` drives the legacy path: `EvaluationWorkflow::admitted()` writes `docs/science/reference/scenario/evaluation.toml` into the project, runs the `sls` executable with `run --config evaluation.toml --detach`, captures the subprocess exit code, then opens the project and polls the job list. The milestone assertions in `crates/sls-cli/tests/e2e/scenario.rs` check a subprocess `exit`, the terminal state, 20 000 reported ticks, the endpoint positions, the independent SNR/path-loss agreement within 1e-8 dB, and the CSV columns.

The migration replaces the config-and-stream launch with a direct scenario-route launch through `HttpClient`, keeping the CSV read from `.sls/jobs/{id}.csv` and the reference comparison. This removes the milestone's dependence on `sls run`, which ticket 12 then deletes.

## Implementation order and files

1. In `crates/sls-cli/tests/support/scenario.rs`, rewrite `EvaluationWorkflow::admitted()` to open the project with `HttpClient` and POST `{}` to `/v1/projects/{project_id}/scenarios/move-away/jobs`, returning the job id. Remove the `SCENARIO` `include_str!` of `evaluation.toml` and the `Process`/`sls run` launch.
2. Replace the `exit` observation. There is no subprocess after the migration; record the launch route's HTTP status (202) or an equivalent success signal in the observation, and update `crates/sls-cli/tests/e2e/scenario.rs:44-55` (`completes_and_reports_twenty_thousand_ticks`) to assert that signal instead of `exit: 0`.
3. Keep `completed()` polling, `csv()` reading `.sls/jobs/{id}.csv`, and the observation shape used by the endpoint, SNR-agreement, and CSV-column tests. Adjust only what the launch migration forces.
4. Confirm the remaining milestone tests (`places_the_ue_at_both_trajectory_endpoints`, `matches_the_independent_start_and_end_snr_and_path_loss`, `writes_the_csv_with_the_expected_columns_and_every_tick_row`) still pass unchanged.

## Tests to write or adapt

- The milestone tests in `crates/sls-cli/tests/e2e/scenario.rs` are the acceptance; keep every numerical assertion and the column/row checks intact.

## Acceptance criteria

- [ ] The milestone E2E launches `move-away` via the scenario route (no `sls run`, no configuration submission, no tick streaming, no `evaluation.toml` write).
- [ ] It still verifies 20 000 ticks, the endpoint positions, and the independent SNR/path-loss reference within 1e-8 dB, and reads the CSV with the expected columns from the project's job store.
- [ ] No `sls run` reference remains in the milestone fixture.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage. Separately review EO boundaries and Angry Tests coverage, including fixtures.
