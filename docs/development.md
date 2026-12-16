# Development workflow

Follow [CONTRIBUTING.md](../CONTRIBUTING.md) and its linked object-design and testing standards.
The tools described here support that policy; they do not replace its review requirements.

## Why mise first

Mise manages development-tool versions and named tasks. It does not replace Cargo, rustup, or an OS
package manager, and it does not isolate the host as a container would. It lets local work and CI use
the same tools and commands without introducing a container build before we need one.

A devcontainer can be added later when native libraries, OS packages, or editor onboarding justify
it; it should call the same mise tasks. We currently validate Linux locally and define Linux/macOS
test jobs in CI. Windows support has not been verified. Linux process smoke fixtures use PID file descriptors
(kernel 5.3 or newer) to bind forced cleanup to the spawned server and avoid PID-reuse races.

## Toolchain and lockfiles

- `rust-toolchain.toml` is the single source of truth for the exact Rust compiler and components.
  The initial pin is 1.94.0, matching the compiler already available when this workspace was created.
- The workspace uses Rust edition 2024, resolver 3, inherited lints, and private packages.
- `Cargo.lock` pins application and test dependencies. Keep it committed.
- `mise.toml` pins the auxiliary tools; `mise.lock` records resolved downloads and checksums where
  supported. Keep both committed. Rust's pin remains in the rustup toolchain file.
- dprint's WebAssembly formatter plugins are pinned by release URL and checksum in its configuration.
- CI actions are pinned to immutable commits, with their release versions in comments.
- Upgrade pins intentionally, regenerate the appropriate lockfile, and run the checks before committing.

## Commands

| Command                     | Purpose                                                    |
| --------------------------- | ---------------------------------------------------------- |
| `mise run fmt`              | Format Rust, TOML, Markdown, JSON, YAML, and shell         |
| `mise run fmt:check`        | Check formatting without rewriting files                   |
| `mise run check`            | Check every crate/target                                   |
| `mise run clippy`           | Rust linting with warnings treated as errors               |
| `mise run test:unit`        | Unit tests inside libraries and binaries                   |
| `mise run test:integration` | Public-interface integration tests                         |
| `mise run test:e2e`         | Real executable smoke tests                                |
| `mise run test:doc`         | Rust documentation tests                                   |
| `mise run test`             | All tests, including documentation tests                   |
| `mise run coverage`         | HTML, LCOV, Cobertura, and terminal coverage               |
| `mise run deny`             | Dependency advisories, allowed licenses, and source checks |
| `mise run machete`          | Unused direct dependency checks                            |
| `mise run lint:workflows`   | GitHub Actions syntax and expression checks                |
| `mise run lint:spelling`    | Source and documentation typo checks                       |
| `mise run docs`             | Build public Rust documentation; warnings are errors       |
| `mise run ci`               | Complete mandatory local pipeline, including coverage      |

Rust uses rustfmt; TOML uses Taplo; Markdown/JSON/YAML use dprint; shell uses shfmt and ShellCheck.
EditorConfig supplies basic editor
conventions. Cargo-deny uses RustSec for advisories and an explicit dependency-license allowlist.
That allowlist is a project dependency policy, not a selection of our own distribution license.

## Git hooks

