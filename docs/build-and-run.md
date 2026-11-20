# Build and run SLS

How to build the workspace and run the `sls` executable, including the CLI. The numerical engine,
the loopback server, and the terminal client are one Rust workspace; the server is started or
discovered automatically, so running a client is all you need to do a job.

## Prerequisites

- [mise](https://mise.jdx.dev/installing-mise.html) — pins the development tools and named tasks.
- Git and a native compiler/linker. On Debian/Ubuntu: `build-essential`, `pkg-config`, `libssl-dev`.
- Rust itself is managed by rustup; the exact toolchain is declared in `rust-toolchain.toml`.

No Node.js or Python runtime is needed to build, install, or run `sls` itself: the browser UI is
committed as a built bundle and embedded in the binary at compile time. Node is required only for
frontend development (`ui:*` tasks) and the Playwright browser tests. Python is used only by
offline reference/plotting scripts under `docs/science/reference/` and is never part of `sls`.

## Build

From the repository root:

```sh
mise trust
mise install --locked
mise run hooks:install
mise run ci
```

`mise run ci` is the complete local pipeline (format, type-check, linters, commit-message check, all
test suites, coverage, artifacts). Build just the CLI without the full gate:

```sh
mise exec -- cargo build -p sls-cli
```

The binary lands at `target/debug/sls` (release: `cargo build --release -p sls-cli`). You can also run
it directly with `mise exec -- cargo run -p sls-cli -- <args>`; `mise` selects the pinned toolchain
without needing shell activation.

## Install

Install the `sls` binary into your Cargo bin directory (`~/.cargo/bin`, which is usually on `PATH`)
with a release build:

```sh
mise run install        # == cargo install --path crates/sls-cli --locked
```

The installed command is named `sls`. To install without mise (or to a specific prefix), use Cargo
directly:

```sh
cargo install --path crates/sls-cli --locked            # ~/.cargo/bin/sls
cargo install --path crates/sls-cli --root "$HOME/.local"   # $HOME/.local/bin/sls
```

The packages are `publish = false`, so `cargo install --path` is the intended install route (there is
no crates.io release).

## Run

All commands share one loopback server per user, discovered or started automatically. The project is
selected by the current working directory (its `.sls/` holds run records).

| Command                            | What it does                                                                     |
| ---------------------------------- | -------------------------------------------------------------------------------- |
| `sls`                              | Open the interactive project monitor (TUI).                                      |
| `sls ui`                           | Start (or reuse) the shared server and open the SLS UI in your default browser.  |
| `sls run --config <file>`          | Submit a TOML configuration, wait for the result, print it.                      |
| `sls run --config <file> --detach` | Submit and print only the admitted job UUID.                                     |
| `sls export <job-id>`              | Export a completed job as JSON (default) or `--format csv`, to `--output <dir>`. |
| `sls server shutdown`              | Stop the shared server explicitly (fails if jobs are queued/running).            |
| `sls --help` / `sls --version`     | Usage / version, side-effect free.                                               |

Example — submit a tiny antenna element and wait for the 2 dBi result:

```sh
sls run --config docs/science/reference/link-budget/tiny.toml
```

### SLS UI (browser)

`sls ui` discovers or starts the shared server and opens your default browser at
`http://localhost:8935` (it prints the address too). The same page is reachable any time the
server is running — bookmark the address; it is stable. The server port is configurable: it reads
`server.toml` in the runtime directory (`$HOME/.local/state/sls`, or `$SLS_RUNTIME_DIR`), then the
`SLS_PORT` environment variable, then defaults to `8935`; `port = 0` keeps the ephemeral behavior.
A port that is already taken fails startup with a readable error.

The UI offers:

- a bb-style project picker that browses this machine's directories (recents are remembered and
  auto-reopened);
- a simulation list with state filters, live progress, and cancel;
- two frozen predefined scenarios under "New Simulation": **Move Away** (the committed
  evaluation scenario) and **Perpendicular Crossing** (the boresight-crossing template) —
  parameters are fixed in this version;
- a per-simulation dashboard with timestamps, the frozen resolved configuration and provenance,
  and a Copy Job ID button — export results from the terminal with `sls export <job-id>`;
- a Shutdown button (refused while jobs are active) and a connection banner with Retry.

Closing the tab never stops a running simulation; the server keeps working until
`sls server shutdown` or the UI's shutdown button stops it.

### Monitor keys

Inside `sls` (the TUI), the keys are read one line at a time followed by Enter:

- `q` — close the monitor (the server and submitted jobs keep running).
- `r` — refresh immediately (also auto-refreshes once per second).
- `n` / `p` — next / previous result page for a sweep or timeline.
- `c <job UUID>` — request cancellation of a queued or running job.
- `e <job UUID>` — export that job's result as JSON, CSV, and a manifest into the project directory.

### Workload kinds

The server advertises eight configurable workloads (`kind` in the TOML):

- `antenna.element.evaluate`, `antenna.endpoints.evaluate`, `antenna.array.evaluate`,
  `antenna.array.sweep` — the 3GPP element/array model and angular sweeps.
- `propagation.uma-los.evaluate` — deterministic UMa outdoor LOS path loss.
- `link.uma-los.evaluate`, `link.uma-los.sweep` — the aggregate link budget (received power, noise,
  SNR) and the 35 m–1 km distance sweep.
- `link.uma-los.timeline` — a time-evolving scenario (slot-aligned ticks, streamed in and out).

Runnable reference TOMLs live under `docs/science/reference/`:

- `uma-los/tiny.toml`, `link-budget/tiny.toml`, `distance/tiny.toml` — the scalar LOS/budget/sweep
  references.
- `sweep/tiny.toml` — a three-point angular sweep.
- `scenario/evaluation.toml` — the committed 20 000-tick evaluation scenario.

## Tests

```sh
mise run test:unit
mise run test:integration
mise run test:e2e
mise run test:smoke     # quick real-executable readiness checks
mise run test           # all of the above plus doc tests
```

There are no per-test deadlines. Each crate's test suites run as separate nextest invocations
with a 15-minute budget each; the dedicated smoke run must finish within 5 minutes. The Playwright
UI suites add per-test timeouts (smoke 5 minutes, e2e 15 minutes) with a matching stage-wide
budget. See [development.md](development.md) for the full task list and
[local-pipeline.md](local-pipeline.md) for the gate criteria.

## Where the server lives

The server listens on loopback for a single user; clients discover or start it via
`$SLS_RUNTIME_DIR` (default `$HOME/.local/state/sls`). It also serves the SLS UI at its web root
(`http://localhost:<port>`), with `/v1/*` remaining the public HTTP API. Run records and results
are stored per project under `.sls/`. Closing a monitor, a browser tab, or the CLI never stops the
server or cancels submitted work — use `sls server shutdown` (or the UI's shutdown button) for
that. See [server-api.md](api/server-api.md) for the HTTP API and lifecycle.
