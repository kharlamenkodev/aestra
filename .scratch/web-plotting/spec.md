# Result plots in the browser

Status: ready-for-agent

Design confirmed: 2026-11-26, via the `web-plotting` wayfinder map (research note + design
recommendation). Three test seams were proposed during the design discussion. This specification
authorizes the described feature; publishing it does not implement the feature.

## Problem Statement

A radio engineer runs a simulation and gets back a completed Job whose Result is a self-describing CSV
on the server, read out-of-band. The accepted offline `sls plot` command turns that Result into a
static plot, but there is no first-party way to build and see those charts in the browser: to answer
questions like "what was SNR against distance for one UE?" — or, for a multi-UE run, "several UEs at
once" — the engineer must leave the UI and drive a CLI by hand. The browser, the sole user surface,
cannot show the plot.

## Solution

Add a **plot results** section to the browser's job list (the simulations page). It presents
**pre-defined plot-spec cards** such as "UE SNR vs distance". Clicking a card opens a **plot results
settings** tab where the user gives the plot a name (a default name is pre-filled) and chooses which
UE results the plot includes (several UEs on one plot). The browser authors the _same_ Vega-Lite plot
spec the offline `sls plot` command consumes; the server renders that spec to a static PNG/SVG through
the existing `vl-convert` path and serves only the image. Raw result rows never cross HTTP. This
preserves ADR-0002's raw-data boundary and amends ADR-0003's 'browser never shows results'
consequence to a bounded, server-derived rendered plot, following the ADR-0005 scenario-preview
precedent. One plot grammar, two surfaces.

## User Stories

1. As a radio engineer, I want a plot results section on the job list for a completed job, so that I can build and see charts without leaving the browser.
2. As a radio engineer, I want a set of pre-defined plot cards such as "UE SNR vs distance", so that common questions are one click away.
3. As a radio engineer, I want to click a pre-defined card to open its settings, so that I can inspect and adjust the plot before it renders.
4. As a radio engineer, I want the settings tab to pre-fill a default plot name, so that I do not have to type a name to render a quick chart.
5. As a radio engineer, I want to rename a plot, so that the chart is labeled the way I intend.
6. As a radio engineer, I want to choose which UE results the plot includes, so that I can isolate one link or compare several.
7. As a radio engineer, I want to include several UEs on one plot, so that a multi-UE Result stays legible as one series per UE.
8. As a radio engineer, I want one series per UE to be visually distinguished, so that comparing several UEs is readable at a glance.
9. As a radio engineer, I want the UE multi-select populated with the UEs actually present in the job's Result, so that I cannot select a UE the run did not produce.
10. As a radio engineer, I want the UE selection to default to every UE, so that a fresh plot shows the whole Result.
11. As a radio engineer, I want to see the rendered chart in the browser, so that I can read the relationship without another tool.
12. As a radio engineer, I want the plot axes titled with the fields' physical units, so that the chart is interpretable without looking up a schema.
13. As a simulation user, I want the plot to reference the Result by job id and provenance rather than embed rows, so that the plot stays tied to the exact run.
14. As a simulation user, I want a saved plot to re-run against the same job, so that my figures are reproducible.
15. As a browser user, I want the plot I configure in the browser to be reproducible offline through `sls plot`, so that browser and CLI share one grammar.
16. As a browser user, I want the browser to author the exact Vega-Lite plot spec the offline command consumes, so that nothing is lost between the two surfaces.
17. As a radio engineer, I want future measurements such as MCS or uplink to plot through the same mechanism, so that the mechanism is not limited to today's columns.
18. As a radio engineer, I want text fields treated as filter/group dimensions, never as numeric axes, so that a categorical field is not misplotted.
19. As a radio engineer, I want a missing measurement to render as a gap, so that "not observed" is visible as such.
20. As a radio engineer, I want a clear error when a plot references a field the Result does not carry, so that a typo does not silently draw a wrong plot.
21. As a radio engineer, I want a clear error when a selection is applied to a field of the wrong kind, so that a nonsense selection fails loudly.
22. As a maintainer, I want only a rendered image served to the browser, never raw result rows, so that the ADR-0002 boundary is preserved.
23. As a maintainer, I want the server to render through the existing `vl-convert` path, so that no new rendering subsystem or engine change is introduced.
24. As a maintainer, I want the numerical engine to gain no plotting or rendering responsibility, so that the engine stays presentation-free.
25. As a maintainer, I want a bounded server-derived plot image rather than an unbounded data payload, so that large results do not become large responses.
26. As a verification engineer, I want the browser-rendered plot and the offline `sls plot` plot to agree for the same spec, so that the spec — not the surface — is the source of truth.

## Implementation Decisions

### The browser authors the same plot spec as the offline command

