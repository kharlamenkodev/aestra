# Spec 03: Remove the legacy input path

**Status:** ready-for-agent

**Scope:** Item 3 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0001-server-owned-scenarios.md` and
`docs/adr/0004-ingredient-stages-internal.md`.

## Problem Statement

The server still accepts the legacy config-admission + tick-streaming path — `POST
/v1/projects/{project_id}/jobs` with any of the eight workload kinds, plus `POST .../ticks` — and
ships the preset JSON/JSONL assets and the `sls-scenario` translation crate. Scenarios are now
server-owned (tickets 01–03), so this path is dead weight and exposes the seven non-timeline
ingredient stages as public admission targets, against ADR 0004.

## Solution

Remove the legacy config-admission route and the `/ticks` streaming endpoint; the scenario route is
the only job-submission path. Remove the seven non-timeline workload kinds from the public admission
schema — they remain as internal code, validated by unit and reference tests. Delete the preset
JSON/JSONL assets and retire the `sls-scenario` crate.

## User Stories

1. As a user, I want the only way to start a simulation to be by scenario id, so that there is one
   submission path.
2. As a user, I want the legacy `POST /v1/projects/{project_id}/jobs` admission to be gone (404), so
   that arbitrary configurations cannot be submitted.
3. As a user, I want `POST .../ticks` to be gone (404), so that no client streams tick frames.
4. As a user, I want the seven non-timeline workload kinds to be unreachable through the public API,
   so that the ingredient stages stay internal.
5. As a user, I want the scenario route to keep working, so that simulations still run end to end.
6. As a developer, I want the ingredient stages (element, endpoints, array, propagation, budget) to
   remain as code with unit and reference tests, so that the 3GPP model stays validated.
7. As a developer, I want the preset JSON/JSONL assets and the `sls-scenario` crate removed, so that
   the embedded TOML is the single canonical scenario source.

## Implementation Decisions

- **Single submission path.** Remove the legacy config-admission route and the `/ticks` route;
  requests to them return `404 route_not_found`. The scenario route is the only admission path.
- **Public schema reduction.** The seven non-timeline workload kinds leave the public admission
  schema; only the timeline scenario is admitted, by id.
- **Internal ingredients.** The element, endpoints, array, propagation, and budget stages, and their
  sweep/distance modes, stay as code with unit and reference tests; they are not exposed through the
  API.
- **Asset removal.** Delete the preset JSON/JSONL assets and retire the `sls-scenario` crate (its
  TOML parse already lives server-side).

## Testing Decisions

- **Primary seam — the HTTP API.** Assert the legacy admission and `/ticks` return 404, the scenario
  route still runs a scenario to success, and the seven non-timeline kinds are no longer admitted.
- **Secondary seam (existing) — ingredient stages.** The existing unit and reference tests for the
  ingredient stages remain green; no new seam is introduced.
- **What makes a good test.** Assert external behavior — the removed routes return 404 and the
  scenario route still works — never internal storage details.
- **Prior art.** The existing HTTP admission/`/ticks` tests and the workload unit/reference tests.

## Out of Scope

- Server-side CSV results (plan item 2).
- The UI catalog fetch and submit-by-id (plan item 4).
- The CLI shrink to `ui` + server lifecycle (plan item 5).
- The milestone E2E rewrite and docs rewrite (plan item 6).

## Further Notes

- This is the "contract" step: it removes what tickets 01–03 made obsolete. The ingredient stages
  are deliberately kept (they are the 3GPP model and the basis for future SINR/Doppler work), but
  they are validated by tests only, never by public admission.
