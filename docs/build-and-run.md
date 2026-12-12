# Build and run SLS

How to build the workspace and run the `sls` executable. The numerical engine and the loopback
server are one Rust workspace; the server is started or discovered automatically, and the browser
UI served at its web root is the only interactive user surface.

## Prerequisites

- [mise](https://mise.jdx.dev/installing-mise.html) — pins the development tools and named tasks.
- Git and a native compiler/linker. On Debian/Ubuntu: `build-essential`, `pkg-config`, `libssl-dev`.
- Rust itself is managed by rustup; the exact toolchain is declared in `rust-toolchain.toml`.

No Node.js or Python runtime is needed to build, install, or run `sls` itself: the browser UI is
committed as a built bundle and embedded in the binary at compile time. Node is required only for
frontend development (`ui:*` tasks) and the Playwright browser tests. Python is used only by
offline reference/plotting scripts under `docs/science/reference/` and `docs/examples/` and is
never part of `sls`.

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

### Prebuilt binary (recommended)

Install or update the latest release with a one-liner (Linux x86_64, and macOS on Apple Silicon):

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
```

The installer downloads a prebuilt `sls` binary and its third-party license notices into
`~/.local/bin` (override the prefix with `SLS_INSTALL_DIR`) and adds that directory to your `PATH`.
Re-running the same command updates to the latest release. Prebuilt archives, checksums, and
third-party license notices are published as assets of each
[release](https://github.com/kharlamenkodev/system-level-simulator/releases).

### From source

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

The packages are `publish = false`, so `cargo install --path` is the source install route (there
is no crates.io release).

## Run

All commands share one loopback server per user, discovered or started automatically. The server
owns the four bundled scenarios and stores each project's run records and results under that
project's `.sls/` directory.

| Command                        | What it does                                                                    |
| ------------------------------ | ------------------------------------------------------------------------------- |
| `sls`                          | Open the SLS UI in your default browser (same as `sls ui`).                     |
| `sls ui`                       | Start (or reuse) the shared server and open the SLS UI in your default browser. |
| `sls server shutdown`          | Stop the shared server explicitly (fails while jobs are queued/running).        |
| `sls --help` / `sls --version` | Usage / version, side-effect free.                                              |

### Menu bar companion (macOS)

On macOS, starting the shared server in a graphical desktop session also shows an SLS icon in the
menu bar automatically — no separate command to run. Clicking it opens a compact menu with the SLS
logo, a green `Running` indicator once the server is verified ready, and the running server's
version. Several clients share one server and one icon; the icon disappears when the server stops.
The companion is optional: if it cannot start, the server keeps working and the cause is logged.

The companion is part of the single `sls` executable: the C3 menu bar artwork and menu symbol are
embedded in the binary at compile time (`include_bytes!`), and the companion is launched from the
running executable's own path. An installed copy (`mise run install`, or `cargo install --path
crates/sls-cli --locked`) therefore shows the menu from any working directory, with no
checkout-relative resources, asset directory, or home-cache lookup. Stopping and quickly restarting
the server hands the single companion lease to the replacement boot — you never get two icons or a
stale boot's menu.

Headless sessions (SSH without a window server, CI runners, Linux) start and use the server exactly
as before; no desktop UI is initialized there. The native code is written and checked against the
macOS SDK (CI compiles and lints it for `aarch64-apple-darwin`). No minimum supported macOS
version is established yet — that baseline stays **provisional** until the manual native acceptance
run on a real desktop Mac records one; none is invented here. Actual menu interaction, appearance,
and accessibility acceptance is the manual procedure recorded in
`.scratch/tray-icon/verification/macos-menu.md` and remains **pending**.

The retired `sls run`, `sls export` and monitor subcommands no longer exist; everything runs
through the browser UI and the public HTTP API it uses.

### SLS UI (browser)

`sls ui` discovers or starts the shared server and opens your default browser at
`http://localhost:8935` (it prints the address too). The same page is reachable any time the
server is running — bookmark the address; it is stable. The server port is configurable: it reads
the `SLS_PORT` environment variable, then `server.toml` in the runtime directory
(`$HOME/.local/state/sls`, or `$SLS_RUNTIME_DIR`), then defaults to `8935`; `port = 0` keeps
ephemeral binding. A port that is already taken fails startup with a readable error.

The UI offers:

- a project picker that browses this machine's directories (recents are remembered and
  auto-reopened);
- a simulation list with state filters, live progress, and cancel;
- the four bundled server-owned scenarios under "New Simulation": **Move Away** (the committed
  20 000-tick evaluation scenario), **Perpendicular Crossing** (the 30 000-tick
  boresight-crossing template), **Two UEs** (20 000 ticks, one moving and one stationary UE,
  40 000 independent observations) and **Throughput Falloff** (20 000 ticks, one UE moving
  away while the downlink goodput falls from 6.1 Mbps to zero) — parameters are fixed in this
  version;
- a per-simulation dashboard with timestamps, the frozen resolved configuration and provenance,
  and a Copy Job ID button;
- a Shutdown button (refused while jobs are active) and a connection banner with Retry.

A succeeded run's result is the job-owned CSV file `.sls/jobs/<job-id>.csv` in the project
directory — self-describing, one row per (tick, ue_id) observation with the ue_id identity
column — which you read and plot offline; see
[the evaluation scenario README](science/reference/scenario/README.md) for a worked end-to-end
example. Results are not served over HTTP.

Closing the tab never stops a running simulation; the server keeps working until
`sls server shutdown` or the UI's shutdown button stops it.

## Tests

```sh
mise run test:unit
mise run test:integration
mise run test:e2e
mise run test:smoke     # quick real-executable readiness checks
```

There are no per-test deadlines or stage-wide time budgets; tests run to completion. See
[development.md](development.md) for the full task list.

## Where the server lives

The server listens on loopback for a single user; clients discover or start it via
`$SLS_RUNTIME_DIR` (default `$HOME/.local/state/sls`). It also serves the SLS UI at its web root
(`http://localhost:<port>`), with `/v1/*` remaining the public HTTP API. Run records and results
are stored per project under `.sls/`. Closing a browser tab or the CLI never stops the server or
cancels submitted work — use `sls server shutdown` (or the UI's shutdown button) for that. See
[server-api.md](api/server-api.md) for the HTTP API and lifecycle.
