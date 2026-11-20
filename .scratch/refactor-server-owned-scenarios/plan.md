# Refactor: server-owned scenarios

Move the two timeline scenarios fully onto the server (canonical TOML parsed once at startup),
reduce the browser to a control/monitoring surface, write results as server-side CSV, and shrink the
CLI to lifecycle. The decisions and terms are recorded in `GLOSSARY.md` and `docs/adr/0001`–`0004`.

## Target state

- The server parses each embedded scenario TOML once at startup into a static configuration plus
  ordered tick frames, held in memory.
- `GET /v1/scenarios` returns metadata only; `POST /v1/projects/{id}/scenarios/{scenario_id}/jobs`
  admits a scenario atomically (records `scenario_id` + `label`, sets `tick_count`, enqueues).
- On success the server writes a job-owned CSV through a polymorphic output seam: provenance and
  resolved configuration as a metadata section, then one row per tick (SNR now, more later).
- The UI lists scenarios, runs by id, and shows only run information (state, progress, resolved
  configuration, timestamps, scenario label, cancel, shutdown) — no provenance, no results.
- The CLI is `sls ui` and `sls server shutdown`.

## Changes

### Server (`sls-server`)

1. Add a scenario catalog module that embeds the two TOMLs (`evaluation.toml`,
   `boresight-crossing.toml`) and parses each at startup into configuration + tick frames,
   retaining finiteness and dynamic-node validation.
2. Add `GET /v1/scenarios` (metadata) and `POST /v1/projects/{id}/scenarios/{scenario_id}/jobs`
   (atomic admission).
3. Replace the timeline evaluation's `.ticks`-store read with iteration over the in-memory frames;
   remove `TickStore`, the per-job `.ticks` copy, and the "awaiting ticks" state.
4. Add a polymorphic result writer (trait) with a CSV implementation embedding provenance +
   resolved configuration + per-tick rows; write it on success.
5. Remove `/ticks`, `/result`, `/export`, `/manifest`, the seven non-timeline admission kinds, and
   the `/move-away/*` + `/perpendicular-crossing/*` asset routes. Keep projects, job list/detail,
   cancel, health, server info/shutdown, directory listing, and the web root.

### Engine / scenario translation

6. Fold the scenario TOML parse + validation into the server; stop using `sls-scenario` at runtime.
   Delete `crates/sls-ui/presets/*` (JSON/JSONL) and `sls-scenario`'s `WritesPresetAssets`/
   `PresetAssetsWriter` (and the crate if it becomes unused).

### UI (`sls-ui`)

7. Fetch the catalog from `GET /v1/scenarios`; submit by id; delete `presets.ts`, the
   config/ticks round-trip, and the hardcoded cards.
8. Dashboard: drop provenance; keep state/progress/resolved configuration/timestamps/scenario
   label/cancel. No results rendering.

### CLI (`sls-cli`)

9. Remove `sls run`, `sls export`, the TUI monitor, and the tick-streaming client; keep `sls ui`
   and `sls server shutdown`.

### Tests

10. Rewrite the milestone E2E to launch via the scenario route and read the CSV from the project
    store; remove the 64 MiB peak-RSS guard.
11. Update HTTP tests and remove coverage for the deleted endpoints and kinds. Ingredient-stage
    unit and reference tests stay.

### Docs

12. Rewrite `docs/science/reference/scenario/README.md`, `docs/examples/boresight-crossing/README.md`,
    `docs/api/server-api.md`, and `docs/build-and-run.md` to the new flow.

## Suggested order

1. Server catalog + scenario route + in-memory timeline evaluation (with tests).
2. Result CSV writer (polymorphic) + drop `/result`/`/export`/`/manifest`.
3. Remove the seven admission kinds + `/ticks` + preset assets; drop `sls-scenario` usage.
4. UI catalog + submit-by-id + dashboard cleanup.
5. CLI shrink.
6. E2E + docs rewrite; remove the 64 MiB guard.