- The settings tab produces a Vega-Lite plot spec: the name is display metadata on the saved spec,
  and the UE selection is a membership filter on the `ue_id` dimension plus `color`/`detail` on
  `ue_id` (one series per UE). This is the same grammar the `sls plot` command consumes — one
  grammar, two surfaces.
- The plot spec references the Result by immutable job id and provenance and never embeds rows,
  exactly as the accepted `result-analysis` feature mandates.

### The server renders a static image; raw rows never cross HTTP

- The server exposes a render operation: given a completed job and a valid plot spec, it renders a
  static PNG or SVG through the existing `vl-convert` subprocess path (already in the plot module)
  and serves the image bytes. No raw result rows cross the HTTP boundary.
- This amends the accepted 'browser never shows results' consequence of ADR-0002/ADR-0003 to 'the
  browser shows a bounded, server-derived rendered plot image, never raw rows', following the
  ADR-0005 scenario-preview precedent. ADR-0002's rule that raw results are never served over HTTP
  is preserved.

### Field catalog and validation are reused

- The render path reconstructs the field catalog from the self-describing header and validates the
  spec's field references and filters before rendering, reusing the existing catalog and bind
  machinery rather than a new query layer.

### UE multi-select

- The settings tab presents a UE multi-select populated from the Result's distinct `ue_id` values,
  served as bounded server-derived metadata (like `ue_count` and the scenario preview), never as
  raw rows.
- The multi-select compiles to a membership filter on the `ue_id` dimension — a small extension of
  the accepted equality filter — plus `color`/`detail` on `ue_id`.

### Pre-defined plot cards and default name

- A card is a pre-defined plot spec: "UE SNR vs distance" maps `x` to horizontal distance and `y` to
  SNR, with `color`/`detail` on `ue_id`. The default plot name is derived from the card and
  pre-filled, so a quick chart needs no naming.

## Testing Decisions

### Approved seams

1. **Server HTTP — plot render route.** Given a completed job and a valid plot spec, the route
   returns a valid static image; given an unknown field or a kind-mismatched filter, it returns a
   structured problem. Assert the response is an image, never raw result rows — the boundary
   property this feature must not break.
2. **Pure function — plot-spec authoring and validation.** The browser-authored spec (name plus UE
   multi-select) compiles to the same Vega-Lite + job-id + provenance shape the CLI consumes;
   multi-UE selection maps to the membership filter; unknown fields and kind-mismatched filters are
   rejected loudly. This reuses the existing field-catalog and bind seams.
3. **Process boundary — cross-surface reproducibility.** The same spec rendered through the server
   route and through `sls plot` yields the same plot, proving the spec — not the surface — is the
   source of truth.

### What makes a good test

- Test observable behavior — the produced image and the validation outcomes — never internal
  renderer details. The authoring/validation function is tested as a pure, side-effect-free
  transformation with known inputs and outputs.
- Prior art: the existing `sls plot` command process-boundary test, the field-catalog and bind
  pure-function seams, the server HTTP tests, and the web Vitest/Playwright tests for the job list
  (SimulationList).

## Out of Scope

- Interactive charts (Vega-Embed) and any JS chart runtime in the browser.
- Serving raw result rows over HTTP, or reintroducing `/result`, `/export`, or `/manifest` routes.
- A query language beyond the accepted filter/pair/group semantics.
- New simulator measurements or columns (MCS, uplink, direction, cell/beam id): the mechanism gains
  those for free when the engine adds them.
- Any change to the numerical engine, the Result CSV format, or the offline `sls plot` command.

## Further Notes

This specification encodes the design recommendation produced by the `web-plotting` wayfinder map.
Preserved ADRs: server-owned scenarios (0001), CSV results behind a polymorphic output seam (0002,
raw data), internal ingredient stages (0004), server-derived scenario previews (0005). Amended:
browser-sole-surface interaction (0003), whose 'browser never shows results' consequence narrows to
'browser shows a bounded, server-derived rendered plot, never raw rows'.

The term "plot spec" is defined in `GLOSSARY.md`. The plot rendering path already lives in the server
crate and is exercised by the offline `sls plot` command.

Primary repository context:

- [Domain glossary](../../GLOSSARY.md).
- [Wayfinder map (web-plotting)](map.md).
- [Research: browser charting vs. the result boundary](research/01-browser-charts-vs-result-boundary.md).
- [Design recommendation](recommendation.md).
- [Offline result plotting](../result-analysis/spec.md).
- [Offline result plotting (development guide)](../../docs/development.md).
- [Server API (current build)](../../docs/api/server-api.md).

Publish and track implementation locally using the project's Markdown issue-tracker conventions. If
implementation is divided into tickets, create one numbered issue per ticket; this specification
remains the feature contract rather than a combined ticket file.
