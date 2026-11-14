# 5G NR System-Level Simulator

Rust workspace for a one-gNodeB, one-UE downlink simulator. The agreed scope is in the
[local specification](.scratch/initial-sls/spec.md).

Running `sls` opens a minimal project monitor through an automatically discovered or started shared
loopback server. Close with `q` plus Enter; use `sls server shutdown` to stop the service explicitly.
The antenna model and numerical job execution are not implemented.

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

Run `mise run test:smoke` for the quick real-executable readiness checks.
See [smoke testing](docs/smoke-tests.md) for its scope and limits.

Run `mise run ci:help` for all pipeline stages and their pass/fail criteria. Agents must run
`mise run ci` after every code change, including bug fixes and refactoring.

See the [development guide](docs/development.md) for commands, test boundaries, coverage, CI, and
suggested next tools. A native compiler/linker and Git must be installed on the host. On Debian or
Ubuntu, the native build prerequisites are provided by `build-essential`, `pkg-config`, and
`libssl-dev`. No Node.js or Python runtime is required by the development tasks.

## Workspace

| Crate        | Responsibility                                                                  |
| ------------ | ------------------------------------------------------------------------------- |
| `sls-core`   | Numerical engine; currently an empty documented library                         |
| `sls-server` | Shared-server lifecycle, discovery, HTTP and boot-local project registration    |
| `sls-cli`    | Project monitor, server lifecycle commands, help/version and argument interface |

Packages are private and cannot be published accidentally. A project distribution license has not
yet been selected.
