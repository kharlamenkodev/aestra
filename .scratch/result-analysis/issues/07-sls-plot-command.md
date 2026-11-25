# 07: `sls plot` offline command with the vl-convert renderer

**What to build:** A new `sls plot` subcommand in the existing single executable that turns a
Job's CSV Result into a static plot. The command takes the immutable Job id (plus provenance) and a
Vega-Lite spec, reads the job-owned CSV out-of-band from the server's filesystem, runs the
catalog→validate→bind pipeline (tickets 05–06), and renders the plot to a static PNG or SVG through
the non-Rust `vl-convert` renderer invoked as a subprocess. It is offline (no shared server),
non-interactive, and deterministic; it never reads or writes over HTTP.

**Blocked by:** 06 · Validate and bind a Vega-Lite spec against the field catalog

**Status:** ready-for-agent

**Files and symbols:** Add a `Plot` variant to the clap `Commands` enum in `crates/sls-cli/src/lib.rs`
and an `Action::Plot { job: …, spec: … }`; implement execution in a new
`crates/sls-cli/src/plot.rs` (or a server-side module re-exported) that loads the Result by Job id,
calls the pure pipeline, and shells out to `vl-convert`. Add `vl-convert` as a tool dependency
(build/CI), never as an engine or server runtime dependency.

**Acceptance criteria:**

- [ ] `sls plot <job-id> <spec.json> --format png|svg` writes a valid, openable PNG/SVG to the requested path.
- [ ] Re-running the same CSV and spec reproduces the same output (deterministic, reproducible recipe).
- [ ] The command succeeds with no shared server running (offline operation).
- [ ] The spec references the Result by Job id + provenance and never embeds rows; re-running resolves the same CSV.
- [ ] The numerical engine and the server gain no plotting, rendering, or Python/JS dependency; the browser is unchanged.
- [ ] A process-boundary test drives the real command against a fixture Result and asserts the produced artifact (this is the spec's "`sls plot` command" seam).
- [ ] `mise run ci` is green after the final edit; EO and Angry Tests compliance reviewed separately.
