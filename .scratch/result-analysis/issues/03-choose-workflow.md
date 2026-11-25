# Which analysis workflow should SLS support first?

Type: grilling
Label: wayfinder:grilling
Status: resolved
Assignee: DeepSeek (this session)
Blocked by: 02

## Question

For an engineer with a completed job, where should exploration start, what access can we assume, and what should they be able to save and repeat? Decide which browser and offline interactions deserve first-class support.

## Answer

Five decisions, all agreed with the user (2026-11-25):

1. **First-class surface**: an offline `sls plot` CLI — one command that reads a job CSV, takes a spec, writes a static plot. The browser stays control-only (ADR-0002/0003 untouched).
2. **Plot description language**: **Vega-Lite JSON directly**. Field names are the CSV column names; a friendlier SLS grammar is a later authoring convenience, not a prerequisite.
3. **Save & repeat**: the spec **references the job CSV by immutable id + provenance** and never embeds data. Reproducibility rests on identity, not shape.
4. **Render output**: **static PNG/SVG first**; interactive HTML (Vega-Embed) is a cheap later option.
5. **Renderer runtime**: a non-Rust renderer (e.g. `vl-convert`/Node or matplotlib) is allowed **outside the numerical engine**, preserving the "no plotting/Python dependency in the Rust runtime" rule.

Worked example against a real `move-away` job: see the demo spec [../../docs/result-analysis/plot.vl.json](../../docs/result-analysis/plot.vl.json) and the offline workflow presentation [../../docs/result-analysis-presentation.html](../../docs/result-analysis-presentation.html).
