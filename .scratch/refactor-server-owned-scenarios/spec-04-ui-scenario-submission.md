# Spec 04: UI scenario submission

**Status:** ready-for-agent

**Scope:** Item 4 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0003-browser-sole-surface-cli-lifecycle.md`.

## Problem Statement

The browser UI still hardcodes the two preset scenarios and round-trips their configuration and tick
content. Scenarios are now server-owned with a metadata catalog (ticket 01) and an atomic launch
route (ticket 03). The UI should fetch the catalog and launch by id, and show only run information —
never results or provenance.

## Solution

The UI fetches the scenario catalog and renders it; picking a scenario launches it by id. The
hardcoded presets and their content round-trip are deleted. The simulation list and dashboard show
only run information (state, live progress, resolved configuration, timestamps, scenario label,
cancel, shutdown); provenance and results are not rendered.

## User Stories

1. As a user, I want the New Simulation dialog to list the server's scenarios from the catalog, so
   that I see exactly what is available to run.
2. As a user, I want picking a scenario to launch it by id, so that I never send scenario content.
3. As a user, I want the simulation list to show state, progress, and the scenario label, so that I
   can monitor runs.
4. As a user, I want the dashboard to show resolved configuration and timestamps only, so that I see
   the run's inputs without scientific metadata.
5. As a user, I want no provenance and no results rendered in the UI, so that results stay
   server-side.
6. As a user, I want cancel and shutdown to keep working, so that I can manage the server.

## Implementation Decisions

- **Catalog-driven.** The UI fetches `GET /v1/scenarios` and renders the returned metadata; launching
  submits by id to `POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs`.
- **Remove hardcoding.** Delete the preset module and the hardcoded New Simulation cards, along with
  any client-side configuration/tick fetching.
- **Monitoring only.** The dashboard renders run information (state, progress, resolved
  configuration, timestamps, scenario label); provenance and results are not part of the UI.

## Testing Decisions

- **Primary seam — the browser.** Drive the served UI (the existing Playwright harness) and assert
  the New Simulation dialog lists the catalog scenarios, launching one runs it, and the dashboard
  shows run information only.
- **What makes a good test.** Assert user-visible behavior — the list contents and the absence of
  result/provenance rendering — never internal component state.
- **Prior art.** The existing Playwright smoke and e2e suites and their fixtures.

## Out of Scope

- Server-side CSV results (plan item 2).
- Removing the legacy input path (plan item 3).
- The CLI shrink to `ui` + server lifecycle (plan item 5).
- The milestone E2E rewrite and docs rewrite (plan item 6).

## Further Notes

- The UI becomes the sole user surface; it never renders results. Downstream consumers read the
  server-side CSV out-of-band.
