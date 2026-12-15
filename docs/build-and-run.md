# Build and run Aestra

How to build the workspace and run the `aestra` executable. The numerical engine and the loopback server are one Rust workspace; the server is started
or discovered automatically by online CLI commands over the shared Project store.
Bare `aestra` shows help without starting resources.

## Prerequisites

- [mise](https://mise.jdx.dev/installing-mise.html) — pins the development tools and named tasks.
- Git and a native compiler/linker. On Debian/Ubuntu: `build-essential`.
- Rust itself is managed by rustup; the exact toolchain is declared in `rust-toolchain.toml`.

No Node.js or Python runtime is needed to build, install, or run `aestra`. Python is used only by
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
mise exec -- cargo build -p aestra-cli
```

The executable lands at `target/debug/aestra`; `cargo build --release -p aestra-cli` produces
`target/release/aestra`. You can also run it directly with
`mise exec -- cargo run -p aestra-cli -- <args>`; `mise` selects the pinned toolchain without
needing shell activation.

## Installation

### Prebuilt binary

Prebuilt archives are prepared for Linux x86_64 (`x86_64-unknown-linux-gnu`) and macOS on Apple
Silicon (`aarch64-apple-darwin`). Install or update the latest release with a one-liner:

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/aestra/main/install.sh | sh
```

The installer requires `aestra-<target>.tar.gz` containing `aestra` and
`THIRD_PARTY_LICENSES.md`. It installs the executable with mode `0755` and notices with mode
`0644`. Download the archives from the
[Aestra releases](https://github.com/kharlamenkodev/aestra/releases) page or use the installer above.

Before extracting or replacing any file, the installer checks the exact archive entry in
`sha256sums.txt` with `sha256sum` (or `shasum -a 256`). A missing target archive, missing checksum
entry, or checksum mismatch exits nonzero without modifying the prefix or reporting success. Only
after verification does it extract into a private staging directory, check that the promised
executable and notices are present, and install them into `~/.local/bin` (override the prefix with
`AESTRA_INSTALL_DIR`). If that directory is not on `PATH`, the installer appends the export line once
when the user's `.bashrc` or `.zshrc` already exists, and otherwise prints the line for the user to
add manually. Re-running the same command updates Aestra in place without relocating
Projects, Results, or runtime configuration (`$AESTRA_RUNTIME_DIR`, default `~/.local/state/aestra`).

The release workflow builds the Aestra executable and runs `.config/ci/package-release.sh` to stage
`aestra-<target>.tar.gz` and its per-archive `.sha256` file; the publish job then concatenates the
per-archive files into the aggregated `sha256sums.txt`. Uploading those assets happens only when a
tag-triggered release is published. For offline checks,
`AESTRA_RELEASE_API_URL` and `AESTRA_RELEASE_DOWNLOAD_BASE` point the installer at a local release
fixture. Prebuilt archives are attached to each
[release](https://github.com/kharlamenkodev/aestra/releases) when published.

### From source

Install the Aestra executable into Cargo's bin directory (`~/.cargo/bin`, usually on `PATH`) with a
release build:

```sh
mise run install        # == cargo install --path crates/aestra-cli --locked
```

Only `aestra` (`~/.cargo/bin/aestra`) is installed. To install without mise or into a specific
prefix, use Cargo directly:

```sh
cargo install --path crates/aestra-cli --locked                        # ~/.cargo/bin/aestra
cargo install --path crates/aestra-cli --locked --root "$HOME/.local"  # $HOME/.local/bin/aestra
```

The packages are `publish = false`, so `cargo install --path` is the source install route (there
is no crates.io release). Neither install route moves or rewrites existing Projects, Results, or
runtime configuration.
If Cargo reports that an older package already owns `aestra`, use the same explicit
`cargo install --path crates/aestra-cli --locked --force` command (and your chosen `--root`)
to replace that executable. A separately installed legacy `sls` command is left in place.

## Run

All commands share one loopback server per user, discovered or started automatically. The server
owns the four bundled scenarios and stores each project's run records and results under that
project's `.aestra/` directory.

Pass `--project <path>` (accepted before or after the subcommand) to select a Project explicitly;
otherwise the CLI discovers `.aestra/` upward from the working directory.

| Command                                                              | What it does                                                                 |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `aestra`                                                             | Show CLI help without starting the server.                                   |
| `aestra project init`                                                | Initialize `.aestra/` offline in an existing directory (reopens if present). |
| `aestra scenario ls [--json]`                                        | List the four bundled Scenarios from the shared server.                      |
| `aestra run <scenario> [--detach] [--json\|--quiet]`                 | Launch a bundled Scenario as a Job; wait for completion unless `--detach`.   |
| `aestra ps [--state <state>]`                                        | List the Project's Jobs and progress.                                        |
| `aestra inspect <job-id> [--json]`                                   | Show one Job's lifecycle, frozen configuration, and Provenance.              |
| `aestra wait <job-id> [--progress]`                                  | Block until an existing Job reaches a terminal state.                        |
| `aestra stop <job-id>`                                               | Request cooperative cancellation of a queued or running Job.                 |
| `aestra plot <job-id> <spec.json> --format png\|svg --output <path>` | Render the Job's CSV Result offline through a Vega-Lite Plot spec.           |
| `aestra server status [--json]`                                      | Report whether a server is running without starting one.                     |
| `aestra server shutdown`                                             | Stop the shared server explicitly (fails while Jobs are queued/running).     |
| `aestra --help` / `aestra --version`                                 | Usage / version, side-effect free.                                           |

Attached `run` and `wait` exit 0 when the Job succeeds, 2 when it fails, and 3 when it is
cancelled; progress is written to stderr and Job summaries/JSON to stdout. The earlier
TOML-submission `aestra run`/`sls export` commands and the interactive TUI monitor were superseded
by server-owned Scenarios and the Scenario CLI; the current `aestra run <scenario>` admits
only a bundled Catalog Scenario id. There are no `/result`, `/manifest`, or `/export` HTTP routes.

In an interactive terminal, attached `run` and `wait --progress` display a three-line Job panel:
Job id and Scenario label with lifecycle state, a progress bar with completed/total ticks, and
elapsed time since attachment with an estimated remaining time. ETA appears after progress has
been observed; queued Jobs show `ETA waiting`. Failed and cancelled Jobs retain their actual
completed tick count. Redirected stderr keeps the plain `completed / total points` lines, and
`wait` without `--progress` stays silent on stderr.

### Offline Result plotting

`aestra plot` reads `<project>/.aestra/jobs/<job-id>.csv` directly from the filesystem — it never
contacts or starts the shared server. It validates the Vega-Lite Plot spec against the CSV's
unit-bearing header (numeric measures on `x`/`y`, text dimensions for `color`/`detail` grouping and
equality filters, plus range filters on numeric measures), then invokes the external `vl-convert`
binary (`vl2png` or `vl2svg`).
Ordinary simulation needs no plotting dependency; `vl-convert` (pinned in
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

## Breaking storage and configuration change

Projects use `.aestra/` and environment overrides use `AESTRA_*`. The default runtime is
`~/.local/state/aestra`. The previous `.sls/` store, legacy runtime directory, and `SLS_*`
overrides are not fallback inputs. Old files remain untouched; initialization creates a new
Aestra store rather than importing or copying historical Jobs and Results.

## Where the server lives

The server listens on loopback for a single user; clients discover or start it via
`$AESTRA_RUNTIME_DIR` (default `$HOME/.local/state/aestra`). The `/v1/*` routes are the public HTTP API; browser pages are not served. Run records and results
are stored per project under `.aestra/`. Closing the CLI never stops the server or
cancels submitted work — use `aestra server shutdown` for that. See
[server-api.md](api/server-api.md) for the HTTP API and lifecycle.
