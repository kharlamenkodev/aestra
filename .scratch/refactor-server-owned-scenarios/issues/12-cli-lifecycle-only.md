# 12: Shrink the CLI to ui and server lifecycle

**What to build:** The CLI offers only `sls ui` and `sls server shutdown` (plus the hidden `sls server serve` used for automatic startup). `sls run`, the TUI monitor, and client-side tick streaming are removed.

**Blocked by:** 13, Launch the milestone E2E through the scenario route, which removes the last `sls run` caller in the test suite.

**Status:** ready-for-agent

## Architecture

`crates/sls-cli/src/lib.rs` declares subcommands `Run` (config submission), `Ui`, and `Server { Shutdown, Serve }`; a bare invocation defaults to `Action::Monitor` (the TUI). `submission.rs` implements `sls run` — it reads a TOML, calls `sls_scenario::ScenarioTranslator.translate`, opens a project, POSTs `{configuration}`, then streams ticks over `Streaming`. The monitor and its table computations live in `monitor.rs` plus the `sweep`, `propagation`, `budget`, `distance`, and `timeline` modules.

The shrink removes the submission and monitor surfaces and changes the default action to `Ui`, leaving `Ui` and `Server { Shutdown, Serve }`. This also removes the last `sls_scenario` consumer in the CLI, which ticket 09 needs.

## Implementation order and files

1. Confirm the only remaining `sls run` caller in the test suite is gone (ticket 13). Search the workspace for `--config`, `"run"`, and `Submission`. `sls export` is already absent from `lib.rs`; verify no export surface remains anywhere in `crates/sls-cli`.
2. In `crates/sls-cli/src/lib.rs`, remove the `Run` subcommand and `Action::Run`, remove `Action::Monitor`, and make the default (no subcommand) select `Action::Ui`. Keep `Action::Ui`, `Action::Serve`, and `Action::Shutdown`.
3. Delete `crates/sls-cli/src/submission.rs` (config submission and tick streaming) and its `sls_scenario::Translation` and `Streaming` imports.
4. Delete `crates/sls-cli/src/monitor.rs` and the table modules `sweep.rs`, `propagation.rs`, `budget.rs`, `distance.rs`, `timeline.rs` where they are consumed only by the monitor. Keep `browser.rs` (used by `sls ui`).
5. Remove the `sls_scenario` dependency from `crates/sls-cli/Cargo.toml` (and any `[[bin]]`/feature references). Refresh `Cargo.lock` narrowly.
6. Remove or adapt the CLI tests that exercise the removed surfaces: `crates/sls-cli/tests/monitor_contract.rs`, `crates/sls-cli/tests/{distance,propagation,sweep,timeline}_table.rs`, and the e2e specs under `crates/sls-cli/tests/e2e/` that drive `sls run` or the monitor for the ingredient kinds (`arrays`, `budget`, `distance`, `propagation`, `sweeps`, `monitor`). Before retiring an assertion, confirm the same scientific quantity is covered in `crates/sls-core/tests/` or the internal workload tests; move any unique numerical assertion there with its reference and tolerance.
7. Update `crates/sls-cli/tests/cli_contract.rs` and the long-help fixture to assert the reduced command surface.

## Tests to write or adapt

- `crates/sls-cli/tests/cli_contract.rs`: assert `sls ui` and `sls server shutdown` remain and that `sls run`/the monitor are absent or error cleanly; assert the default invocation no longer opens a monitor.
- Keep `crates/sls-cli/tests/smoke/` and the `ui`/`shutdown` e2e specs as positive controls.
- In `crates/sls-core/tests/` or `crates/sls-server/src/workload/`, ensure every unique scientific quantity retired with the CLI specs has a surviving assertion.

## Acceptance criteria

- [ ] `sls ui` and `sls server shutdown` are the only public commands; `sls run`, the TUI monitor, and client-side tick streaming are gone.
- [ ] The CLI no longer depends on `sls_scenario`; the workspace builds and the CLI tests for the retained commands pass.
- [ ] Ingredient-stage scientific coverage survives in `crates/sls-core` or the workload tests; no unique numerical assertion is lost without a recorded replacement.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage. Separately review EO boundaries and Angry Tests coverage, including fixtures.
