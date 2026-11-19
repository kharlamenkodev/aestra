# Smoke tests

Smoke tests are a small black-box readiness gate: does the built executable launch and provide its
essential public behavior in a clean environment? They exercise the real executable, not the Rust
parser directly or a fake implementation of the application.

| Suite       | Purpose                                                                     | Typical SLS example                            |
| ----------- | --------------------------------------------------------------------------- | ---------------------------------------------- |
| Unit        | Verify an object's behavioral contract and numerical boundaries             | Antenna normalization                          |
| Integration | Verify collaborating components and public APIs                             | Job submission and persistence                 |
| E2E         | Verify complete workflows, including detailed failures/races                | Cancel a queued sweep and reopen results       |
| Smoke       | Quickly detect a build that cannot launch or perform an essential operation | Start, obtain readiness, complete one tiny job |

Smoke is a selection by purpose, not a replacement for the other suites. Some behavior intentionally
also appears in E2E coverage: the smoke gate diagnoses basic readiness early, while E2E verifies the
larger contract. Passing smoke does not prove numerical correctness or complete feature coverage.

## Current implementation

```sh
mise run test:smoke
```

## Browser UI smoke suite

```sh
mise run test:ui-smoke
```

Six cases drive the served UI with headless Chromium against the real `sls`
binary (built first by the task), under the same 5-minute stage budget; the
remaining browser catalog cases run in the separate `test:ui-e2e` deep stage
with a 15-minute budget. The harness invariants:

- Each test owns a private workspace: a temporary project directory under the
  user's home (the picker starts there) and a private runtime directory. The
  fixture writes `server.toml` (`port = 0` for ephemeral; a fixed free port only
  where origin stability is required), spawns `SLS_BIN server serve` with
  `SLS_RUNTIME_DIR` set, reads the published port from `server.json`, and polls
  `/v1/health` with matching server identity. All waits are bounded polling; no
  fixed sleeps. Teardown posts shutdown (when the server still answers) and
  kills the server process group; the test then deletes its private
  directories. No test touches a real user runtime or project.
- The six smoke cases are A1 (the served UI renders brand, open-project empty
  state, and server identity), A4 (recents survive a server restart on the same
  fixed port and auto-reopen), C11 (first-run lifecycle: queued, running with a
  progress bar, succeeded), D16 (Move Away succeeds with the derived name,
  `20 000 / 20 000`, and the frozen configuration), D18 (cancelling a running
  job reaches the cancelled terminal state), and C13 (closing the tab never
  stops a run; a CLI-submitted job appears in the UI within one polling
  interval).
- Playwright reports JUnit to `target/ui/smoke-junit.xml` (and
  `target/ui/e2e-junit.xml` for the deep stage); both are required pipeline
  artifacts. Headless Chromium comes from `mise run ui:install-browsers`.

The smoke tests launch the actual Cargo-built executable with independently owned runtime and project
folders:

1. Plain invocation starts/discovers a ready server and renders the selected project's empty table.
2. Closing the monitor leaves its server's health endpoint available.
3. Explicit shutdown succeeds and releases the server lifetime lock.
4. A real PTY output displays the monitor with terminal redraw behavior.
5. Explicit help exits successfully.
6. Version exits successfully and reports this build's version.
7. Unsupported options retain the argument-error exit status.
8. Explicit help leaves an uninitialized project directory untouched.
9. One actual scalar element job completes through TOML/CLI/HTTP and renders a 2 dBi result in the monitor.
10. One actual oriented endpoint job completes through TOML/CLI/server and returns the independently known off-boresight gNodeB gain, 5 dBi within 1e-9 dB.
11. One tiny array job returns the independently known imaginary antenna coefficient at quarter-wave center phase.

The monitor path is controlled through stdin and bounded output/HTTP readiness events. PTY readiness
uses an owned OS pseudoterminal. Process groups own monitor processes. On Linux, validated process handles own detached service
cleanup, with bounded process-exit polling and handle-based termination as a fallback. HTTP cleanup
is also guarded across readiness failures. Cleanup runs on fixture drop, including unwinding. Every test supplies a private `SLS_RUNTIME_DIR`; none consults
the user's discovery location. The scalar numerical smoke job uses the independently interpretable two half-beamwidth observation in the scientific contract. The oriented smoke checks only the completed job gain; focused E2E tests retain CLI/HTTP equality, full input immutability, process exit and global/local monitor geometry. Rendering integration tests separately verify complete gain/angle text from received results.

Each test has one final assertion with diagnostics, uses a fixture object whose constructor only binds
arguments, and stays below 40 nonblank body lines after formatting. The version assertion checks
one response contract: exit status and version text belong to that same operation.

The smoke target has its own nextest profile and task. Public-interface integration selection excludes
the smoke target, so its dedicated five-minute budget does not weaken the per-crate run budgets.
Full test/coverage runs still include smoke tests under the same profile.

## Pass/fail criteria

- At least one enabled smoke test must execute.
- Every executed test must pass, with zero retries and no success-on-timeout.
- The dedicated smoke execution must finish within 5 minutes; compilation is outside this
  budget. There is no per-test deadline; the run-level budget is a readiness limit, not a
  simulator benchmark.
