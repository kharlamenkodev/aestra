# Browser charting vs. the accepted result boundary

Question: can a user build and see charts of a completed job in the browser, and if so, what does it
require of the accepted "results never cross HTTP" boundary?

## 1. The accepted boundary (primary sources, this repo)

- ADR-0002 `docs/adr/0002-csv-results-polymorphic-output-seam.md`: "Results are never served over
  HTTP; consumers read the file out-of-band." Consequence: "The browser UI is control/monitoring
  only: it shows run information, never results." The `/result`, `/export`, `/manifest` routes and
  every export button were removed.
- ADR-0003 `docs/adr/0003-browser-sole-surface-cli-lifecycle.md`: the browser is the sole user
  surface; the CLI is reduced to `sls ui` + `sls server shutdown`.
- The `result-analysis` feature spec (`.scratch/result-analysis/spec.md`) made this explicit in its
  Out of Scope: "Serving result data to the browser or rendering charts in the browser." Its research
  note (`research/02-reproduce-plots.md` §4) concluded: "Serving result data to a browser would
  require reversing ADR-0002 and ADR-0003… The recommendation is to not reopen it."

So a browser chart that _reads result rows into a JS runtime_ is the one shape the accepted boundary
forbids. But there is a second, precedent-consistent shape.

## 2. The precedent: a bounded, server-derived visual (ADR-0005)

ADR-0005 `docs/adr/0005-server-derived-scenario-previews.md` already serves a _derived visual_ to the
browser without raw data: the server derives a scenario **preview** (fixed gNodeB + downsampled UE
positions, at most 120 frames) from its own parsed TOML and serves it as a `preview` field on
`GET /v1/scenarios`. The browser renders that bounded geometry as plan-view SVG. Consequence: "The
full TOML and tick stream still never leave the server… the preview is bounded catalog metadata."

This is the exact template for a plot: the server derives a _bounded, rendered image_ from a Result
it already owns, and serves the image — never the rows.

## 3. What already exists (primary sources, this repo's code)

The offline plot mechanism is implemented, and its rendering path lives in the server crate:

- `crates/sls-server/src/plot/catalog.rs` — reconstructs the **field catalog** from the
  self-describing CSV header (key, unit, kind).
- `crates/sls-server/src/plot/bind.rs` — validates and binds a Vega-Lite spec against the catalog.
- `crates/sls-server/src/plot/render.rs` — renders to a static PNG/SVG by invoking the `vl-convert`
  binary as a subprocess ("a tool dependency only, so the numerical engine, the server, and the
  browser stay plotting-free" — `docs/development.md` §"Offline result plotting").

The `sls` binary (`crates/sls-cli`, which depends on `sls-server` as a library) exposes this as
`sls plot <job-id> <spec.json> --format png|svg`. Because the render path already lives in
`sls-server`, a server HTTP route that renders a plot is a thin wrapper over code that exists today,
not a new rendering subsystem.

## 4. The three delivery modes

| Mode               | How the chart reaches the browser                                       | What crosses HTTP   | Boundary impact                                                                                                                  |
| ------------------ | ----------------------------------------------------------------------- | ------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| A. Browser renders | Serve result rows; browser draws via Vega-Embed                         | Raw result rows     | Reopens ADR-0002 (re-adds a `/result`-like surface), plus a JS chart runtime and result-read concerns the loopback design avoids |
| B. Server renders  | Server renders PNG/SVG from the spec via `vl-convert`; serves the image | A static image only | Amends the "browser never shows results" consequence of ADR-0002/0003; raw rows stay server-side; follows ADR-0005               |
| C. Offline only    | Browser only authors/saves the spec; rendering stays in `sls plot`      | Nothing             | No change, but the user never sees a chart in the browser                                                                        |

Mode B is the sweet spot: it delivers "see charts in the web UI" while keeping the strongest part of
the boundary (raw result rows never leave the server), reuses the already-implemented render path,
and follows the ADR-0005 precedent. It still requires amending the ADR-0002 consequence "browser…
never results" to "browser shows bounded, server-derived rendered plots, never raw rows".

## 5. External primary sources (browser charting vs. static export)

- **Vega-Lite** (`https://vega.github.io/vega-lite/`) is the declarative grammar the plot spec
  already uses; a single spec describes `data`, `transform`, `mark`, and `encoding`.
- **Vega-Embed** (`https://github.com/vega/vega-embed`) renders a Vega-Lite spec in the browser from
  data it receives — this is Mode A's renderer, and it is what requires rows to cross HTTP.
- **vl-convert** (`https://github.com/vega/vl-convert`) converts a Vega-Lite spec to a static PNG/SVG
  without a browser or JS runtime — this is Mode B's renderer and is already pinned as a mise tool.
  The same spec that Mode B renders server-side can be rendered by the offline `sls plot` command,
  which is what makes "one grammar, two surfaces" hold.

## 6. Conclusion

A browser plot is achievable without reopening ADR-0002's raw-data boundary: render server-side from
the existing plot machinery and serve only the image. The cost is amending ADR-0002/0003's
"browser never shows results" consequence to allow a bounded, server-derived rendered plot — a change
that ADR-0005 has already made in kind for scenario previews. Whether to accept that amendment is the
single product decision this feature turns on.
