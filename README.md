<picture>
  <source
    media="(prefers-color-scheme: dark)"
    srcset="docs/brand/assets/lockups/aestra-logo-dark.svg"
  >
  <img
    alt="Aestra — Cell Mesh logo"
    src="docs/brand/assets/lockups/aestra-logo-light.svg"
    width="320"
  >
</picture>

# Aestra

**A Rust-based 5G NR system-level simulator for reproducible wireless network experiments.**

[![CI](https://github.com/kharlamenkodev/system-level-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/kharlamenkodev/system-level-simulator/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kharlamenkodev/system-level-simulator)](https://github.com/kharlamenkodev/system-level-simulator/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-1D2329)](#license)

Aestra's current version models one-gNodeB downlink experiments with antenna patterns,
deterministic UMa LOS propagation, link budgets, and bounded PDSCH delivery; downlink-only
operation is a current-version limitation rather than the project's permanent scope. The primary
command is `aestra`, with `sls` retained as a compatibility alias over the same implementation,
Project store, and shared server. The browser UI and macOS tray companion present the same Cell
Mesh identity. See the [brand guide](docs/brand/README.md) and
[prepared GitHub metadata](docs/brand/github-metadata.md). The agreed simulator scope is in the
[local specification](.scratch/initial-sls/spec.md).

Running `aestra` (or `aestra ui`, or the retained `sls` spelling) opens the **Aestra UI** in your
default browser through an automatically discovered or started shared loopback server, served at
`http://localhost:8935` (port configurable): pick a project, launch one of the four bundled
scenarios, follow progress, cancel, and inspect the frozen configuration and provenance. A
succeeded run's result is the job-owned CSV file `.sls/jobs/<job-id>.csv` in the project directory,
read and plotted offline; results are not served over HTTP. Closing a browser tab never stops the
server or its jobs; use `aestra server shutdown` to stop the service explicitly.

The simulator implements the antenna and deterministic UMa LOS link-budget slices and their
operational shell: analytical 3GPP element/array models, orientation, UMa LOS path loss, link
budget, angular and distance sweeps composed inside a time-evolving (slot-aligned) scenario, a
FIFO queue with cooperative cancellation, and project persistence. See the
[local specification](.scratch/initial-sls/spec.md) for scope, the
[web UI specification](.scratch/initial-sls/18-web-ui.md) for the browser interface, and the
[build and run guide](docs/build-and-run.md) for install and usage commands.

## Install

Prebuilt releases support Linux x86_64 and macOS on Apple Silicon. Install or update the latest
release with a one-liner:

```sh
curl -fsSL https://raw.githubusercontent.com/kharlamenkodev/system-level-simulator/main/install.sh | sh
```

The installer verifies the release archive against `sha256sums.txt` before installing anything,
then places executable commands (mode `0755`) and `THIRD_PARTY_LICENSES.md` (mode `0644`) into
`~/.local/bin` (override the prefix with `SLS_INSTALL_DIR`) and adds that directory to your `PATH`.
Releases publishing `aestra-<target>.tar.gz` install both `aestra` (primary) and `sls`
(compatibility alias). The currently published `v0.1.0` release predates the rename and publishes
legacy `sls-<target>.tar.gz` archives: the installer detects those, installs `sls` only, and states
that the build does not yet include `aestra` (branded archives are prepared, not yet published).
Re-running the command updates in place without moving Projects, Results, or runtime configuration.

To build and install from source instead, run `mise run install` (installs `aestra` and `sls` into
`~/.cargo/bin`) or pass a prefix with Cargo directly:

```sh
cargo install --path crates/sls-cli --locked                        # ~/.cargo/bin/aestra and sls
cargo install --path crates/sls-cli --locked --root "$HOME/.local"  # $HOME/.local/bin/aestra and sls
```

See [build and run](docs/build-and-run.md#install) for archive layout and failure behavior.

## Contributing

Read [the contributing rules](CONTRIBUTING.md) before changing this project. Elegant Objects has
priority over Angry Tests and conventional Rust style.

## Server API

See the [implemented HTTP API and lifecycle](docs/api/server-api.md) and its
[OpenAPI contract](docs/api/openapi.yaml). Deferred job/result proposals are linked separately.

## Getting started

Install [mise](https://mise.jdx.dev/installing-mise.html), then run from this directory:

```sh
mise trust
mise install --locked
mise run hooks:install
mise run ci
mise exec -- cargo run -p sls-cli -- --help
```

Mise selects pinned development tools and runs named tasks. Rust itself is managed by rustup, with
its exact version and components declared in `rust-toolchain.toml`. Shell activation is optional:
`mise run` and `mise exec` work without changing your shell configuration.

Install the binaries with `mise run install` (release build of `aestra` and the `sls` compatibility
command; the UI is embedded in both), then `aestra ui` (or `sls ui`) opens the browser interface.

Run `mise run test:smoke` for the quick real-executable readiness checks.
See [smoke testing](docs/smoke-tests.md) for its scope and limits.

Run `mise run ci:help` for all pipeline stages and their pass/fail criteria. Agents must run
`mise run ci` after every code change, including bug fixes and refactoring.

See the [development guide](docs/development.md) for commands, test boundaries, coverage, CI, and
suggested next tools. A native compiler/linker and Git must be installed on the host. On Debian or
Ubuntu, the native build prerequisites are provided by `build-essential`, `pkg-config`, and
`libssl-dev`. Building, installing, and running `aestra` requires no Node.js or Python runtime; Node
is needed only for frontend development and the Playwright browser tests.

## Workspace

| Crate        | Responsibility                                                                                                                                  |
| ------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `sls-core`   | Numerical engine: antenna element/array response, orientation, UMa LOS path loss, link budget                                                   |
| `sls-server` | Shared-server lifecycle, discovery, HTTP API, project registration, and the embedded web root                                                   |
| `sls-cli`    | The `aestra` executable (with the `sls` alias): browser-surface launch (`aestra ui`), server lifecycle (`aestra server shutdown`), help/version |
| `sls-tray`   | macOS menu bar companion: read-only observation of one expected server boot and its native Cell Mesh status menu                                |
| `sls-ui`     | The Aestra UI frontend (React + TypeScript), its committed build, and the compile-time asset embedding                                          |

Packages are private and cannot be published accidentally.

## License

The project is licensed under either the [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE) license, at your option.
