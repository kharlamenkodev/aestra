# Local pipeline

Run the complete automated gate from the project directory:

```sh
mise run ci
```

Show these criteria with `mise run ci:help`. Install tools with `mise install --locked` and enable
hooks with `mise run hooks:install` before the first run. The command uses the pinned tools and
CI nextest profile; smoke, unit, integration, and E2E tests have separate required stages. It generates
build/test/coverage artifacts locally. Release publication and deployment are not configured.

## Required use by agents

Run the complete pipeline locally after the final source, test, fixture, build, or tooling change,
including a bug fix or refactoring. A previous run, a subset of stages, a dry run, or hosted CI cannot
replace it. Any later code edit invalidates the previous result. Report the final pipeline result;
if it failed, identify the failed stage and fix it before reporting verified completion. If external
conditions block execution, report the blocker and unverified work explicitly. Never label it passed.

For prose-only edits, formatting and spelling checks suffice. Changes to checks or their acceptance
criteria are tooling changes and require the full pipeline. EO and Angry Tests review is required
separately: a green automated pipeline does not certify object design or test intent.

## Stage criteria

Each stage must exit zero to pass. A nonzero exit, crash, or interruption fails the run; the pipeline
stops and later stages are not run. It prints RUN/PASS for each completed stage, FAIL with the failing
stage's status, and a final success message only after all twenty-three stages pass. It never fixes
source formatting, changes hook configuration, changes project history, or weakens checks automatically.
Real-Git regression tests create commits only in isolated temporary repositories.

| Stage              | Pass criteria                                                                                                                                                                                                                                    | Fail criteria                                                                               |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| `ci:preflight`     | Task definitions validate; required lockfiles/toolchain file exist and are nonempty; selected tools are installed; Git repository exists; executable hook is enabled through `.githooks`.                                                        | Invalid/missing configuration or tools, unavailable Git metadata, or missing/disabled hook. |
| `fmt:check`        | rustfmt, Taplo, dprint, and shfmt report no changes needed.                                                                                                                                                                                      | Any formatting difference, syntax/configuration error, or formatter failure.                |
| `check`            | All workspace crates, targets, and features type-check with the existing Cargo lockfile.                                                                                                                                                         | Compilation failure or a lockfile change is required.                                       |
| `ui:check`         | The frontend installs from the committed lockfile, then type-checks and lints with zero errors.                                                                                                                                                  | A dependency-install, type, or lint error.                                                  |
| `test:web`         | Every frontend component test passes with zero retries.                                                                                                                                                                                          | Any failing component test, or a run-level timeout.                                         |
| `ui:verify-dist`   | The committed frontend build reproduces byte-for-byte from a clean install.                                                                                                                                                                      | Any difference between a fresh build and the committed build.                               |
| `test:smoke`       | At least one real-executable readiness test runs; all pass and the dedicated execution finishes before 5 minutes; JUnit is generated.                                                                                                            | No matching tests, startup/response failure, timeout, crash, retry, or missing report.      |
| `test:ui-smoke`    | All six UI smoke cases run against the real binary and headless Chromium; every case finishes within its 5-minute per-test timeout and the whole suite run within the 5-minute stage budget; JUnit reports all six cases.                        | Any failing case, missing report, wrong case count, or a breached per-test or stage budget. |
| `clippy`           | All workspace crates/targets/features pass Clippy with warnings treated as errors.                                                                                                                                                               | Any unsuppressed warning or error.                                                          |
| `docs`             | Public Rust documentation builds with warnings treated as errors.                                                                                                                                                                                | Documentation build failure or unsuppressed warning, including broken intra-doc links.      |
| `lint:workflows`   | actionlint accepts the GitHub Actions workflow, including its shell analysis.                                                                                                                                                                    | Workflow syntax, expression, or shell diagnostic causes failure.                            |
| `lint:shell`       | ShellCheck accepts the Git hook and all pipeline shell scripts.                                                                                                                                                                                  | A reported shell warning/error or invalid script.                                           |
| `lint:spelling`    | typos finds no unapproved spelling errors.                                                                                                                                                                                                       | A spelling finding or tool/configuration failure.                                           |
| `machete`          | No unused direct dependencies are reported.                                                                                                                                                                                                      | Unused dependency or analysis failure.                                                      |
| `deny`             | Advisory, license, source, and dependency-ban checks pass without warnings.                                                                                                                                                                      | Any denial, warning promoted by `--deny warnings`, or database/tool failure.                |
| `lint:commits`     | Every commit reachable from HEAD passes the same commit-msg hook used locally. An unborn repository passes with an explicit no-commits notice.                                                                                                   | Any invalid commit message or Git/validator failure. No merge/fixup exemption.              |
| `test:unit`        | At least one enabled unit test runs; every selected test passes without retries.                                                                                                                                                                 | No matching tests, build error, assertion failure, timeout, crash, or flaky outcome.        |
| `test:integration` | At least one enabled public-interface integration test runs; all pass without retries.                                                                                                                                                           | No matching tests or any test/build/runtime failure.                                        |
| `test:e2e`         | At least one enabled E2E test runs; executable and real-Git hook checks all pass without retries.                                                                                                                                                | No matching tests or any test/build/runtime failure.                                        |
| `test:ui-e2e`      | Every remaining browser catalog case runs against the real binary and headless Chromium; every case finishes within its 15-minute per-test timeout and the whole suite run within the 15-minute stage budget; JUnit reports all seventeen cases. | Any failing case, missing report, wrong case count, or a breached per-test or stage budget. |
| `test:doc`         | Cargo executes every available doctest successfully. Zero doctests is allowed until examples exist.                                                                                                                                              | Any doctest compilation or assertion failure.                                               |
| `coverage`         | All instrumented tests pass; lines >=95%, functions >=95%, regions >=90%, and each measured file has >=90% line coverage; all reports are generated.                                                                                             | Any test/report failure, no enabled tests, or any metric below its threshold.               |
| `ci:artifacts`     | Smoke/full-run/UI JUnit, HTML, LCOV, Cobertura, JSON coverage summary, and stage-duration TSV files exist and are nonempty.                                                                                                                      | Any required artifact is missing or empty.                                                  |

