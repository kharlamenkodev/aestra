# Build and run Aestra

How to build the workspace and run the `aestra` executable (with the retained `sls` compatibility
alias). The numerical engine and the loopback server are one Rust workspace; the server is started
or discovered automatically, and both the CLI and the browser UI served at its web root are
first-class frontends over the same shared server and Project store.

## Prerequisites

- [mise](https://mise.jdx.dev/installing-mise.html) — pins the development tools and named tasks.
- Git and a native compiler/linker. On Debian/Ubuntu: `build-essential`.
- Rust itself is managed by rustup; the exact toolchain is declared in `rust-toolchain.toml`.

No Node.js or Python runtime is needed to build, install, or run `aestra` itself: the browser UI is
committed as a built bundle and embedded in the binary at compile time. Node is required only for
frontend development (`ui:*` tasks) and the Playwright browser tests. Python is used only by
offline reference/plotting scripts under `docs/science/reference/` and `docs/examples/` and is
never part of `aestra`.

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

Both binaries land at `target/debug/aestra` (primary) and `target/debug/sls` (compatibility alias);
`cargo build --release -p sls-cli` produces `target/release/aestra` and `target/release/sls`. Both
entry points run the same command implementation over the same runtime and Project store. You can
also run the primary binary directly with `mise exec -- cargo run -p sls-cli -- <args>`; `mise`
selects the pinned toolchain without needing shell activation.

## Install

### Prebuilt binary (recommended)

Prebuilt archives are prepared for Linux x86_64 (`x86_64-unknown-linux-gnu`) and macOS on Apple
Silicon (`aarch64-apple-darwin`); no other operating system or architecture is supported. Install
or update the latest release with a one-liner:

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
```

The installer reads the release metadata and selects the archive published for the host target:

- **Aestra releases** publish `aestra-<target>.tar.gz` containing `aestra`, `sls`, and
  `THIRD_PARTY_LICENSES.md`. The installer places both commands in the prefix with mode `0755`
  and the notices with mode `0644`.
- **Legacy releases** (including the currently published `v0.1.0`) publish only
  `sls-<target>.tar.gz`. The installer detects that asset, installs `sls` and the notices, and
  states that this build does not include `aestra`; it does not assume an unpublished branded
  archive exists. Re-running the installer after an Aestra release is published adds `aestra`
  alongside the updated `sls` command.

Before extracting or replacing any file, the installer checks the exact archive entry in
`sha256sums.txt` with `sha256sum` (or `shasum -a 256`). A missing target archive, missing checksum
entry, or checksum mismatch exits nonzero without modifying the prefix or reporting success. Only
after verification does it extract into a private staging directory, check that the promised
executables and notices are present, and install them into `~/.local/bin` (override the prefix with
`SLS_INSTALL_DIR`). If that directory is not on `PATH`, the installer appends the export line once
when the user's `.bashrc` or `.zshrc` already exists, and otherwise prints the line for the user to
add manually. Re-running the same command updates the commands in place without relocating
Projects, Results, or runtime configuration (`$SLS_RUNTIME_DIR`, default `~/.local/state/sls`).

The release workflow builds both binaries and runs `.config/ci/package-release.sh` to stage
`aestra-<target>.tar.gz` and its per-archive `.sha256` file; the publish job then concatenates the
per-archive files into the aggregated `sha256sums.txt`. Uploading those assets happens only when a
tag-triggered release is published. For offline checks,
`SLS_RELEASE_API_URL` and `SLS_RELEASE_DOWNLOAD_BASE` point the installer at a local release
fixture. Prebuilt archives are attached to each
[release](https://github.com/kharlamenkodev/system-level-simulator/releases) when published.

### From source

Install both executables into Cargo's bin directory (`~/.cargo/bin`, usually on `PATH`) with a
release build:

```sh
mise run install        # == cargo install --path crates/sls-cli --locked
```

The primary command is `aestra` (`~/.cargo/bin/aestra`), and `sls` (`~/.cargo/bin/sls`) is
installed alongside it as a compatibility alias. To install without mise or into a specific
prefix, use Cargo directly:

```sh
cargo install --path crates/sls-cli --locked                        # ~/.cargo/bin/aestra and sls
cargo install --path crates/sls-cli --locked --root "$HOME/.local"  # $HOME/.local/bin/aestra and sls
```

The packages are `publish = false`, so `cargo install --path` is the source install route (there
is no crates.io release). Neither install route moves or rewrites existing Projects, Results, or
runtime configuration.

## Run

All commands share one loopback server per user, discovered or started automatically. The server
owns the four bundled scenarios and stores each project's run records and results under that
project's `.sls/` directory.

Both `aestra` and the legacy spelling `sls` accept the same commands; `aestra` is shown below.
Pass `--project <path>` (accepted before or after the subcommand) to select a Project explicitly;
otherwise the CLI discovers `.sls/` upward from the working directory.

| Command                                                              | What it does                                                                       |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| `aestra` / `aestra ui`                                               | Start (or reuse) the shared server and open the Aestra UI in your default browser. |
| `aestra project init`                                                | Initialize `.sls/` offline in an existing directory (reopens if present).          |
| `aestra scenario ls [--json]`                                        | List the four bundled Scenarios from the shared server.                            |
| `aestra run <scenario> [--detach] [--json\|--quiet]`                 | Launch a bundled Scenario as a Job; wait for completion unless `--detach`.         |
| `aestra ps [--state <state>]`                                        | List the Project's Jobs and progress.                                              |
| `aestra inspect <job-id> [--json]`                                   | Show one Job's lifecycle, frozen configuration, and Provenance.                    |
| `aestra wait <job-id> [--progress]`                                  | Block until an existing Job reaches a terminal state.                              |
| `aestra stop <job-id>`                                               | Request cooperative cancellation of a queued or running Job.                       |
| `aestra plot <job-id> <spec.json> --format png\|svg --output <path>` | Render the Job's CSV Result offline through a Vega-Lite Plot spec.                 |
| `aestra server status [--json]`                                      | Report whether a server is running without starting one.                           |
| `aestra server shutdown`                                             | Stop the shared server explicitly (fails while Jobs are queued/running).           |
| `aestra --help` / `aestra --version`                                 | Usage / version, side-effect free.                                                 |

Attached `run` and `wait` exit 0 when the Job succeeds, 2 when it fails, and 3 when it is
cancelled; progress is written to stderr and Job summaries/JSON to stdout. The earlier
TOML-submission `sls run`/`sls export` commands and the interactive TUI monitor were superseded
by server-owned Scenarios and the browser dashboard; the current `aestra run <scenario>` admits
only a bundled Catalog Scenario id. There are no `/result`, `/manifest`, or `/export` HTTP routes.

### Menu bar companion (macOS)

On macOS, starting the shared server in a graphical desktop session also shows the Aestra Cell Mesh
icon in the menu bar automatically — no separate command to run. Clicking it opens a compact menu
with the Cell Mesh symbol, the `Aestra server` title, a green `Running` indicator once the server is
verified ready, and the running server's version. Several clients share one server and one icon; the
icon disappears when the server stops. The companion is optional: if it cannot start, the server
keeps working and the cause is logged.

The companion is embedded in each installed executable (`aestra` and `sls`): the Cell Mesh menu bar
template and menu symbol are embedded in the binary at compile time (`include_bytes!`), and the companion is
launched from the running executable's own path. An installed copy (`mise run install`, or `cargo install --path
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

### Aestra UI (browser)

`aestra ui` (or `sls ui`) discovers or starts the shared server and opens your default browser at
`http://localhost:8935` (it prints the address too). The same page is reachable any time the
server is running — bookmark the address; it is stable. The server port is configurable: it reads
the `SLS_PORT` environment variable, then `server.toml` in the runtime directory
(`$HOME/.local/state/sls`, or `$SLS_RUNTIME_DIR`), then defaults to `8935`; `port = 0` keeps
ephemeral binding. A port that is already taken fails startup with a readable error.

The UI offers:

- a project picker that browses this machine's directories (recents are remembered and
  auto-reopened);
