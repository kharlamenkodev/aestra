# Offline result plotting

Status: ready-for-agent

Design confirmed: 2026-11-25, via the `result-analysis` wayfinder map (research tickets 01–02 and
grilling tickets 03–04). Test boundaries were explicitly approved during the design interview. This
specification authorizes the described feature; publishing it does not implement the feature.

## Problem Statement

A radio engineer runs a simulation and gets back a completed Job. The engine writes one
self-describing CSV Result per Job to the server's filesystem, read out-of-band; the browser is
control/monitoring only and never shows result data (ADR-0002, ADR-0003). Today there is no
first-party, repeatable way to look at that Result: an engineer must read the CSV by hand or build
their own external tooling to answer questions like "what was SNR against distance for one UE?" —
and, once MCS and uplink arrive, "what was MCS against distance?" The engineer needs a flexible,
reproducible way to select, pair, and draw the measurements of a completed Job.

## Solution

Add an offline `sls plot` command that turns a Job's CSV Result into a static plot, driven by a
declarative **Vega-Lite JSON** spec. The command reads the job-owned CSV from the server's
filesystem (out-of-band), reconstructs a **field catalog** from the self-describing header, binds the
spec's field references and filters to that catalog, and renders the plot to a static PNG or SVG
through a non-Rust renderer invoked outside the numerical engine. The spec references the Result by
immutable Job id + provenance and never embeds data, so a saved spec re-runs against the same
Result. No result data crosses the HTTP boundary; the browser stays control-only.

## User Stories

1. As a radio engineer, I want to plot one numeric field against another (e.g. SNR against horizontal distance), so that I can read a relationship at a glance.
2. As a radio engineer, I want to plot SNR against distance for a single UE, so that I can isolate that link's behavior.
3. As a radio engineer, I want to filter by UE identity, so that a multi-UE Result does not force me to read every UE's curve together.
4. As a radio engineer, I want to restrict a plot to a range of one numeric field, so that I can zoom into a distance or time band.
5. As a radio engineer, I want equality and range filters composed with logical AND, so that I can express "this UE, between these distances" in one plot.
6. As a radio engineer, I want the plot to show one series per UE when the Result has several, so that multi-UE results stay legible.
7. As a radio engineer, I want a plot to be saved as a static PNG or SVG, so that I can share and archive it.
8. As a radio engineer, I want the axes titled with the fields' physical units, so that the plot is interpretable without looking up a schema.
9. As a CLI user, I want one command to produce a plot from a Job and a spec, so that I do not write plotting code by hand.
10. As a CLI user, I want to plot without starting the shared server, so that result inspection does not depend on a running service.
11. As a CLI user, I want a clear error when a spec references a field the Result does not carry, so that a typo does not silently draw a wrong plot.
12. As a CLI user, I want a clear error when a spec applies a filter to a field of the wrong kind, so that a nonsense predicate fails loudly.
13. As an automation user, I want the command to be non-interactive and deterministic, so that it composes into scripts and CI.
14. As a simulation user, I want to re-run a saved spec against the same Job and get the same plot, so that my figures are reproducible.
15. As a simulation user, I want the spec to reference the Result by Job id and provenance rather than embed data, so that the spec stays small and tied to the exact run.
16. As a radio engineer, I want future measurements (MCS, uplink) to plot through the same mechanism without a new tool, so that the mechanism is not limited to the current column vocabulary.
17. As a radio engineer, I want text fields to be treated as filter/group dimensions, never as numeric axes, so that a categorical field is not misplotted.
18. As a radio engineer, I want a missing measurement to render as a gap rather than an interpolated or erroneous point, so that "not observed" is visible as such.
19. As a verification engineer, I want the plotting path to add no plotting or Python dependency to the numerical engine, so that the engine stays presentation-free.
20. As a maintainer, I want the plotter to read the Result out-of-band exactly as the milestone tests already do, so that no new result-serving surface is introduced.

## Implementation Decisions

### A new offline command, outside the engine and server

- The plotting surface is an offline command in the existing single executable, alongside the
  lifecycle commands. It reads a Result from the project store by Job id and never talks to the
  server. The numerical engine gains no plotting, no rendering, and no Python/JS dependency; the
  browser is unchanged and stays control-only.

### Declarative Vega-Lite spec as the plot description

- A plot is described by a Vega-Lite JSON document. Field names are the Result's column keys with
  the `[unit]` suffix stripped; the unit is carried into the axis title. The command validates the
  spec's field references and filters against the field catalog before rendering.
- A friendlier SLS-native authoring grammar is a future convenience that compiles to Vega-Lite; it
  is not a prerequisite for the first-class path.

