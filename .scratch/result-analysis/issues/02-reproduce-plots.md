# How do analysis tools turn recorded results into reproducible plots?

Type: research
Label: wayfinder:research
Status: resolved
Assignee: DeepSeek (workflow research)

## Question

Trace a real workflow from metric discovery and selection to a saved, repeatable plot. Compare simulator-native analysis with a browser workflow and an offline workflow using primary sources. Identify what must be saved, where the data must be accessible, and which steps require code. Assess the implications for the accepted SLS result boundary.

## Answer

A reproducible, flexible plot is a **spec** (a serializable recipe — gnuplot `.plt`, OMNeT++ chart script + `.anf`, Sionna/MATLAB notebook/script, or a Vega-Lite JSON), not a PNG. Data and recipe are two distinct artifacts; only **two** steps require code — the first renderer/query-builder and the render step — while discovery (SLS's self-describing unit-bearing header) and selection/filter/pair (declarative) are data, not code.

The **offline workflow** (file → spec → static plot) is the only shape that respects ADR-0002/0003; a browser workflow would require serving result rows over HTTP (the removed surface), and simulator-native in-process plotting implies a foreign runtime the spec forbids. Vega-Lite's `data` / `transform` / `mark` / `encoding` maps 1:1 onto "pick metric, filter by UE/direction, pair columns, choose mark."

Recommendation: a declarative plot spec (Vega-Lite JSON, or a thin SLS selection grammar compiled to it) that references the job-owned CSV by immutable job id + provenance (never embedding data), rendered offline by a `sls plot` command to HTML/PNG. The CSV stays the single source of truth; the spec is a new small artifact; no HTTP result route is added.

Full cited findings: [research/02-reproduce-plots.md](research/02-reproduce-plots.md)