- The JUnit report must exist and be nonempty at `target/nextest/smoke/junit.xml`.
- Failure stops the local pipeline at its smoke stage. The complete pipeline still runs all other
  required suites and coverage after smoke passes.

The required smoke stage runs after formatting/type-checking and before the remaining static analysis
and detailed test suites. Run it independently for a quick launch check; agents still must run the
complete `mise run ci` gate after final changes.

## Growth with implementation tickets

Add a minimal readiness path when each capability lands; do not assert that missing features work:

- Shared server: automatic startup/discovery, bounded readiness, correct project identity, and owned
  shutdown. Evolve the current plain-invocation check into a controlled TUI/PTY readiness check when
  the default command becomes interactive; never leave it hanging on terminal input.
- Antenna/LOS/PDSCH jobs: one tiny supported scenario, successful terminal state, and an interpretable
  result. Leave exhaustive physics, edge cases, and reference comparisons in unit/integration tests.
- Cancellation: one small controlled workload that reaches the promised cancelled state.
- Persistence: reopen one completed result in an isolated project after service restart.
- Export: export one result and verify that it is readable with the promised fields and units.

Own temporary directories and server processes. Use ephemeral ports and event-driven/bounded readiness
waiting, not arbitrary sleeps. Do not reuse a real user's running daemon or contact an external
reference service. Offline reference generation does not belong in smoke execution.

The current suite checks a Cargo-built development executable. When installable/release artifacts
exist, add a smoke invocation against the actual packaged artifact; development-binary success alone
must not be presented as release-package verification. Deployment is not implemented by this suite.

Ticket 05 adds one tiny 2x2 gNodeB / 1-element UE antenna-only response through
the real TOML client/server workflow. It checks the imaginary coefficient at a
quarter-wavelength center phase against an independent analytic amplitude;
HTTP equivalence, detach, immutable input and monitor labels are focused E2E tests.

Ticket 06 adds one tiny three-point angular sweep through the actual TOML client,
server and monitor. Its bounded readiness observation checks coherent two-element
power 2 linear at the center row and a readable complete three-row monitor page.
The larger angular reference dataset and multi-page navigation stay in focused
core/integration/E2E suites.

Ticket 07 adds one supported 35 m, 3.5 GHz scalar UMa LOS job. The real TOML/CLI/
server workflow must return 74.62859463890854 dB and display a monitor line with
attenuation in dB, horizontal/3D geometry and breakpoint in metres, PL1 branch,
disabled shadow fading and separate antenna gains. It uses the existing owned
runtime/project/process fixtures and bounded event-based monitor readiness.

Ticket 08 adds one tiny 35 m aggregate UMa LOS link-budget job through actual
TOML/CLI/HTTP execution. It retrieves a finite SNR rounding to 60 dB and waits for
the monitor to display `SNR 60.117595263 dB`. The same line labels received signal
and noise in dBm and watts; detailed scientific/component tests remain separate.
The fixture retains private runtime/project directories and owned process cleanup.

Ticket 09 adds one two-row LOS distance smoke: the actual executable submits
35/1000 m through TOML/HTTP, waits for success, and displays the final indexed row
in the monitor. Full 194-row scientific/reference acceptance belongs to the core
and HTTP integration suites; all-page wait/detach/snapshot/navigation and failure
behavior belongs to E2E. Existing process ownership and readiness bounds apply.

Ticket10 adds one actual executable monitor cancellation smoke. An owned HTTP service
uses a legitimate injected evaluator wrapping the real scalar engine, synchronized
through a channel event. The monitor sends `c <job UUID>` through stdin; the fixture
observes cancellation_requested through the public API, releases evaluation and
checks the actual cancelled terminal state plus monitor rendering. No fake workload,
sleep or production delay is used. The service worker, monitor child, output reader
and temporary directories are owned and joined/reaped on exit. The then-current 2-second per-test
gate and all existing compiled numerical smoke paths were unchanged by this ticket; the per-test
deadline was later removed by the ticket-32 gate change.

Ticket11 adds one coherent real executable restart smoke. Owned foreground service
children and actual monitor clients complete a 2 dBi scalar observation, close the
client, explicitly shut down/reap the idle service, remove TOML, start a fresh boot
and inspect the stored result through HTTP and the actual reopened TUI. Readiness,
frames and process exit are bounded; output readers are drained/joined and children
are killed/reaped on unwind. The project is a normal owned temporary filesystem
folder, outside the pipeline's optional runtime/profile staging roots. Detailed
crash, recovery, corruption and isolation checks remain deep process tests.

Ticket12 adds one real `sls export` smoke: a tiny completed scalar result is written as CSV plus its
manifest through the compiled executable, and the test checks the unit-bearing header, value row and
manifest columns. The monitor `e <job UUID>` JSON/CSV/manifest workflow remains an E2E check because
it exercises a live interactive frame; detailed column, quoting, precision and error contracts stay in
unit and HTTP integration tests.