### Field catalog reconstructed from the self-describing header

- The Result's header is already self-describing: a bare key (`ue_id`, `propagation_branch`) is a
  **dimension** (text, filter/group-only), and a `key [unit]` label (including `[1]`) is a
  **measure** (numeric, plottable on an axis). The plotter reconstructs this field catalog — key,
  unit, and kind — from the header without any change to the Result format. A header that violates
  this convention is rejected loudly, not guessed at.

### Data binding and reproducibility

- The spec's `data` is bound to the Job's CSV by immutable Job id + provenance; the spec never
  embeds rows. Re-running resolves the same CSV, so a saved spec is a reproducible recipe. Whether
  the command rewrites a clean CSV or inlines rows for the renderer is an implementation choice, so
  long as the renderer receives the field-key view (metadata stripped, unit-bearing header mapped
  to keys).

### Selection and pairing semantics

- x and y come from the same `(tick, ue_id)` row; the row is the join. Cross-row or cross-entity
  joins are out of scope.
- Filters are equality on a dimension (`ue_id == 'ue_1'`) and range on a measure
  (`120 <= horizontal_distance_m <= 180`), composable with `&&`.
- A missing measure (empty or `NaN`) renders as a gap, never as an interpolated point or an error.
- When the Result has more than one `ue_id`, the `color`/`detail` channel defaults to `ue_id`, one
  series per UE.

### Renderer

- Rendering is delegated to a non-Rust renderer (`vl-convert`) invoked as a subprocess, producing a
  static PNG or SVG. Interactive HTML is deferred. The renderer is a tool dependency, not part of
  the engine or the server.

## Testing Decisions

### Approved seams

1. **`sls plot` command (process boundary).** Given a Job-owned CSV and a Vega-Lite spec, the
   command writes a valid PNG/SVG; re-running the same CSV and spec reproduces the same output. This
   establishes offline operation (no server), deterministic output, and the reproducible-recipe
   property end-to-end.
2. **Result-schema function (pure library boundary).** A renderer-free function that reads a
   self-describing CSV and returns the field catalog (key, unit, kind) plus a clean data binding,
   and validates a spec's field references and filters against it. Unit tests cover: unit-stripping,
   dimension-vs-measure classification, unknown-field rejection, kind-mismatched filter rejection,
   and `NaN`/empty-cell gap handling. This is where the ticket-04 rules are locked down without a
   renderer.

### What makes a good test

- Test observable behavior — the produced artifact and the validation outcomes — never internal
  renderer details. The result-schema function is tested as a pure, side-effect-free transformation
  with known inputs and outputs.
- Prior art: the existing process/terminal smoke checks in the server tests, the fixture-based
  numerical checks that read the CSV out-of-band, and the pure projection-function seam used by the
  scenario-previews feature.

## Out of Scope

- Changing the Result format or the HTTP result boundary (ADR-0002 preserved; no `/result`-style
  route is reintroduced).
- Serving result data to the browser or rendering charts in the browser.
- Plotting inside the numerical engine or any in-process, foreign-runtime rendering in the engine.
- Interactive plots (HTML / Vega-Embed) for the first release; static PNG/SVG only.
- New simulator measurements or columns (MCS, uplink, direction, cell/beam id) — the plotter works
  on the existing Result vocabulary and gains those for free when the engine adds them.
- Cross-row or cross-entity joins, aggregation windows, and any query language beyond the described
  filter/pair/group semantics.

## Further Notes

The design recommendation this specification encodes was produced by the `result-analysis` wayfinder
map and its four resolved tickets; the map remains the record of how each decision was reached.
Preserved ADRs: server-owned scenarios (0001), CSV results behind a polymorphic output seam (0002),
browser-only interaction (0003), internal ingredient stages (0004), server-derived scenario previews
(0005).

Primary repository context:

- [Domain glossary](../../GLOSSARY.md).
- [Wayfinder map (result-analysis)](map.md).
- [Research: measurement pairing](research/01-pair-measurements.md).
- [Research: reproducible plots](research/02-reproduce-plots.md).
- [Design presentation](../../docs/result-analysis-presentation.html).
- [Canonical plot spec example](../../docs/result-analysis/plot.vl.json).
- [Demo: SNR vs distance (real data)](../../docs/result-analysis/demo.html).
- [Demo: filtering & selection (real data)](../../docs/result-analysis/demo-filter.html).

Publish and track implementation locally using the project's Markdown issue-tracker conventions. If
implementation is divided into tickets, create one numbered issue per ticket; this specification
remains the feature contract rather than a combined ticket file.
