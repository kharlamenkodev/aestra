# 14: Rewrite the scenario, API, and run docs for the new flow

**What to build:** The scenario and boresight-crossing READMEs, the server API doc, and the build/run doc describe the launch-and-read flow, the browser-only surface, and the lifecycle CLI.

**Blocked by:** 12, Shrink the CLI to ui and server lifecycle; 13, Launch the milestone E2E through the scenario route. Coordinate with 07 for the served API schema.

**Status:** ready-for-agent

## Architecture

Four documents still describe the legacy config-and-stream or export flow: `docs/science/reference/scenario/README.md`, `docs/examples/boresight-crossing/README.md`, `docs/api/server-api.md`, and `docs/build-and-run.md`. There is no code seam here — the acceptance is prose accuracy against the implemented behavior.

The docs must describe: `GET /v1/scenarios` returning the catalog, `POST /v1/projects/{id}/scenarios/{scenario_id}/jobs` launching by id, the job-owned CSV result read from the project's job store, the browser as the sole user surface, and `sls ui` + `sls server shutdown` as the CLI.

## Implementation order and files

1. Read the current `docs/science/reference/scenario/README.md` and `docs/examples/boresight-crossing/README.md`, and rewrite the reproduction steps to fetch the catalog, launch by scenario id, and read the server-side CSV. Keep the independent reference and any numeric expectations accurate.
2. Rewrite `docs/api/server-api.md` to describe the scenario route and the server-side CSV result. Remove the retired endpoint documentation (`/ticks`, `/result`, `/export`, `/manifest`, the seven ingredient admission kinds, and the preset asset routes) in lock-step with ticket 07's served `docs/api/implemented-openapi.json` and `docs/api/openapi.yaml` edits. Do not describe endpoints the server no longer serves.
3. Rewrite `docs/build-and-run.md` to describe the browser UI and the lifecycle CLI. Remove `sls run`/monitor/export instructions.
4. Review `docs/api/future-server-api.md` and `docs/smoke-tests.md` for stale descriptions of the removed flow; update or remove as appropriate. Do not rewrite ADRs or historical tickets.

## Tests to write or adapt

- No code seam. Verify prose truthfulness against the implemented routes and CLI by reading the relevant source and tests. The `lint:spelling` and `docs` CI stages already run.

## Acceptance criteria

- [ ] Each rewritten document describes the launch-and-read flow, the browser-only surface, and the lifecycle CLI accurately.
- [ ] No document still describes the removed config submission, tick upload, or export flow.
- [ ] The API doc agrees with the served `implemented-openapi.json`/`openapi.yaml` about the surviving routes.
- [ ] Run `mise run fmt` and the full `mise run ci` after the final implementation edit. Report the result and any failed stage.
