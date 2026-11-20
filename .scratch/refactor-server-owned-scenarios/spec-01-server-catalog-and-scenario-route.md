# Spec 01: Server scenario catalog and scenario launch route

**Status:** ready-for-agent

**Scope:** Item 1 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0001`–`0004`.

## Problem Statement

Today the two timeline scenarios are reached through a client-side round-trip: a client fetches the
scenario's configuration and tick content from the server, then re-submits it (static configuration
admission followed by streamed tick frames). This exposes scenario content to clients, requires
client-side translation and streaming, and duplicates the scenario's ticks into a per-job store.
The user wants the server to own the scenarios and run them by id, so a client only lists scenarios
and launches one without ever handling its content.

## Solution

The server embeds the two canonical scenario TOMLs and parses each once at startup into a static
configuration and ordered tick frames. It exposes a metadata-only **catalog** listing and an atomic
**launch-by-id** route that admits and runs a scenario server-side, evaluating one SNR per tick in
order. The launched job records the scenario id and label and its known tick count immediately, with
no "awaiting ticks" state.

## User Stories

1. As a user, I want to list the scenarios the server can run, so that I can choose one to launch.
2. As a user, I want each listed scenario to show its id, label, description, tags, trajectory, and
   tick count, so that I understand what it will simulate before launching it.
3. As a user, I want the scenario list to expose only metadata (never configuration or tick
   content), so that scenario definitions stay server-side.
4. As a user, I want the scenario list to be stable and identical across repeated requests, so that
   my client can rely on it.
5. As a user, I want to launch a scenario within a project by its id, so that the server runs it
   without me sending any scenario content.
6. As a user, I want the launch to return the admitted job immediately (202 with a job id), so that
   I can begin tracking it.
7. As a user, I want the launched job to record which scenario (id and label) produced it, so that
   the simulation list and dashboard can display it.
8. As a user, I want the job's tick count to be known immediately at admission (no "awaiting ticks"
   state), so that progress and totals are meaningful from the start.
9. As a user, I want launching an unknown scenario id to fail with a clear not-found error, so that
   typos are caught.
10. As a user, I want launching a scenario in an unknown or unopened project to fail with a clear
    not-found error, so that misconfiguration is caught.
11. As a user, I want to launch the same scenario multiple times (in the same or different
    projects) and get a distinct job each time, so that repeated runs are independent.
12. As a user, I want the server to evaluate the scenario tick by tick in order (one SNR per tick),
    so that I get the complete time series.
13. As a user, I want the launched scenario's results to be identical to the previous config+stream
    path, so that this refactor changes the launch mechanism but not the physics.
14. As a user, I want scenario jobs to enter the same FIFO queue and honor cancellation like any
    other job, so that job lifecycle stays uniform.
15. As a user, I want the launched job's resolved configuration and provenance to reflect the
    scenario's model and parameters, so that the dashboard shows the same run information as before.

## Implementation Decisions

- **Scenario catalog.** A server-owned registry mapping a scenario id to its label, description,
  tags, trajectory, and canonical TOML. The server parses each TOML once at startup into a static
  configuration and ordered tick frames, retaining finiteness and dynamic-node validation. The
  parsed frames are shared and immutable across jobs.
- **Catalog endpoint.** `GET /v1/scenarios` returns the scenario metadata list only; no
  configuration or tick content is ever returned.
- **Launch route.** `POST /v1/projects/{project_id}/scenarios/{scenario_id}/jobs` admits a scenario
  atomically: it resolves the configuration from the parsed TOML, records `scenario_id` and
  `scenario_label` on the job, sets the known `tick_count`, and enqueues immediately. It returns 202
  with the job id. There is no "awaiting ticks" state.
- **Errors.** An unknown scenario id returns a not-found problem (404) with a stable code; an
  unknown or unopened project returns the existing project not-found problem (404).
- **Timeline evaluation.** The per-tick budget loop consumes the in-memory tick frames directly
  instead of reading a job-owned `.ticks` store. The budget math (per-tick SNR) is unchanged, so
  results are identical to the prior path. The job no longer materializes a per-job tick copy.
- **Job record.** The admitted job record gains `scenario_id` and `scenario_label`; `tick_count` is
  set at admission rather than after a stream completes.
- **Transitional coexistence.** The legacy configuration-admission and `/ticks` streaming path
  remains in place during this item; its removal is a later item.

## Testing Decisions

- **Primary seam — the HTTP API.** Test the public contract through the existing HTTP suite pattern
  (real server driven by the controlled fixture): the catalog listing; the launch route (success,
  unknown scenario, unknown project); the admitted job carrying `scenario_id`, `scenario_label`, and
  `tick_count`; and the job running to a succeeded timeline result.
- **Existing seam — timeline evaluation.** `TimelineWorkload`'s evaluation loop is already isolated
  from storage; its input changes from a tick-store reader to in-memory frames. Adapt the existing
  unit tests to feed frames directly and keep asserting the per-tick budget.
- **New seam — catalog parse.** Unit tests for the embedded-TOML parse and validation (finiteness,
  dynamic-node contract, missing or malformed ticks), mirroring the existing scenario-translation
  tests.
- **What makes a good test.** Assert external behavior only — status codes, response shapes, job
  fields, and result parity — never internal storage details.
- **Prior art.** Timeline admission/streaming tests; preset asset tests; the per-tick budget unit
  tests; and the scenario-translation tests.

## Out of Scope

- The CSV result writer and removal of `/result`, `/export`, and `/manifest` (plan item 2).
- Removal of the seven non-timeline admission kinds, `/ticks`, and the preset assets (plan item 3).
- The UI catalog fetch and submit-by-id (plan item 4).
- The CLI shrink to `ui` + server lifecycle (plan item 5).
- The E2E rewrite, docs rewrite, and removal of the 64 MiB peak-RSS guard (plan item 6).

## Further Notes

- **Result parity is a hard requirement**: the scenario-launch path must produce the same per-tick
  SNR values as the current config+stream path, since only the tick source changes, not the budget
  computation.
- Scenarios are small and fixed; parsing them once at startup into memory is acceptable and intended
  (ADR 0001).
