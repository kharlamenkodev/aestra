# 09: Retire the scenario translation crate

**What to build:** A clean workspace builds and tests both bundled scenarios with the server as the sole owner of runtime scenario parsing. Cargo and the CI pipeline no longer select the retired translation package.

**Blocked by:** 08, Stop generating and serving preset JSON and JSONL, and 12, Shrink the CLI to ui and server lifecycle, which removes the CLI submission code using `sls_scenario::Translation`. Independent of ticket 07's server route contraction.

**Status:** ready-for-agent

## Architecture

The remaining dependency is `sls-cli` → `sls-scenario` for the old TOML-to-wire conversion. The server already depends on `toml` directly. Its catalog embeds `docs/science/reference/scenario/evaluation.toml` and `docs/examples/boresight-crossing/boresight-crossing.toml`. At startup `ScenarioCatalog` parses those sources through `TimelineScenario::parse`, resolves the static configuration and validates the ordered frames. The numerical engine consumes the resulting inputs without taking ownership of parsing or HTTP. This removal needs no replacement crate or new parser interface.

## Implementation order and files

1. Check the merged prerequisites. Search the workspace for `sls_scenario`, `sls-scenario` and `sls-preset-assets`. Inspect `crates/sls-cli/src/submission.rs` and `crates/sls-cli/Cargo.toml`. Ticket 12 owns removal of the CLI caller. If a manifest dependency was left behind after the last import disappeared, remove it here. Check that 08 removed the generator binary and writer.
2. Before deleting tests, compare `crates/sls-scenario/src/lib.rs` and `tests/translation.rs` with `crates/sls-server/src/scenario_tests.rs` and `src/workload/timeline.rs`. Missing ticks, non-finite coordinates and ordered frames are still properties of catalog scenarios. Generating newline-delimited strings for HTTP and accepting arbitrary static CLI configurations were properties of the old translator. Retain a server parser test for each surviving property that lacks coverage.
3. Remove the remaining `crates/sls-scenario/` manifest, library and translation tests. Remove its member entry in root `Cargo.toml`. Let Cargo update `Cargo.lock` from the revised workspace (for example, `cargo check --workspace --offline` with the pinned dependencies present). Inspect the lockfile diff for the package and its dependency edges. Avoid a general dependency upgrade. Keep `toml` and other libraries with remaining consumers.
4. In `mise.toml`, remove the package from the explicit loops for `test:unit` and `test:integration`. Keep the per-crate test selection, zero retries and `--no-tests=fail` for every remaining package. Remove the obsolete package row in the root `README.md`. Check active workspace and CI configuration for any other reference. Historical tickets and ADRs can still name the retired package.
5. Run `cargo metadata --locked --no-deps --format-version 1` and inspect the workspace members. Run `mise run check` to compile all targets with the lockfile, then `mise run test:unit` and `mise run test:integration` to exercise the actual package lists. Use the standard full gate for acceptance.

## Tests to write or retain

- In `crates/sls-server/src/scenario_tests.rs`, retain the valid two-frame case and missing-ticks/wrong-kind rejection. Check whether the parser explicitly rejects a TOML tick coordinate of `nan` or `inf` when the rest of the scenario is valid. An out-of-range finite coordinate exercises a different case. Add the missing regression using the existing small TOML fixture. Assert rejection through the parser boundary with one diagnostic assertion.
- Verify frame ordering using the existing two-frame numerical or parser test: choose two distinct positions and observe them in authored order. Comparing only a count cannot detect reversed frames. Add a focused assertion only if the remaining tests would pass with those two frames swapped.
- Reuse the catalog HTTP tests and the scenario-to-CSV checks. The catalog should bind `move-away` to 20,000 ticks and `perpendicular-crossing` to 30,000. If the listing test checks only an unordered set of counts, compare the ID/count pairs instead. Existing scenario launch tests exercise the compiled-in TOML path after crate removal.
- Verify package removal through Cargo metadata and the real CI tasks. A unit test that parses the repository manifest would duplicate Cargo's own check.

## Acceptance criteria

- [ ] No active workspace member, dependency, Rust import, binary target, lockfile package or CI package selector references the removed crate. A locked all-target build succeeds.
- [ ] The server is the sole runtime parser of the two catalog TOMLs. Catalog IDs, tick counts, validation, frame order and scenario execution remain covered. The numerical engine has no new CLI, server or TOML dependency.
- [ ] Both affected mise test stages run successfully for their remaining packages. The root package inventory matches the built workspace.
- [ ] After the final implementation edit, run `mise run fmt` and `mise run ci`. Record the gate result and separately review changed parser tests and fixtures against EO and Angry Tests.