Every commit follows the [Conventional Commits policy](../CONTRIBUTING.md#commit-messages).
Run `mise run hooks:install` once per clone. The executable hook lives in `.githooks/commit-msg` and
uses the project-pinned Rust-native Cocogitto validator through mise. Mise must be on the PATH used
by the terminal or Git GUI. Validation does not require a Rust build or a network connection after
the tools have been installed. Hook tests create independent temporary Git repositories and check
actual commit acceptance/rejection without writing commits to this project's history.

## Releases

Releases are cut with Cocogitto: `mise exec -- cog bump --auto` reads the conventional commits since
the last tag, writes `CHANGELOG.md`, and creates the version commit and tag. It does not bump the
Rust versions, so bump the workspace `version` in `Cargo.toml` and the two inter-crate dependency
pins (`aestra-server` → `aestra-core`, `aestra-cli` → `aestra-server`) by hand, then run `cargo
check` to refresh `Cargo.lock`. The generated `CHANGELOG.md` is not dprint-clean, so run `mise run
fmt` before amending the release commit; otherwise the `dprint check` stage of `mise run ci` fails.
Finish by pushing the branch and the tag.

## Complete local pipeline

`mise run ci` is the required final local check after code changes, including fixes and refactoring.
It includes preflight, formatting, type-checking, all linters, commit-message validation, separate
smoke/unit/integration/E2E/doctest stages, coverage, and artifact verification. The stage list is
defined in `.config/ci/pipeline.sh`. Individual commands below are useful during development but do
not replace the final complete gate.

## Smoke tests

Run `mise run test:smoke` to launch the real executable through the bounded readiness suite.
This gate is also required by `mise run ci`. Nextest imposes no per-test or run-level time budget;
process fixtures bound their readiness and cleanup operations. The task writes a separate JUnit
report and complements the detailed unit/integration/E2E suites.
See [the smoke-test contract](smoke-tests.md) for current checks and future service/job readiness paths.

## Testing boundaries

Current suites exercise these boundaries:

- Core public reference fixtures independently validate antenna patterns, orientation, propagation,
  geometry, link budgets, and PDSCH delivery.
- Unit tests cover object contracts, CLI selection, service discovery, storage, and Result binding.
- Integration tests cover the public HTTP API, Project registration, Catalog/Scenario admission,
  execution, cancellation, persistence, recovery, and failure responses using owned local servers.
- End-to-end tests launch actual CLI/server workflows in isolated Projects and runtimes. They
  verify Job inspection/wait/stop, filesystem Results, service lifecycle, offline plots, local
  release packaging/installation, and a single installed executable outside the checkout.
- Smoke tests check help/version/error behavior, bare invocation without state, rejection of the
  removed UI command, and explicit shutdown of an owned isolated server.

Nextest runs normal Rust tests. Documentation tests run separately with Cargo because nextest does not
run doctests. Retries are disabled so flaky behavior remains visible; the CI profile writes JUnit
output. Tests own temporary Projects rather than touching real user data. The stage list and test
configuration in `.config/ci/pipeline.sh` and `.config/nextest.toml` are authoritative.

See the [implemented API](api/server-api.md) for current contracts.

## Coverage

`mise run coverage` creates:

- Smoke JUnit: `target/nextest/smoke/junit.xml`
- HTML: `target/coverage/html/index.html`
- LCOV: `target/coverage/lcov.info`
- Cobertura: `target/coverage/cobertura.xml`
- JSON summary: `target/coverage/summary.json`
- Stage measurements: `target/ci/stages.tsv`

CI uploads these as downloadable artifacts without requiring a hosted coverage account or secret.
The coverage task instruments unit tests only (nextest `kind(lib) | kind(bin)`); integration, e2e,
and smoke tests run in their own pipeline stages but do not contribute coverage. Doctests are tested
separately and not instrumented: stable Rust does not support the tool's doctest instrumentation mode.
There are currently no doctest examples to omit.

Coverage gates require at least 60% lines, 65% functions, and 65% regions (workspace-wide, unit tests
only). There are no per-test deadlines or stage-wide time budgets; tests run to completion.
Stage durations are recorded without a build-speed threshold yet. Scientific correctness still
requires independent references and numerical acceptance criteria.
Do not run coverage and another coverage process simultaneously in the same checkout: collection
cleans its own prior instrumentation output.

## Continuous integration

The supplied GitHub Actions workflow runs on pushes, pull requests, and manual dispatch. It invokes the complete local pipeline on Linux and runs an additional macOS test job. Pull requests receive read-only default
permissions; actions use immutable revisions. Hosted workflow execution is separate from the required
local gate. Local verification does not imply a hosted run or release publication.

## Tools to add when their use case exists

- **proptest:** property-based checks for angle transforms, antenna normalization, and valid scenario
  generation when the numerical APIs are introduced.
- **Criterion:** reproducible microbenchmarks for array evaluation and simulation throughput once
  those kernels exist.
- **cargo-mutants:** evaluate whether scientific regression tests catch deliberately changed formulas.
- **cargo-fuzz:** exercise configuration/API decoding once those input boundaries exist.
- **zizmor:** additional GitHub Actions security analysis when workflows grow beyond this small setup.
- **Renovate or Dependabot:** propose reviewed tool/dependency/action updates after choosing a repository
  host. They are not configured to access any account in this scaffold.
- **rust-analyzer:** editor completions, diagnostics, and navigation; select it in your preferred editor.

These tools are deliberately not installed as mandatory dependencies before their test targets exist.
The initial workspace forbids unsafe Rust; evaluate Miri and sanitizers if future code introduces a
concrete need for them.
