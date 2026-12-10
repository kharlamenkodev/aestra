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

## First checkout

1. Install mise using its [official installation instructions](https://mise.jdx.dev/installing-mise.html).
   The version used by this setup is 2026.11.8.
2. Install Git and a native compiler/linker. On Debian/Ubuntu, install `build-essential`, `pkg-config`,
   and `libssl-dev` if missing.
3. Review the repository's mise configuration, then run `mise trust`.
4. Run `mise install --locked` to install the pinned tools and the Rust toolchain.
5. Run `mise run hooks:install` to enable local Conventional Commits checks for this clone.
6. Run `mise run ci`; coverage collection is included.

There is no need to edit shell startup files. If desired, follow mise's official shell activation
instructions so plain `cargo` also uses the selected environment automatically.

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

Rust uses rustfmt; TOML uses Taplo; Markdown/JSON/YAML/TypeScript use dprint; shell uses shfmt and ShellCheck.
EditorConfig supplies basic editor
conventions. Cargo-deny uses RustSec for advisories and an explicit dependency-license allowlist.
That allowlist is a project dependency policy, not a selection of our own distribution license.

## Offline result plotting

`sls plot <job-id> <spec.json> --format png|svg --output <path>` renders a job's Result as a static
plot, offline: it reads the job-owned CSV at `<project>/.sls/jobs/<job-id>.csv` (option `--project`
selects another project root) and never contacts a running server. The spec is a Vega-Lite JSON
document referencing the Result's field keys; the command validates and binds it against the
self-describing header before rendering. Rendering is delegated to the `vl-convert` binary, pinned
as a mise tool and invoked as a subprocess — a tool dependency only, so the numerical engine, the
server, and the browser stay plotting-free.

## Frontend tooling

The UI in `crates/sls-ui/web/` is a Vite + React + TypeScript app managed by npm, with Node pinned
through mise. The `ui:install`, `ui:dev`, `ui:build`, `ui:check`, `test:web`, and `ui:verify-dist`
tasks wrap the npm scripts; `ui:verify-dist` rebuilds the bundle from a clean install and requires
`crates/sls-ui/dist/` to match, so the committed dist stays reproducible. Node is required only for
frontend development and browser tests; the Rust build and the runtime stay Node-free.

## Git hooks

Every commit follows the [Conventional Commits policy](../CONTRIBUTING.md#commit-messages).
Run `mise run hooks:install` once per clone. The executable hook lives in `.githooks/commit-msg` and
uses the project-pinned Rust-native Cocogitto validator through mise. Mise must be on the PATH used
by the terminal or Git GUI. Validation does not require a Rust build or a network connection after
the tools have been installed. Hook tests create independent temporary Git repositories and check
actual commit acceptance/rejection without writing commits to this project's history.

## Complete local pipeline

`mise run ci` is the required final local check after code changes, including fixes and refactoring.
It includes preflight, formatting, type-checking, all linters, commit-message validation, separate
smoke/unit/integration/E2E/doctest stages, coverage, and artifact verification. The stage list is
defined in `.config/ci/pipeline.sh`. Individual commands below are useful during development but do
not replace the final complete gate.

## Smoke tests

Run `mise run test:smoke` to launch the real executable through the bounded readiness suite.
This gate is also required by `mise run ci`. It has no per-test deadline; the dedicated execution
must finish within 5 minutes. It writes a separate JUnit report and complements the detailed
unit/integration/E2E suites.
See [the smoke-test contract](smoke-tests.md) for current checks and future service/job readiness paths.

## Testing boundaries

Tickets 02–05 exercise these boundaries:

- Core public reference fixtures: scalar element gain, endpoint compound rotations, opposite look directions, seams/poles and invalid numerical inputs.
- Unit: CLI selection, canonical directory resolution, discovery parsing/staleness and runtime paths.
- Integration: public HTTP health/project/empty-job/OpenAPI/error contracts using owned local servers;
  application failures through controlled HTTP responses; real element admission, snapshots, execution errors, results and pagination.
- End to end: actual monitor startup, reuse, concurrent discovery, selected projects, invalid/stale
  registrations, lifetime conflicts, disconnection, plus help/version/option and infrastructure regressions; TOML wait/detach, HTTP equivalence and monitor result inspection.
- Smoke: real monitor and PTY readiness, monitor closure with a live service, explicit owned shutdown,
  one actual supported scalar job and the retained help/version/unsupported-option/no-project-write regressions.

Nextest runs normal Rust tests. Documentation tests run separately with Cargo because nextest does not
run doctests. Nextest retries are disabled so flaky behavior remains visible; the CI profile writes
JUnit output. Tests must use temporary project directories rather than touching real user projects.

Ticket 05 adds independent public-core array scaling/null/phase fixtures, HTTP/core
array consistency and admission/execution failures, real TOML wait/detach and array
monitor inspection, plus one tiny actual array coefficient smoke observation.

The project tests behavior through public core evaluation contracts, the public HTTP server API,
and a small suite of actual process/TUI workflows. See the [implemented API](api/server-api.md) for current contracts and separately linked future designs.

### Menu bar companion verification

The macOS menu bar companion (automatic tray icon, see
[build-and-run.md](build-and-run.md#menu-bar-companion-macos)) splits its verification by host
capability. Headless hosts run the portable behavior: the readiness relay's `Write` contract, the
launch composition (readiness announced before desktop initialization, launch failure isolation),
and the companion lease (duplicate activation, bounded replacement handoff, release) with real file
locks. The e2e suite asserts that a companion appears exactly when the desktop session is eligible;
the native lifecycle checks (`crates/sls-cli/tests/e2e/tray.rs`) run only on macOS in a genuinely
eligible desktop session and skip otherwise — a skipped native check is not native acceptance.
Cross-compiling (`cargo check/clippy --target aarch64-apple-darwin`) proves the macOS-gated code
builds; `mise run clippy:native` is the enrolled task (macOS host with the
`aarch64-apple-darwin` target installed required — it reports that requirement rather than
silently skipping). The actual menu interaction (icon count, click, appearance, removal) is a
manual Mac step.

#### Installed-executable and lease-handoff checks

The e2e tray suite (`crates/sls-cli/tests/e2e/tray.rs`) additionally covers the installed path
portably and natively:

- `serves_the_verified_boot_from_the_installed_build` and
  `stops_the_installed_servers_boot_cleanly` (every host): this build's executable is copied into
  an isolated directory outside the checkout (a copied build artifact, not the `cargo install`
  package), launched from a temporary working directory with an isolated runtime, and must serve a
  boot verifiable through its public health operation and stop cleanly through the public lifecycle
  command — the artifact needs no desktop and no repository files.
- `loads_the_tray_from_an_installed_executable_outside_the_checkout` (macOS, eligible session):
  the copied build artifact starts the shared server and its companion lease activates, recording
  the served boot — the companion can only come from the executable's own embedded resources, never
  from `.scratch`, the working directory, or a home cache.
- `hands_the_tray_lease_to_a_replacement_server` (macOS, eligible session): after the predecessor
  server stops and its companion releases, the fixture explicitly holds the lease for the stopped
  boot — deterministically delaying the predecessor's exit — then starts the replacement server;
  the replacement companion must enter the bounded handoff rather than acquire a free lock, and
  after the fixture releases, exactly one lease must be held and it must record the replacement
  boot.

The native menu acceptance record (click/open/dismiss, light/dark/Retina appearance,
accessibility) lives in `.scratch/tray-icon/verification/macos-menu.md` and is **pending** until
executed on a real desktop Mac; a skipped or headless run is not native acceptance.

#### Companion status and error semantics

The companion observes one expected server boot read-only (GET/discovery only; it never calls
`connect`, starts a server, or performs a POST) and presents exactly one of three immutable
observations:

- `Running { version }` — registration, health, and server information all identify the expected
  boot, health is `ready`, and the server-information document is complete and compatible
  (identity, non-empty `server_version`, `api_major` 1, `state` "ready"). The version row always
  shows the observed server's `server_version`, never the companion's build version. An idle
  server and one executing a Job have the same readiness status.
- `Unknown` with a typed cause (`Registration`, `Health`, `Information`, `Identity`, or
  `Freshness`) and a retained diagnostic detail — a timeout, malformed or incompatible response,
  non-success status, not-ready health, a boot-identity disagreement that re-reads of the
  registration classify as an unresolved transient race, or no complete verified observation
  within the five-second freshness window. Unknown never presents green or a fabricated version,
  keeps the session, and never implies a proven stop.
- `Stopped` — only on confirmed absence: the registration file is gone, the registered listener
  explicitly refuses the connection, the registration identifies a replacement boot, or a
  boot-identity disagreement is confirmed as replacement by a current registration re-read.
  Stopped releases the presentation and ends the session; it never triggers a server start.

Green is invalidated on the main thread when the freshness window expires even while a probe is
delayed, and a later complete valid observation of the same boot restores the verified
presentation. Observations are delivered by one sequential worker with monotonically increasing
sequence numbers; a session never acts on an obsolete message. The default cadence is a one-second
pause after each completed observation (no overlapping probes); the default maximum age of a
verified presentation is five seconds. Both are supplied to the session as durations.

To reproduce tracking-mode updates with an isolated service on macOS:

```sh
export SLS_RUNTIME_DIR="$(mktemp -d)"
sls server serve &            # the companion appears automatically in an eligible session
# open the menu and keep it open, then:
sls server shutdown           # icon disappears; the companion exits on the confirmed stop
```

While the menu stays open, withhold or break the server (for example `kill -STOP` the server
process to simulate a slow probe, or `kill -9` followed by removing `$SLS_RUNTIME_DIR/server.json`
to simulate a stop) and watch the status line and version row update from the worker through the
main queue; dismissal is not required for updates. Restore the server before the freshness window
to see green recover on the same boot, or restart `sls server serve` to see the old companion exit
and a replacement companion appear.

As features arrive, exercise scientific behavior at the core engine's public evaluation interface,
service behavior through the public HTTP API, and a small number of real CLI/server/TUI workflows at
the process boundary. Prefer independent numerical fixtures to expected values generated by the same
production equations. Unit tests are available for meaningful local invariants; do not mirror internal
implementation or fill suites with placeholder assertions.

## Coverage

`mise run coverage` creates:

- Smoke JUnit: `target/nextest/smoke/junit.xml`
- UI smoke JUnit: `target/ui/smoke-junit.xml`
- UI deep-suite JUnit: `target/ui/e2e-junit.xml`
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
permissions; actions use immutable revisions. No remote repository or CI service is created by this
scaffold, and hosted workflow execution must be checked once the project is pushed.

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

Ticket 06 adds standalone public grid/sweep contracts with independent analytic
and executed pinned Sionna fixtures (offline Rust tests), real HTTP ordered
multirow retrieval/snapshot/failure checks, actual TOML wait/detach and monitor
next/previous/final-page navigation. Optional Sionna fixture generation is isolated
from Rust runtime and normal tests; see [provenance](science/reference/sweep/README.md).

Ticket 07 adds independent standalone UMa LOS scalar fixtures and geometry/unit/
applicability checks, real HTTP success/failure/snapshot/replay/provenance checks,
actual TOML CLI wait/detach and monitor observation, plus one tiny LOS smoke job.
The [reference provenance](science/reference/uma-los/README.md) records the executed
pinned Sionna geometry adaptation and independent high-precision decimal route.
No Python or reference-tool dependency enters normal Rust tests.

Ticket 08 adds standalone aggregate UMa LOS budgets with independent high-precision
fixtures, finite/null support checks, real HTTP radio/geometry variation, snapshot
replay and causal errors, actual TOML CLI wait/detach and monitor observations,
plus one tiny coherent budget smoke. The [budget contract](science/link-budget-contract.md)
and [reference provenance](science/reference/link-budget/README.md) distinguish the
engineering bandwidth/noise assumptions from future NR resource allocation.

Ticket 09 composes bounded horizontal LOS distance sweeps through the standalone
core, real HTTP jobs, TOML wait/detach and complete monitor paging. Scientific
acceptance uses a pinned full-grid high-precision fixture plus executed Sionna
adapters, with supplemental explicit independent one-link geometries. See the
[distance contract](science/distance-contract.md) and
[reproduction guide](science/reference/distance/README.md). Runtime and normal
Rust tests remain offline; optional Python generation is isolated from the gate.

### Recorded ticket09 host baseline (2026-11-15)

The accepted worktree run used Linux 6.8.0-149-generic x86_64 under KVM,
6 available AMD EPYC-Rome vCPUs, MemTotal 10,183,160 kB, Rust 1.94.0 and
mise 2026.11.8. Plain `mise run ci` passed all 18 stages and 749 instrumented
tests, with no worker override; the actual passing log is
`/tmp/sls09-correction-plain-ci-captured.log` (coverage 22 s, E2E 11 s in this
cached development run). `/tmp/sls09-correction-plain-ci-final.log` is a failed
run despite its name and must not be cited as passing evidence.

Earlier coverage runs hit the unchanged 100 ms fast deadline, including accepted
HTTP tests reported at 750–770 ms. A measured fixture decode improvement removed
avoidable setup work, but did not establish the cause of those timing events.
Captured filesystem/QoS waits are correlation, not proof of causation; reliable
default timing and a fixed root cause are **not** claimed. This is an observed
machine baseline, not a performance guarantee or policy exemption: the normal
plain pipeline, concurrency, deadlines, zero retries and thresholds still apply.

The parent's subsequent first plain main integration gate failed at coverage
(745/749 passed, four fast timeouts; `/tmp/sls-main-ticket09-ci.log`). A fixed
follow-up comparison reproduced filesystem waits during job-file removal and LLVM
profile close; pooled raw counters passed 749/749 with 3.41 MB in 126 files, while
PID-separated counters failed four tests with 41.54 MB in 957 files. The coverage
task now uses LLVM's bounded merge pool; workers, deadlines and checks are unchanged.
This addresses measured profile allocation pressure, without claiming the exact
cause of each earlier event or reliable timing on every host. Final gate/review
status and raw diagnostic paths are in the
[ticket09 timing handoff](../.scratch/initial-sls/09-timing-followup.md).

The corrective worktree's plain `mise run ci` then passed all 18 stages and
749/749 instrumented tests, with coverage 21 s and E2E 10 s. Its actual passing log
is `/tmp/sls09-followup-pooled-plain-ci.log`. Independent Kimi follow-up review accepted the correction with zero Standards/Spec
findings; the parent authorized its commit and retains main verification. Exact
original-timeout causality and reliable host-wide timing remain unproven.

The second parent main verification after pooling also failed at coverage
(740/749 passed, nine fast timeouts; `/tmp/sls-main-ticket09-pooled-ci.log`).
Main did use pooled counters. Profile-only tmpfs isolation still reproduced
job-record rename and cleanup waits longer than 100 ms. The new pipeline-owned
HTTP fixture root isolates these finite runtime files, with a verified Linux
tmpfs preference, portable fallback and outer cleanup on failed stages. All
production behavior and gates remain unchanged; see the updated timing handoff
for the fixed storage comparisons, resource bounds and final gate/review status.

The owned-root-only plain gate subsequently failed one 65-row integration check
at 102 ms. The retained follow-up also reuses one fixture-owned endpoint HTTP
agent, enables loopback TCP_NODELAY, and moves result-envelope fields without
deep-copying the observation. Fixed process comparisons measured lower medians
without changing tables, assertions, deadlines or workers. These are scoped
resource/ownership improvements, not a guarantee against host scheduling delays.
The updated timing report distinguishes each failed gate from diagnostics and
the final gate after all retained edits.

A further plain run passed those HTTP suites but failed six tiny CLI cases during
coverage at 184–210 ms. Separate disk/RAM diagnostics did not reproduce those six
events, so their individual cause remains unproven. The collector now stages
fixed-size raw counters in its own temporary directory and copies all files back
before the unchanged reports, isolating the independently measured profile-write
path. The latest timing handoff records failed inferences, cleanup/status tests
and the final full gate; no blanket timing-reliability claim follows.

The final retained candidate passed plain `mise run ci`: 18/18 stages,
750/750 instrumented tests, coverage 21 s, E2E 10 s, no worker override. The actual
passing log is `/tmp/sls09-third-staged-plain-ci.log`; both owned staging roots
were removed. Independent Kimi third follow-up accepted it with zero hard Standards findings
and zero Spec findings; the parent authorized its commit and retains fresh main
verification. Coverage is 97.6537% lines / 98.4177% functions /
94.9253% regions, minimum file lines 90.2439%; scientific fixture bytes are unchanged.
The six later CLI timeout events retain unresolved individual causality; this
worktree pass does not establish reliable timing across hosts.

Ticket10 adds event-synchronized global FIFO/cancellation tests through public HTTP,
including cross-project ordering, commit races, failures/panics, progress and result
withholding. A real executable monitor workflow cancels through the same API. The
single numerical worker belongs to the service; scalar and indexed sweep boundaries
retain the accepted numerical equations and scientific fixtures. Queue/cancellation
policy is in the implemented API, separately from future persistence/export proposals.

Ticket11 adds public schema-1 persisted-run validity tests, real owned service-process
restarts and controlled evaluator-checkpoint crashes, project lease/isolation/alias,
malformed store/result and recovery publication-failure checks. These process/filesystem
recovery scenarios belong to the existing deep E2E suite; ordinary record validity
checks remain fast integration tests. The actual TUI restart smoke removes the original
TOML before reopening a completed result. The numerical engine and its report ports,
all seven workloads, revisions and independent scientific fixtures remain unchanged.
See [implemented recovery](api/server-api.md#persisted-run-schema-and-recovery).

Ticket12 adds read-only JSON/CSV export for succeeded runs. Unit tests pin per-workload columns,
phase-matrix sizing, RFC 4180 quoting, round-trip binary64 cells and configuration fingerprints.
Integration tests exercise `/manifest` and both `/export` representations for scalar and sweep jobs
through the public HTTP API, compare them with `/result`, and reject unsupported states. One real
`sls export` process smoke and one monitor `e <job-id>` E2E workflow cover the first-party clients.
The numerical engine, all seven workloads, revisions and scientific fixtures remain unchanged; PHY
and PDSCH work remains deferred.

Ticket17 adds the committed 20 000-tick evaluation scenario under
`docs/science/reference/scenario/` with an offline generator, a 70-digit mpmath
start/end SNR and path loss reference, and an offline SNR-vs-distance plot script;
five deep E2E tests run it through the real executable (detach plus public job
list polling, both streamed exports, service peak-RSS bound) against the
independent reference. No production behavior changed.
