# 10: Launch browser scenarios from the catalog

**What to build:** The New Simulation dialog lists scenarios fetched from `GET /v1/scenarios`, and picking one launches it by id. The hardcoded preset cards and the client-side configuration/tick round-trip are deleted.

**Blocked by:** 03, Add the atomic scenario launch route; 06, Exercise job lifecycle through scenario launch.

**Status:** ready-for-agent

## Architecture

`crates/sls-ui/web/src/presets.ts` hardcodes two presets (`MOVE_AWAY`, `PERPENDICULAR_CROSSING`) with a `configUrl`/`ticksUrl`, and `submitPreset` round-trips content: `getJson(configUrl)` → `admitJob(projectId, { configuration })` → `streamTicks(...)`. The server already serves the same metadata over `GET /v1/scenarios` as `ScenarioMetadata { id, label, description, tags, trajectory, tick_count }` (`crates/sls-server/src/scenario.rs:8-15`), so the UI should fetch that shape instead of re-declaring it.

The write path becomes catalog lookup in the browser → `POST /v1/projects/{id}/scenarios/{scenario_id}/jobs` with an empty JSON object → the returned job id. There is no configuration submission and no tick upload.

## Implementation order and files

1. Inspect the served catalog shape and its JSON field names at `crates/sls-server/src/scenario.rs` (`ScenarioMetadata`) and the `GET /v1/scenarios` handler in `crates/sls-server/src/service.rs`. Confirm the exact serialized keys so the client type matches.
2. In `crates/sls-ui/web/src/api.ts`, add `listScenarios(): Promise<Scenario[]>` (a typed `getJson("/v1/scenarios")`) and `launchScenario(projectId, scenarioId): Promise<string>` posting `{}` to the scenario route and returning the job id. Delete `admitJob` and `streamTicks` (the legacy config/tick submission) once no caller remains.
3. Replace `crates/sls-ui/web/src/presets.ts` with the catalog fetch and launch. Delete the hardcoded `Preset`, `MOVE_AWAY`, `PERPENDICULAR_CROSSING`, `submitPreset`, and any `rememberPresetLabel`/`readPresets` storage that is preset-specific (keep a label-remembering behavior only if the job label is no longer returned by the catalog or the job record).
4. Rewrite `crates/sls-ui/web/src/components/NewSimulationModal.tsx` to fetch the catalog, render one card per scenario from its metadata (`label`, `description`, `tags`, `trajectory`, `tick_count`), and call `launchScenario` on pick. Remove the hardcoded `CARDS` and the "custom scenarios arrive later" copy.
5. Update the Playwright helpers in `crates/sls-ui/web/tests/helpers/sls.ts` that seed failed jobs, admit timelines, or upload frames so they launch through the scenario route instead. Grep the e2e/smoke specs for `ticks.jsonl`, `configuration.json`, and `submitPreset` usages and migrate each to a catalog launch.
6. Run `mise run ui:check`, `mise run test:web`, and the affected Playwright specs before the full gate.

## Tests to write or adapt

- In `crates/sls-ui/web/src/components/NewSimulationModal.test.tsx`, assert the dialog lists the scenarios returned by the catalog and that picking one calls the launch function with the project id and scenario id (and none of the removed config/tick APIs).
- Update `crates/sls-ui/web/tests/e2e/d15-new-simulation-modal.spec.ts` to assert the dialog lists the catalog scenarios (labels visible) rather than hardcoded cards.
- `crates/sls-ui/web/tests/smoke/d16-move-away-succeeds.spec.ts` and `crates/sls-ui/web/tests/e2e/d17-perpendicular-crossing-succeeds.spec.ts` must still reach `succeeded` via catalog launch. Confirm no helper fetches `ticks.jsonl`.

## Acceptance criteria

- [ ] The New Simulation dialog lists the scenarios from `GET /v1/scenarios`; nothing is hardcoded in the client.
- [ ] Picking a scenario launches it by id with `{}` and reaches a `succeeded` terminal state.
- [ ] No client code fetches a configuration asset, uploads ticks, or calls the retired `POST /v1/projects/{id}/jobs` admission route.
- [ ] Playwright job setup no longer depends on the four preset assets or `submitPreset`.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage. Separately review EO boundaries and Angry Tests coverage, including fixtures.
