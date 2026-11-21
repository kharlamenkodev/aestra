# Spec 02: Server-side CSV results

**Status:** ready-for-agent

**Scope:** Item 2 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0002-csv-results-polymorphic-output-seam.md`.

## Problem Statement

Results are currently served over HTTP: the timeline result streams from a job-owned JSON-Lines
store, and `/result`, `/export` (JSON or CSV), and `/manifest` let clients fetch and render them.
This exposes result content to clients and requires clients to do result work. The user wants
results to live only as a self-describing **CSV file on the server**, written on success through a
polymorphic output seam, so the browser is a control/monitoring surface and downstream processing
reads files out-of-band.

## Solution

On success, the server writes one job-owned CSV result file — provenance and the resolved
configuration as a metadata section, followed by a unit-bearing column header and one row per tick —
through a polymorphic output seam (CSV is the only format now; other formats plug in later). The
`/result`, `/export`, and `/manifest` HTTP endpoints are removed. Consumers read the CSV from the
server's filesystem.

## User Stories

1. As a user, I want a successful simulation to produce one CSV file on the server, so that I can
   process the result out-of-band.
2. As a user, I want the CSV to embed the run's provenance and resolved configuration, so that the
   file is self-describing without a separate manifest.
3. As a user, I want the CSV header to carry each column's unit, so that the numbers are
   interpretable.
4. As a user, I want the CSV rows to be the per-tick results in tick order, so that the time series
   is complete and ordered.
5. As a user, I want the CSV row count to equal the scenario's tick count, so that no tick is
   silently dropped.
6. As a user, I want the CSV's per-tick values to match the committed independent reference, so that
   the numbers are correct.
7. As a user, I want a failed, cancelled, or unfinished job to produce no CSV, so that a terminal
   record never points at an absent or partial table.
8. As a user, I want `/result`, `/export`, and `/manifest` to be gone (404), so that results cannot
   be fetched over HTTP.
9. As a user, I want job list, detail, and cancel to keep working, so that monitoring is unaffected
   by the result change.
10. As a user, I want the result writer to be polymorphic, so that other formats can be added later
    without changing the evaluation.
11. As a user, I want the CSV written one row at a time with bounded memory, so that large scenarios
    stay memory-bounded.
12. As a user, I want the server to retain the CSV across restarts, so that a completed run's result
    survives a reboot of the server.

## Implementation Decisions

- **Polymorphic output seam.** Introduce a result-writing contract (a trait) whose behavior is to
  write one result; the CSV implementation is the only one now, shaped so other formats plug in
  without touching the evaluation.
- **CSV shape.** The CSV is self-describing: a metadata section carrying the run's provenance and
  resolved configuration, then a unit-bearing column header, then one row per evaluated tick.
- **Single artifact.** The CSV replaces the JSON-Lines result store as the single job-owned result
  artifact. The timeline evaluation writes the metadata and header first, then appends one row per
  tick, so memory stays bounded.
- **Lifecycle.** On success the CSV is published under the job's owned storage; a failed, cancelled,
  or unfinished job publishes no CSV, and any partial file is discarded.
- **HTTP reduction.** The `/result`, `/export`, and `/manifest` routes are removed; requests to them
  return `404 route_not_found`. Job list, detail, and cancel are unchanged.
- **Column/unit parity.** The CSV columns and units match the prior export CSV (same flattening and
  unit conventions), so the numbers are identical to what `/export` produced before.

## Testing Decisions

- **Primary seam — the CSV file + HTTP reduction.** Drive the real server through the existing HTTP
  harness: launch, run a scenario to `succeeded`, then read the job's CSV from the project directory
  and assert the metadata section, the unit-bearing header, the row count, and specific per-tick
  values against the committed independent reference; also assert `/result`, `/export`, and
  `/manifest` return 404 while job list/detail/cancel still work.
- **Secondary seam — the polymorphic writer.** Unit tests for the CSV encoding (metadata block,
  header, one row at a time) and for the writer contract being extensible to other formats.
- **What makes a good test.** Assert external behavior — the CSV file contents and the 404s — never
  internal storage details.
- **Prior art.** The deep numeric preset test, the timeline HTTP tests, and the existing result-store
  and export/flatten/CSV tests.

## Out of Scope

- Removing the seven non-timeline admission kinds, `/ticks`, and the preset assets (plan item 3).
- The UI catalog fetch and submit-by-id (plan item 4).
- The CLI shrink to `ui` + server lifecycle (plan item 5).
- The milestone E2E rewrite and docs rewrite (plan item 6).

## Further Notes

- The CSV is the single result artifact; the JSON-Lines result store is superseded, not kept in
  parallel.
- Result parity is a hard requirement: the CSV numbers must match what the removed `/export` path
  produced (same flattening and units), verified against the committed independent reference.