Warnings from Clippy, rustdoc, and cargo-deny are fatal as specified above; other tools follow their
nonzero diagnostic exits. Existing narrowly scoped, documented suppressions remain subject to review.
There are no per-test deadlines for the nextest suites. Each crate's test suites run as separate nextest invocations, and
each invocation has its own 15-minute global budget. The dedicated smoke run must finish within
5 minutes; compilation is outside that budget. Run-level timeouts fail, with zero termination
grace period. The Playwright UI suites are the scoped exception: each browser case carries a
per-test timeout (300 s in the smoke stage, 900 s in the deep stage) and each suite run has a
matching stage-wide wall-clock budget. Explicitly
ignored tests are not treated as executed acceptance evidence; any disabled regression still needs
the defect/reason required by the testing policy. The pipeline does not silently add filters or retry
failures, and an empty required suite fails.

## Measured gates and thresholds

| Area                     | Metric                                                                                    | Current acceptance threshold                                         |
| ------------------------ | ----------------------------------------------------------------------------------------- | -------------------------------------------------------------------- |
| Preflight                | Missing required files/tools, disabled hooks, invalid task definitions                    | 0                                                                    |
| Formatting               | Files needing formatting                                                                  | 0                                                                    |
| Compilation              | Compilation errors                                                                        | 0; compiler warnings are also checked by Clippy                      |
| Static analysis and docs | Unsuppressed Clippy/rustdoc/ShellCheck/actionlint/typos findings                          | 0                                                                    |
| Dependencies             | Unused dependencies, denied dependencies/sources/licenses/advisories, cargo-deny warnings | 0                                                                    |
| Commit messages          | Invalid messages reachable from HEAD                                                      | 0; an unborn repository is explicitly reported                       |
| Required test suites     | Enabled tests selected in each smoke/unit/integration/E2E suite                           | At least 1 per required suite, including smoke and the two UI suites |
| Test correctness         | Failures, crashes, timeouts, retries                                                      | 0; 100% of executed tests pass                                       |
| Test execution           | Wall-clock time for each per-crate nextest run                                            | Must complete before 15 minutes                                      |
| Smoke execution          | Wall-clock time for the dedicated smoke run                                               | Must complete before 5 minutes                                       |
| Total coverage           | Executed lines / functions / regions                                                      | At least 95% / 95% / 90%                                             |
| Coverage per file        | Executed lines in every measured file                                                     | At least 90%                                                         |
| Artifacts                | Missing or empty required reports                                                         | 0 across the 9 required files                                        |
| Every pipeline stage     | Exit status and elapsed wall-clock seconds                                                | Exit 0 required; duration recorded without a performance cap yet     |

The dedicated smoke run must finish within 5 minutes; there is no per-test deadline for the nextest
suites. The browser UI suites instead bound every case (5/15 minutes per test) and the whole suite
run (5/15 minutes of wall time). See [the smoke-test contract](smoke-tests.md) for current coverage and its growth with the tickets.

