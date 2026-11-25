# How do analysis tools turn recorded results into reproducible plots?

Type: research (ticket 02)
Label: wayfinder:research
Status: claimed

## Summary

Across every primary source examined, a reproducible, flexible plot is **not** a PNG. It is a
**specification** — a serializable recipe that names a data source, selects and transforms rows,
pairs two or more columns (encodings), and defines a mark — kept alongside (or pointing at) the
data it reads. The data and the recipe are two distinct artifacts:

- **The data** is the recorded result (a CSV, `.sca`/`.vec`, `.mat`, trace dump). It is the
  single source of truth and is immutable once the run finishes.
- **The recipe** is the saveable, re-runnable artifact: a gnuplot control script (ns-3), a chart
  script + analysis file (OMNeT++), a notebook cell + outputs (Sionna/Jupyter), a MATLAB live
  script, or a Vega-Lite JSON spec (Vega-Altair/Plotly).

The pattern is uniform: **discovery → selection/filter/pair → encode+mark → render → save
(spec + data reference) → re-run**. Metric discovery is free whenever the result format is
self-describing (the SLS CSV header already carries field names and units). Selection (filter by
UE/direction, pair columns) is _declarative_ in the mature tools — it is data, not code. Only two
steps genuinely require code: (a) the first renderer/query-builder, and (b) the render step itself
(the plotting library or a JS runtime). Everything else can be a data file.

For SLS, the cheapest first-class workflow that respects the accepted boundary (ADR-0002: results
are CSV files on the server filesystem, read out-of-band, never served over HTTP; ADR-0003: the
browser is control/monitoring only) is the **offline workflow with a declarative plot spec**:
a small spec file (Vega-Lite JSON or a thin SLS selection grammar compiled to Vega-Lite) that
references a job-owned CSV by its immutable identity and is rendered offline to an HTML/PNG by a
CLI or notebook — with **no result data ever crossing the HTTP boundary**.

---

## 1. Per-simulator findings

### 1.1 ns-3 (discrete-event network simulator)

ns-3 ships a first-class **data-collection framework** whose stated goal is "to marshal data out of
_ns-3_ trace sources into gnuplot plots or text files, without a high degree of output
customization or statistical processing (initially)" ([ns-3 Manual §3.5.2, "Data Collection
Helpers"](https://www.nsnam.org/docs/manual/html/data-collection-helpers.html)).

Two helpers do the work:

