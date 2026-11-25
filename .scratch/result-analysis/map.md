# How should engineers analyze completed SLS jobs?

Label: wayfinder:map

## Destination

Reach a design recommendation for exploring measurements and reproducing plots from completed jobs. Compare browser and offline workflows, including what each requires of an engineer with access to the browser, the job-owned CSV, or both.

## Notes

Use Wayfinder, grilling, and domain-modeling for product decisions. Use research for external evidence. Keep the numerical engine independent of presentation. Distance, SNR, UE, direction, and future MCS illustrate questions an engineer might ask. They do not prescribe plots or new simulator outputs.

Start from the [accepted CSV result decision](../../docs/adr/0002-csv-results-polymorphic-output-seam.md) and [current result header](../../crates/sls-server/tests/http/scenarios.rs). A browser design that serves result data from the simulator would reopen that decision.

## Decisions so far

- [How do cellular simulators identify and pair measurements?](issues/01-pair-measurements.md): one observation is one transmission-time unit (TTI/subframe/slot) for one (link, UE, cell) tuple. Analysts re-associate via a stable per-UE id + a scoped cell/beam id + an explicit direction (a dimension of the metric name/file, never a value) + a shared time axis joined on (identity, time). SLS's wide CSV pre-joins onto (tick, ue_id) but lacks direction, cell/beam id, and documented ue_id scope.
- [How do analysis tools turn recorded results into reproducible plots?](issues/02-reproduce-plots.md): a reproducible, flexible plot is a declarative spec + an immutable data reference, not a PNG. Only the renderer and first query-builder need code. The offline workflow (file → spec → static plot) is the only shape that respects ADR-0002/0003; recommend a declarative selection grammar (Vega-Lite or a thin SLS grammar) + an offline `sls plot` renderer.
- [Which analysis workflow should SLS support first?](issues/03-choose-workflow.md): an offline `sls plot` CLI reads a job CSV, takes a Vega-Lite JSON spec, and renders a static PNG/SVG. The spec references the CSV by immutable id + provenance (never embeds data); a non-Rust renderer runs outside the numerical engine; the browser stays control-only.
- [Which observations can an engineer plot together?](issues/04-compatible-observations.md): a field is a CSV column key (unit stripped, unit kept as axis title); text fields are dimensions (filter/group), numeric fields are measures (axes). Same-row pairing only; equality filters on dimensions + range filters on measures; `NaN` gaps missing values; `color` defaults to `ue_id`.

## Not yet specified

Implementation-level detail beyond this map's destination (a design recommendation): handling very large result CSVs (streaming/downsampling for plotting), and how to communicate unsupported pairings (e.g. mismatched units on a shared axis). These graduate when the recommendation is taken to implementation.

## Out of scope

Implementing a plotter, changing the result API, adding radio models or measurements, and monitoring live jobs.