Coverage limits are enforced by cargo-llvm-cov in the coverage task; timeout limits are configured in
`.config/nextest.toml` and inherited by the CI profile and instrumented runs. A slow-test notice alone
is not the gate: termination is configured to fail. Fast-test wall time includes test-process costs;
this is not a microbenchmark and must not be presented as simulator throughput.

The coverage task uses `LLVM_PROFILE_FILE_NAME=system-level-simulator-%6m.profraw`.
LLVM selects, locks and merges into at most six raw counter files per binary signature,
avoiding a separate allocation and close for every nextest process. Six bounds profiler
storage; it does not configure test workers or serialize test execution. All tests,
coverage thresholds, report formats and cleanup remain required. This uses the pinned
[cargo-llvm-cov 0.9.1 filename option](https://github.com/taiki-e/cargo-llvm-cov/blob/v0.9.1/README.md)
and LLVM's documented [online merge pool](https://clang.llvm.org/docs/SourceBasedCodeCoverage.html#running-the-instrumented-program).
The pool improves measured profiling I/O on the recorded development host; it does not
guarantee a 100 ms wall-clock bound on every filesystem or machine.

Stage durations include child command/build/network work and are machine/cache dependent. Record
cold and warm baselines before setting per-build or overall local performance caps. Hosted jobs
retain their existing 20-minute outer timeout. Numerical error tolerances, throughput, memory,
mutation-score, and branch-coverage budgets remain unset until the corresponding models, reference
data, benchmark environment, and supported instrumentation exist. Scoped exception: the ticket-17
evaluation scenario pins one service peak-RSS regression bound (64 MiB, roughly sixfold its measured
≈10.5 MiB) in its E2E test; it trips if the streamed pipeline starts buffering tick frames or result
rows in memory, and it is not a general memory budget. EO/Angry Tests structural and
semantic rules remain review gates; this pipeline does not claim to measure them automatically.

## Reports and coverage policy

Successful completion produces these files under the ignored target directory:

- `target/nextest/smoke/junit.xml`: the dedicated readiness suite.
- `target/ui/smoke-junit.xml`: the six browser UI smoke cases.
- `target/ui/e2e-junit.xml`: the remaining browser catalog cases.
- `target/nextest/ci/junit.xml`: the final full instrumented test run, including all four suites.
- `target/coverage/html/index.html`: browsable source coverage.
- `target/coverage/lcov.info`: machine-readable coverage.
- `target/coverage/cobertura.xml`: machine-readable XML coverage.
- `target/coverage/summary.json`: per-file and total coverage metrics.
- `target/ci/stages.tsv`: stage status and elapsed wall-clock seconds (whole-second resolution).

The instrumented full run follows the separate suite stages intentionally: it collects coverage rather
than reusing uninstrumented binaries. Stable-toolchain doctests run separately and are not included
in coverage. Initial workspace coverage gates are 95% lines, 95% functions, 90% regions, and 90%
lines for every measured file. Equality passes; a value below any limit fails. These are project
acceptance choices, not 3GPP requirements or universal Rust recommendations. They apply to the
executable code included in the tool's report; empty libraries do not acquire meaningful coverage
merely by existing. Generated/empty source must not be counted as evidence of numerical validation.
Add justified model-specific expectations as models arrive. A large coverage percentage cannot
replace scientific validation. Threshold changes require a visible policy change, not an ad hoc
relaxation to make a patch pass.

The final artifact stage is meaningful as part of this ordered pipeline. Running it alone can inspect
old reports and is not proof that current source passed. Do not run two pipelines/coverage collectors
concurrently in one checkout; coverage collection cleans prior instrumentation data.

## Failures and external requirements

Normal test execution and commit validation require no Internet connection once tools and crates
are installed. Initial tool/crate installation and RustSec advisory refresh may need network access.
A failed advisory refresh or missing tool is an unsuccessful gate, not an excuse to skip that stage.
Prepare dependencies separately and rerun the complete gate after resolving the failure.

The pipeline returns a nonzero status from the failing child task. Mise may normalize a child code;
consumers must rely on zero versus nonzero, not a particular numeric code across mise releases.
Individual stages can be run for diagnosis, but only the complete final run establishes acceptance.

## Hosted CI

Linux GitHub Actions invokes the same `mise run ci` entry point after installing tools and hooks.
It checks out complete history for commit-message validation and uploads available test/coverage
artifacts. A separate macOS job exercises the test suite. Hosted execution does not satisfy the
requirement that agents run the pipeline locally after changes.

### Private HTTP fixture storage

The outer pipeline owns `SLS_TEST_RUNTIME_ROOT`, a fresh private directory. On
Linux it prefers `/dev/shm` only when that path is tmpfs and reports at least
128 MiB free; otherwise it uses `${TMPDIR:-/tmp}`. The printed path identifies
the choice. The two server HTTP fixture actors create separate `TempDir` children
there. Standalone tests without this variable retain the standard system-temp
behavior. Failure to create a selected directory remains an error.

This isolates bounded, fixed-input HTTP job files from contended disk writeback.
All production file operations still execute against a real filesystem, including
atomic publication, locks, permission checks, replay and removal. Dedicated record
filesystem tests, project inputs, executable fixtures, compiled artifacts, raw
profiles and reports retain their existing locations. Workers, test deadlines,
assertions and suite selection are unchanged. The pipeline removes its owned root
on exit, including failed stages and handled HUP/INT/TERM; each test still owns its
private child. SIGKILL cannot run shell traps and may require removal of that run's
printed private root after confirming its processes have stopped.

RAM use is limited to the finite HTTP fixture sequences and accepted row/phase
bounds, not a build tree, log stream or arbitrary product workload. A diagnostic
sampled a 1,997,642-byte peak across the full 749-test run on the six-worker host.
The 128 MiB admission headroom is not a hard quota or a measured worst-case bound;
future fixture growth must reassess this budget. Unsupported or pressured hosts
use the portable fallback, where filesystem delays can still fail the unchanged
100 ms gate. No universally reliable host timing is promised.

The coverage collector separately owns a fresh private raw-profile directory,
using the same tmpfs/headroom preference and portable fallback. Only six fixed
counter slots per compiled binary signature live there; counters are determined
by compiled instrumentation, not by an unbounded input stream. A controlled full
run used about 3.47 MB. Build products remain in the repository's normal
`target/llvm-cov-target` location, or explicit `CARGO_LLVM_COV_TARGET_DIR`.
The collector sets a temporary absolute `LLVM_PROFILE_FILE_NAME` using the pinned
0.9.1 path-join behavior, waits for nextest, then copies **all** raw profiles into
that instrumented target before any of the five unchanged report commands.
Ordinary failed test runs also copy available profiles, preserve nextest's failure
status and skip reports. Copy/report/empty-profile failures remain fatal. Exit and
handled signals remove the owned staging directory. Abruptly killed writers cannot
provide complete coverage; an interrupted/crashed run is never accepted.

The signature/slot names, compiler flags, clean-before-collection, complete test
selection and every report threshold remain unchanged. Staging avoids raw-profile
writes in the fast test process against the contended persistent filesystem; the
copy and reports occur after timed tests. This removes a measured I/O path, not a
claim that every historical timeout was a profile close. The 128 MiB free-space
admission check and SIGKILL limitations above also apply to this owned directory.

Ticket11 keeps ordinary fixed-input HTTP endpoint/project fixture children in the
same explicitly owned `SLS_TEST_RUNTIME_ROOT` as their boot files. Their new `.sls/`
files execute the real filesystem/lock/sync paths but are not restart-durability
acceptance evidence. Dedicated persistence/crash tests and the restart smoke own
normal temporary project stores outside this optional staging root, exercising the
actual project-local filesystem and process-restart semantics. No durable store is
silently redirected to boot-local storage. No workers, thresholds, deadlines,
retries or ordinary-test suite classifications change.

The ordinary CLI workflow fixture also uses a private child of this selected root
when the pipeline supplies it. This includes finite existing 194-row CLI monitor
workflows, whose purpose is CLI/HTTP/TUI equivalence rather than restart durability.
All checkpoint file/parent synchronization remains enabled in production and fixtures.
The separate persistence suite additionally restarts a complete 194-row run on a
normal temporary project filesystem; that store and the restart smoke never use
`SLS_TEST_RUNTIME_ROOT`. The original disk fallback, six-slot profile staging,
worker selection and all timeout/coverage gates remain unchanged. The admission
headroom is not a quota or a universal bound; these additional finite project/result
files increase root usage and pressured/fallback hosts may still fail timing.

The seven fixed scalar lifecycle unit trials also honor this explicitly owned runtime
root, with ordinary system-temp fallback. They check cancellation/terminal arbitration,
not crash durability; all production synchronization still executes. Dedicated persistence
and recovery process fixtures continue to use the normal project filesystem.
