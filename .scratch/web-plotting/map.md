# How should engineers build and see result plots in the browser?

Label: wayfinder:map

## Destination

Reach a design recommendation for building and viewing charts of completed jobs in the browser UI,
reusing the accepted `sls plot` mechanism (plot spec + field catalog + `vl-convert` renderer) and
deciding how much of the accepted "results never cross HTTP" boundary (ADR-0002, ADR-0003) this
feature requires.

## Notes

Use Wayfinder, grilling, and domain-modeling for product decisions. Use research for external
evidence. Keep the numerical engine independent of presentation. The accepted vocabulary is in
[GLOSSARY.md](../../GLOSSARY.md): a **plot spec** is a saved, re-runnable Vega-Lite JSON recipe that
references a Result by job id + provenance; a **field catalog** enumerates each Result's fields
(key, unit, kind).

Start from the accepted `result-analysis` feature ([spec](../../.scratch/result-analysis/spec.md),
[map](../../.scratch/result-analysis/map.md)) and the ADRs it preserved. The offline `sls plot`
command is implemented; its rendering path already lives in `crates/sls-server/src/plot/` (bind,
catalog, render). The browser is control/monitoring only (ADR-0002, ADR-0003); the scenario-preview
ADR (0005) is the precedent for a bounded, server-derived visual served to the browser without raw
data. Distance, SNR, UE identity, and future MCS illustrate questions an engineer might ask; they do
not prescribe plots or new simulator outputs.

## Decisions so far

- [Browser charting vs. the accepted result boundary](research/01-browser-charts-vs-result-boundary.md):
  three delivery modes — serve raw rows (reopens ADR-0002), serve a server-rendered static image
  (preserves the raw-data boundary, follows ADR-0005), or keep rendering offline. Recommend the
  server-rendered static image.
- [How should a user build and see a chart in the browser?](recommendation.md): a "plot results"
  section on the job list with pre-defined plot-spec cards; a settings tab that edits a plot's name
  (default presented) and UE multi-selection (one series per UE via `ue_id`). One plot grammar shared
  by the browser and the offline command.

## Not yet specified

The ADR amendment itself — whether the accepted "browser never shows results" consequence of
ADR-0002/0003 is amended to permit a bounded, server-derived rendered plot image — is the user's
decision (see recommendation.md, "Decision to confirm"). Everything downstream of it (exact route
shape, saved-spec storage location, distinct-dimension-value metadata, image caching) graduates once
it is confirmed.

## Out of scope

Interactive charts (Vega-Embed), serving raw result rows over HTTP, a query language beyond the
accepted filter/pair/group semantics, new simulator measurements or columns, and any change to the
numerical engine.
