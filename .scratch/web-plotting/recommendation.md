# Design recommendation: result plots in the browser

Status: recommended (one product decision pending the user — see "Decision to confirm").

## Recommendation

Add a **plot results** section to the browser's job list (the "simulations" page), made of
**pre-defined plot-spec cards** ("UE SNR vs distance", etc.). Clicking a card opens a **plot results
settings** tab where the user names the plot (a default name is pre-filled) and chooses which UE
results it includes (several UEs on one plot). The browser authors the _same_ Vega-Lite plot spec the
offline `sls plot` command consumes; the server renders it to a static PNG/SVG through the
already-implemented `vl-convert` path and serves only the image — raw result rows never cross HTTP.

This reuses the accepted `result-analysis` machinery (plot spec + field catalog + renderer, already
in `crates/sls-server/src/plot/`), preserves ADR-0002's raw-data boundary, and follows the ADR-0005
precedent of a bounded, server-derived visual. The plot spec remains the single, durable, re-runnable
artifact; the browser and the CLI are two surfaces over one grammar.

## The user's flow, mapped

1. "User opens project → job" → the job list (`SimulationList`) for a project, where jobs are
   presented as "simulations".
2. "A section with 'plot results' and several pre-defined result cards" → a card per canned plot spec,
   each a saved Vega-Lite recipe over a field pair ("UE SNR vs distance" = `x:
   propagation_horizontal_distance_m`, `y: snr_db`).
3. "Click a card → plot results settings tab opens" → spec authoring: a name field (default
   pre-filled from the card title) and a UE multi-select.
4. "Name for the plot (default name presented)" → the plot's display name is metadata on the saved
   spec; the default is derived from the pre-defined card.
5. "Which UE results the plot includes (several UEs on one plot)" → a multi-select over the Result's
   distinct `ue_id` values, compiled to a membership filter plus `color`/`detail` on `ue_id` (one
   series per UE — already the `result-analysis` default).

## Design tree (grilling)

- **Q1 — Delivery mode.** Serve raw rows (reopens ADR-0002), serve a server-rendered image, or keep
  rendering offline. → **Recommend: server-rendered static image** (Mode B in the research note).
- **Q2 — What a card is.** A pre-defined plot spec, not a hard-coded chart. → **A canned Vega-Lite
  spec** over the Result's field catalog.
- **Q3 — What the settings tab edits.** Name + UE selection. → **Name = spec metadata; UE
  multi-select = membership filter on `ue_id` + color-by-`ue_id`.** This extends the accepted
  filter grammar (equality) with a multi-value membership predicate on dimensions.
- **Q4 — Where the authored spec lives and whether it re-runs.** The spec references the Result by
  immutable job id + provenance and never embeds rows (as `result-analysis` mandates). → **One plot
  grammar shared by browser and CLI; a saved spec re-runs against the same job.**
- **Q5 — Where rendering happens.** Server-side, reusing `crates/sls-server/src/plot/` + the pinned
  `vl-convert` tool (no numerical-engine or new Rust-crate change). → **A thin HTTP route around the
  existing render path.**

## Decision to confirm (the user's call)

The feature requires amending the accepted "browser never shows results" consequence of ADR-0002 and
ADR-0003 to: _the browser may show a bounded, server-derived rendered plot image, but never raw
result rows._ This mirrors the ADR-0005 scenario-preview amendment and is the only way to "see charts
in the browser" without reopening the raw-data boundary. Recommended: accept the amendment and
proceed with the server-rendered image; do not re-add a `/result`-style raw-row route.

Downstream details that graduate once this is confirmed (Not yet specified in the map): the exact
render-route shape, saved-spec storage location, and the bounded distinct-`ue_id` metadata the
settings tab needs to populate its multi-select (server-derived, like `ue_count` and `preview`, never
raw rows).

## Test seams

1. **Server plot-render route (HTTP boundary).** Given a completed job and a valid plot spec, the
   route returns a valid static image; given an unknown field or kind-mismatched filter, a structured
   problem. Assert the response is an image, never raw result rows — the boundary property this
   feature must not break.
2. **Plot-spec authoring/validation (pure function; reuses the field-catalog and bind seams).** The
   browser-authored spec (name + UE multi-select) compiles to the same Vega-Lite + job-id + provenance
   shape the CLI consumes; multi-UE selection maps to the membership filter; unknown fields and
   kind-mismatched filters are rejected loudly.
3. **Cross-surface reproducibility (process boundary).** The same spec rendered through the server
   route and through `sls plot` yields the same plot, proving the spec — not the surface — is the
   source of truth.

## Out of scope

Interactive charts (Vega-Embed), serving raw result rows over HTTP, a query language beyond the
accepted filter/pair/group semantics, new simulator measurements, and any change to the numerical
engine.
