# Spec 06: E2E and docs rewrite

**Status:** ready-for-agent

**Scope:** Item 6 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0001-server-owned-scenarios.md` and
`docs/adr/0002-csv-results-polymorphic-output-seam.md`.

## Problem Statement

The milestone E2E still drives the legacy config-and-stream path (submitting a TOML, streaming ticks,
and exporting over HTTP), and the docs describe that old flow. Scenarios are now launched via the
scenario route and results are a server-side CSV. The acceptance gate and docs must reflect the real
flow.

## Solution

Rewrite the milestone E2E to launch the scenario via the scenario route and read the server-side CSV.
Rewrite the scenario and boresight-crossing READMEs, the server API doc, and the build/run doc to the
new flow. (The 64 MiB peak-RSS guard was already dropped.)

## User Stories

1. As a developer, I want the milestone E2E to launch the scenario via the scenario route and read
   the server-side CSV, so that the acceptance gate reflects the real flow.
2. As a developer, I want the milestone E2E to still verify the per-tick SNR against the independent
   reference, so that the numbers remain trusted.
3. As a developer, I want the scenario and boresight-crossing READMEs to describe the new
   launch-and-read flow, so that reproduction steps are accurate.
4. As a developer, I want the server API doc to describe the scenario route and the server-side CSV
   result, so that the API contract is truthful.
5. As a developer, I want the build/run doc to describe the browser UI and the lifecycle CLI, so that
   usage docs are accurate.

## Implementation Decisions

- **E2E rewrite.** The milestone E2E launches via the scenario route and reads the CSV from the
  project's job store, keeping the independent-reference SNR verification.
- **Docs rewrite.** Update the scenario and boresight-crossing READMEs, the server API doc, and the
  build/run doc to the scenario-route + server-side-CSV flow and the browser-sole-surface + lifecycle
  CLI.

## Testing Decisions

- **Primary seam — the E2E.** The real executable launches a scenario through the scenario route and
  the CSV is read and verified against the independent reference.
- **Docs.** Prose accuracy is reviewed for truthfulness against the code; there is no code seam.
- **Prior art.** The existing milestone E2E and the scenario/boresight-crossing README reproduction
  steps.

## Out of Scope

- Server-side CSV results (plan item 2).
- Removing the legacy input path (plan item 3).
- The UI catalog fetch and submit-by-id (plan item 4).
- The CLI shrink to `ui` + server lifecycle (plan item 5).

## Further Notes

- This item closes the loop: the acceptance gate and the docs describe the post-refactor reality, not
  the legacy config-and-stream flow.