- **`GnuplotHelper`** — produces, at the end of a run, **three files**, not one image
  ([ns-3 Manual §3.5.2.2](https://www.nsnam.org/docs/manual/html/data-collection-helpers.html);
  [GnuplotHelper doxygen](https://www.nsnam.org/docs/release/3.39/doxygen/d2/dfe/classns3_1_1_gnuplot_helper.html)):
  1. a space-separated **data file** (`*.dat`),
  2. a **gnuplot control file** (`*.plt`) — the recipe, and
  3. a **shell script** (`*.sh`) to run gnuplot against the control file.
     The manual is explicit that "users can either hand edit the .plt file for further customizations,
     or just run it through gnuplot" — i.e. the recipe is the editable, re-runnable artifact.
- **`FileHelper`** — writes formatted / space- / comma- / tab-separated text files, i.e. a plain
  column store for downstream tools ([ns-3 Manual §3.5.2.3](https://www.nsnam.org/docs/manual/html/data-collection-helpers.html)).

The _selection_ step is `PlotProbe(typeId, path, probeTraceSource, title)` — a config-namespace
path (possibly wildcarded, one series per match) plus which probe output to plot. This is the
"pick a metric" step, and it is declarative in the helper API. The `ConfigurePlot` call fixes
filename, title, axis legends, and terminal (default `png`).

**Where data lives / what must be saved**: data in `*.dat` (or `*.txt`), recipe in `*.plt`+`*.sh`.
To reproduce: keep the `*.plt` (and `*.dat`). Rendering is a separate, repeatable step (`sh *.sh`).

### 1.2 OMNeT++ / Simu5G (IDE plots + external Python/R)

OMNeT++ has the most fully articulated "chart = recipe" model of any simulator examined.

- **Recording**: simulations record _output scalars_ (`.sca`) and _output vectors_ (`.vec`) —
  time-series vectors plus scalar summaries/histograms ([OMNeT++ Simulation Manual ch. 12 "Result
  Recording and Analysis"](https://doc.omnetpp.org/manual/ch-ana-sim)). Result files open with a
  header recording "run ID, the network NED type name, the experiment-measurement-replication
  labels, the values of iteration variables and the repetition counter, the date and time, the host
  name, the process id … random number seeds, configuration options" — explicitly "to increase the
  reproducibility of the results." Iteration variables and (opt-in) module parameters are saved as
  scalars so "throughput vs. load" plots can join results to inputs without external bookkeeping.
- **Analysis**: the _Analysis Tool_ in the IDE "provides a user-friendly interface for selecting
  result files, browsing their contents, selecting desired results, and creating plots." Crucially,
  the manual defines the terminology: **"a _chart_ … is a Python script with associated metadata and
  parameterization that serves as a 'recipe' for producing a _plot_."** The recipe has properties
  (`filter`, `groups`, `series`, confidence level, title) and runs a Python script against Pandas
  DataFrames from `omnetpp.scave.results` ([OMNeT++ Simulation Manual §12.4](https://doc.omnetpp.org/manual/ch-ana-sim)).
- **Save/re-run**: chart scripts are saved inside **analysis files (`.anf`)** and can be run
  _outside_ the IDE via the **`opp_chartool`** CLI; the native plotting widgets are "emulated using
  Matplotlib" in that mode. The same chart scripts are plain Python (NumPy/Pandas/Matplotlib), so
  standalone scripts can reuse the `omnetpp.scave.*` packages.
- **Interop/export**: **`opp_scavetool`** is a CLI to "query", "export", "index" result files,
  exporting to CSV (two flavors), JSON (two flavors), SQLite, or OMNeT++ native
  ([OMNeT++ Manual §12.3.3](https://doc.omnetpp.org/manual/ch-ana-sim)). A Pandas tutorial shows
  `scavetool export -F CSV-R` → Pandas → Matplotlib ([OMNeT++ "Result Analysis with Python"](https://docs.omnetpp.org/tutorials/pandas)).

**Simu5G** is an OMNeT++/INET-based 5G NR model library ([GitHub](https://github.com/Unipisa/Simu5G);
Nardini et al., "Simu5G—An OMNeT++ Library for End-to-End Performance Evaluation of 5G Networks",
IEEE Access 2020, [abstract](https://ui.adsabs.harvard.edu/abs/2020IEEEA...8r1176N/abstract)). It
therefore **inherits OMNeT++'s `.sca`/`.vec` result recording and analysis**; the project keeps
example scalar results as regression baselines in a companion
[Simu5G-statistics](https://github.com/inet-framework/Simu5G-statistics) repository.

**Where data lives / what must be saved**: results in `.sca`/`.vec` files; the recipe is a chart
script + `.anf` analysis file; reproducibility also rests on the run header (seeds, iteration
variables). To re-run a plot: `.anf` + the result files; `opp_chartool` or the IDE reproduces it.

### 1.3 Sionna (Jupyter + matplotlib)

Sionna is a Python library consumed through **Jupyter notebooks**; the notebook _is_ the
reproducible artifact. The RT "Introduction" tutorial
([Sionna RT tutorial](https://nvlabs.github.io/sionna/rt/tutorials/Introduction.html)) is
published as an executable notebook with "Run in Google Colab" and "Download notebook" links —
i.e. the workflow and its plot code are one versioned file.

The flow is: load scene → compute paths → derive arrays (`paths.cir()`, `paths.taps()`,
`paths.cfr()` with `out_type="numpy"`) → plot with `%matplotlib inline` + matplotlib
(`plt.stem`, `plt.plot`). Scene/path visualization is either `scene.preview()` (an interactive
Jupyter-only 3D widget) or `scene.render(...)` / `scene.render_to_file(filename="scene.png", …)`
for static output. A standalone **Sionna RT GUI** exists for scene/path/radio-map visualization
([Sionna RT index](https://nvlabs.github.io/sionna/rt/index.html)).

**Where data lives / what must be saved**: the tensors are in-memory; the notebook file (`.ipynb`)
is the saveable recipe (code + inline outputs). Reproducibility = pin the notebook + Sionna/Mitsuba
versions (the SLS spec already notes Sionna as a reference tool whose version must be pinned).

### 1.4 MATLAB 5G Toolbox (live scripts + generated script)

MATLAB 5G Toolbox exposes two complementary mechanisms:

- **Live scripts** with interactive controls are the primary "native analysis" surface for examples
  (e.g. the ACLR/EVM measurement examples are live scripts with interactive controls —
  [MathWorks video, "Model, Simulate, and Test 5G NR PHY in MATLAB"](https://mathworks.com/videos/5g-model-simulate-design-and-test-5g-systems-with-matlab-1538401305240.html)).
- The **Waveform Generator app** has an **"Export to MATLAB Script"** option that emits a standalone
  `.m` script reproducing the configured waveform at the command line
  ([MathWorks, "5G NR Waveform Generation"](https://mathworks.com/help/5g/gs/5g-nr-waveform-generation.html)).
  Generation is parameterized through the `nrWaveformGenerator` function
  ([MathWorks, "5G NR Downlink Vector Waveform Generation"](https://mathworks.com/help/5g/ug/downlink-carrier-waveform-generation.html)).

So the app builds a parameter set interactively and **exports code**; the script, not a static
figure, is the reproducible artifact.

### 1.5 Vienna 5G / Vienna LTE-A simulators (MATLAB, `.mat` results + plot scripts)

The Vienna simulators are MATLAB-based and keep plotting **inside the MATLAB runtime**, with
results persisted to `.mat`:

- Link-Level documentation: `LTE_sim_main` "generate[s] the output filename and save[s] the results
  in a .mat file"; `LTE_params.show_plots` toggles whether plots are shown during the simulation
  ([Vienna LTE-A Link Level documentation, `ltealinkdoc.pdf`](https://tuwien.at/etit/tc/wp-content/uploads/2022/06/ltealinkdoc.pdf)).
- System-Level (`plotOverSNR`): `scStr.simulation.plotOverSNR = true` selects "plot results over SNR
  instead of pathloss" — a per-run plot-option in the config (Vienna forums,
  [nt.tuwien.ac.at](https://nt.tuwien.ac.at/research/mobile-communications/forums/topic/variation-in-results)).
- 5G Link Level: "Run the main.m script. Plots will be shown as the simulation is finished. All
  results are stored in the `downlinkResults` and `uplinkResults` objects"
  ([Vienna 5G LL user manual, `5gll-usermanual.pdf`](https://tuwien.at/etit/tc/wp-content/uploads/2022/06/5gll-usermanual.pdf)).
- The LTE-A downlink package "comes with numerous examples on how to use the simulator **and plot
  its results as well as files to reproduce published results**"
  ([Vienna LTE-A Downlink System Level Simulator page](https://tuwien.at/etit/tc/en/vienna-simulators/vienna-lte-a-simulators/lte-a-downlink-system-level-simulator)).
- Reproducibility is achieved by _scripts_: "Figure 10 can be reproduced by executing the script
  `Physical_Layer_batch.m` provided in the Vienna LTE Link Level Simulator package" (Mehlführer et
  al., "The Vienna LTE simulators—Enabling reproducibility in wireless communications research,"
  EURASIP JWCN 2011, [article](https://link.springer.com/article/10.1186/1687-6180-2011-29)).

**Where data lives / what must be saved**: results in `.mat` (and in-MATLAB result objects); the
reproducible artifact is the `.m` plot/batch script. Note this is the "simulator-native analysis"
extreme: plotting is coupled to the MATLAB runtime, which is exactly the dependency SLS's spec
excludes from the Rust runtime ("no runtime foreign-language integration").

### 1.6 OpenAirInterface (trace dumps + offline MATLAB/Octave plotting)

OAI is a C real-time stack; it deliberately **does not plot in-process**. It dumps traces and plots
offline:

- The **T-tracer** `csv` tool dumps a single trace to CSV (`./csv -d ../T_messages.txt <TRACE>
  <fields>`, with `-t` timestamps and `-s` separators), gated by `--T_stdout 2`
  ([OAI `common/utils/T/DOC/T/csv.md`](https://github.com/openairinterface/openairinterface5g/blob/develop/common/utils/T/DOC/T/csv.md)).
- `record_db` writes T-tracer events into a ClickHouse database for larger-scale analysis
  ([OAI `record_db.md`](https://github.com/openairinterface/openairinterface5g/blob/develop/common/utils/T/DOC/T/record_db.md)).
- Plots are produced **offline** by a committed MATLAB/Octave script `plot_prs_Ttracer_dumps.m`
  that parses dumped files and prompts for the directory and FFT size
  ([OAI `plot_prs_Ttracer_dumps.m`](https://github.com/openairinterface/openairinterface5g/blob/develop/common/utils/T/tracer/plot_prs_Ttracer_dumps.m);
  [OAI `doc/RUN_NR_PRS.md`](https://github.com/openairinterface/openairinterface5g/blob/develop/doc/RUN_NR_PRS.md)).

**Where data lives / what must be saved**: raw/CSV dumps on disk; plotting is an offline script.
This is the closest analogue to SLS's boundary: the simulator emits files, an out-of-band tool
plots them.

---

## 2. Three workflow shapes compared

| Axis                           | A. Simulator-native analysis                                                                           | B. Browser workflow                                                                    | C. Offline workflow                                                                                    |
| ------------------------------ | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Example                        | Vienna MATLAB plots; OMNeT++ IDE Analysis Tool; ns-3 GnuplotHelper; Sionna `preview()`                 | Vega/Vega-Embed chart served by a web app; Plotly/Dash; (what SLS **cannot** do today) | Sionna notebooks; OAI `plot_*_dumps.m`; OMNeT++ `opp_scavetool`→Pandas/Matplotlib; ns-3 `*.plt`+`*.sh` |
| Data location                  | In-process / result objects (`.mat`, `.sca/.vec`); UI reads the same files directly                    | Result data must cross an HTTP boundary into the browser                               | Files on disk read out-of-band by a local tool                                                         |
| Selection step                 | Config flags or IDE dialog (`filter`, `groups`, `series`)                                              | Server-side or client-side query over an API                                           | Declarative in the tool (grammar/script/notebook)                                                      |
| Reproducible artifact          | Chart script / `.anf` / `.plt` / `.m` batch script                                                     | The spec JSON + data URL; often hidden behind a UI                                     | The spec/script/notebook file + the data file                                                          |
| Requires result data over HTTP | No (data is local to the tool)                                                                         | **Yes**                                                                                | No                                                                                                     |
| Fits SLS today                 | Partially (numerical engine must stay presentation-free; MATLAB-style in-process plotting is excluded) | **No** (contradicts ADR-0002/0003)                                                     | **Yes**                                                                                                |

Key observation: **A and C converge on the same artifact** — a serializable recipe — and differ only
in _where the renderer runs_. The browser workflow (B) is the outlier: it is the only shape whose
reproducibility depends on serving result data over HTTP and on a JS runtime, and it is the only
shape SLS's accepted boundary explicitly forbids.

---

## 3. What makes a plot reproducible _and_ flexible (the generic data-tool view)

### 3.1 Vega / Vega-Lite (declarative grammar, JSON spec)

Vega-Lite is "a high-level grammar for interactive graphics" providing "a concise JSON syntax" that
"describe[s] visualizations as encoding mappings from data to properties of graphical marks"
([Vega-Lite home](https://vega.github.io/vega-lite/), [Vega-Lite docs overview](https://vega.github.io/vega-lite/docs/)).
A spec has four orthogonal parts, which is exactly the "flexible" decomposition SLS needs:

- **`data`** — inline `values` or a URL/format (a CSV file reference),
- **`transform`** — `filter`, `calculate`, `aggregate`, `bin`, `fold`, `pivot`, `lookup`, `window`, …,
- **`mark`** — point/line/bar/…,
- **`encoding`** — `x`, `y`, `color`, `tooltip`, … mapping _fields_ to channels.

A Vega-Lite spec is _data_ (JSON), can be hand-authored, validated against a published schema, and
rendered by a JS runtime via [Vega-Embed](https://github.com/vega/vega-embed). The selection step
(filter by UE, pair columns) is **declarative** — no imperative code. "Metric discovery" is just
the list of field names, which for SLS is the CSV header.

### 3.2 Vega-Altair (Python API that _emits_ Vega-Lite specs)

Altair "provides a Python API for generating **validated** Vega-Lite specifications"; its central
methods are `to_dict()` / `to_json()`, and `Chart.save()` writes the spec to `.json`, `.html`
(CDN or `inline=True` for offline), or PNG/SVG/PDF (via `vl-convert`)
([Altair Internals](https://altair-viz.github.io/user_guide/internals.html),
[Altair "Saving Altair Charts"](https://altair-viz.github.io/user_guide/saving_charts.html)).
The same spec round-trips (`from_json()`/`from_dict()`), and can be embedded in "any web page using
vegaEmbed". This shows the two-layer pattern SLS should copy: **a friendly authoring layer that
serializes to a stable declarative spec** — the authoring layer can be thrown away or swapped; the
spec is the durable artifact.

### 3.3 Plotly

Plotly figures are JSON-serializable objects; `write_html` preserves interactivity, and
`write_image("fig1.png")`/`fig.to_image(format="png")` produce static PNG/SVG/PDF via the Kaleido
engine ([Plotly "Static Image Export in Python"](https://plotly.com/python/static-image-export/)).
Same story: figure object (spec) ↔ static image; the figure spec is the reproducible thing.

### 3.4 gnuplot scripts

A gnuplot plot is driven by a **script file** (the ns-3 `*.plt` control file is a concrete,
first-party example), which is "hand edit[able] … for further customizations" and re-runnable
([ns-3 Manual §3.5.2.2](https://www.nsnam.org/docs/manual/html/data-collection-helpers.html)). The
recipe separates cleanly from the data file (`*.dat`).

### 3.5 Jupyter notebooks

A notebook is a **JSON file** (`nbformat`) whose cells carry code, markdown, and _outputs_; image
outputs are stored inline as base64 `image/png` mime-bundles
([nbformat "The Notebook file format"](https://nbformat.readthedocs.io/en/latest/format_description.html)).
So a notebook is both recipe _and_ rendered artifact in one file, versionable and re-runnable with
the pinned kernel. Its downside versus Vega-Lite/gnuplot is that the recipe is _imperative code_,
not declarative data — selection and encoding are not introspectable without executing the cells.

### 3.6 Synthesized requirements

A flexible, repeatable plot needs four things, and only two require code:

1. **Discovery** — an enumerated, self-describing field list (name + unit + type). _Data, not code._
   SLS already has this in its unit-bearing CSV header.
2. **Selection / transform** — filter rows (`ue_id == "ue_1"`), choose x/y pairs, optional
   aggregate/binning. _Declarative, not code_ (Vega-Lite `transform`+`encoding`, OMNeT++ `filter`,
   ns-3 `PlotProbe` path).
3. **Encode + mark + render** — map fields to x/y/color and render to an image or interactive view.
   _Requires code_ (a renderer: matplotlib, gnuplot, or a Vega JS runtime).
4. **Save + re-run** — persist (a) the spec and (b) a reference to the data (or the data itself),
   plus enough environment/version provenance to re-render. _Spec is data; the first query-builder
   and renderer require code._

The reusable lesson: **separate the spec from the data, and make the spec declarative.** Then the
"flexible" part is free (any two columns), the "reproducible" part is just "keep the spec + the
immutable data", and the only bespoke code is a thin renderer plus an optional friendly authoring
layer.

---

## 4. Implications for the accepted SLS result boundary

**The accepted boundary (ADR-0002, ADR-0003):** one job-owned, self-describing CSV per completed
job on the server filesystem; results are read out-of-band, never served over HTTP; the browser is
control/monitoring only and never shows result data; the numerical engine is independent of
presentation.

### What this rules out and in

- A **browser workflow (B) is off the table** without reopening ADR-0002: it would require serving
  result rows over HTTP into a charting front end — precisely the removed `/result`/`/export`/
  `/manifest` surface. The map note is explicit: "A browser design that serves result data from the
  simulator would reopen that decision."
- The **offline workflow (C) is already half-built**: the CSV is a self-describing file, and the
  spec already anticipates it — the accepted milestone test produces "a static SNR-versus-distance
  PNG … from the exported CSV/JSON by an offline plotting script" and promises "the Rust runtime
  gains no plotting or Python dependency" (spec.md "Evaluation scenario").
- **Simulator-native analysis (A)** is only acceptable in the _OMNeT++/ns-3_ sense (a recipe the
  simulator can emit and re-run), **not** the _Vienna/MATLAB_ sense (in-process plotting requiring
  a foreign runtime). SLS's Rust engine must stay presentation-free.

### What "reproducible and flexible" maps to, given the boundary

- **What must be saved:** a **plot spec** (Vega-Lite JSON, or a thin SLS selection grammar
  serialized to it), plus an **immutable reference to the job-owned CSV** (job id + provenance).
  The spec should _reference_ the data, not embed it, so it re-runs against any job with the same
  column vocabulary — but the spec must also record the data's identity so re-running is
  reproducible, not merely "same shape". A PNG is an _output_, never the saved artifact.
- **Where data must be accessible:** the CSV already is — on the server filesystem, read
  out-of-band. The plot tool only needs a filesystem path, exactly like the milestone E2E test and
  the scenario READMEs read it today. No new serving surface is required.
- **Which steps require code:** only the renderer and the first selection/query-builder. Discovery
  is the CSV header; selection/transform/encoding are declarative fields in the spec; save/re-run
  is writing and reading a JSON file. The grammar does the heavy lifting.

### Cheapest first-class workflow that respects the boundary

A **`sls plot` offline renderer** (or a documented notebook/script) that:

1. reads a job-owned CSV (path or job id) and surfaces its self-describing columns as the metric
   catalog (discovery);
2. takes a declarative spec — `{ data: <csv>, transform: [{filter: "ue_id == 'ue_1'"}],
   mark: "line", encoding: { x: propagation_horizontal_distance_m, y: snr_db } }` — i.e. pick
   metric, filter by UE/direction, pair columns;
3. emits the spec to a **saved file** (`.vl.json`), and renders it to an **offline HTML/PNG**
   (Vega-Lite via vl-convert, or matplotlib/gnuplot);
4. re-runs by feeding the saved spec + the same immutable CSV back through the same step.

Data stays a server-owned CSV; the spec is a new small artifact that lives next to (or beside) the
results; the browser is untouched. This is the minimum that delivers "flexible" (any column pair,
any filter) and "repeatable" (a re-runnable spec + immutable data) without adding a result-serving
HTTP surface or a runtime dependency to the engine.

### What reopening the boundary would imply

Serving result data to a browser would require reversing ADR-0002 and ADR-0003: re-adding a
result-read route (and its export/manifest machinery), giving the server a presentation
responsibility, and deciding authentication/authorization for result reads that the current
loopback, single-user, files-only design has deliberately avoided. None of that is needed for
plotting — the offline path already satisfies every plotting requirement. The recommendation is to
**not** reopen it, and to build the offline spec-renderer instead.