- a Job list with state filters, live progress, and cancel;
- the four bundled server-owned scenarios under **New Job**: **Move Away** (the committed
  20 000-tick evaluation scenario), **Perpendicular Crossing** (the 30 000-tick
  boresight-crossing template), **Two UEs** (20 000 ticks, one moving and one stationary UE,
  40 000 independent observations) and **Throughput Falloff** (20 000 ticks, one UE moving
  away while the downlink goodput falls from 6.1 Mbps to zero) — parameters are fixed in this
  version;
- a per-Job dashboard with timestamps, the frozen resolved configuration and provenance,
  and a Copy Job ID button;
- a Shutdown button (refused while jobs are active) and a connection banner with Retry.

A succeeded run's result is the job-owned CSV file `.sls/jobs/<job-id>.csv` in the project
directory — self-describing, one row per (tick, ue_id) observation with the ue_id identity
column — which you read and plot offline; see
[the first-Job example](examples/first-job/README.md) for an executed walkthrough with real
Result plots and Provenance. Results are not served over HTTP, and the browser does not plot or
download Result CSVs.

Closing the tab never stops a running simulation; the server keeps working until
`aestra server shutdown` or the UI's shutdown button stops it.

### Offline Result plotting

`aestra plot` reads `<project>/.sls/jobs/<job-id>.csv` directly from the filesystem — it never
contacts or starts the shared server. It validates the Vega-Lite Plot spec against the CSV's
unit-bearing header (numeric measures on `x`/`y`, text dimensions for `color`/`detail` grouping and
equality filters, plus range filters on numeric measures), then invokes the external `vl-convert`
binary (`vl2png` or `vl2svg`).
Ordinary simulation and the browser UI need no plotting dependency; `vl-convert` (pinned in
`mise.toml` and installed by `mise install --locked`) is an optional tool dependency used only for
offline plot rendering.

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
`$SLS_RUNTIME_DIR` (default `$HOME/.local/state/sls`). It also serves the Aestra UI at its web root
(`http://localhost:<port>`), with `/v1/*` remaining the public HTTP API. Run records and results
are stored per project under `.sls/`. Closing a browser tab or the CLI never stops the server or
cancels submitted work — use `aestra server shutdown` (or the UI's shutdown button) for that. See
[server-api.md](api/server-api.md) for the HTTP API and lifecycle.
