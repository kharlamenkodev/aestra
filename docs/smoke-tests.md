# Smoke tests

Smoke tests are a small black-box readiness gate: does the built executable launch and provide its
essential public behavior in a clean environment? They exercise the real executable, not the Rust
parser directly or a fake implementation of the application.

| Suite       | Purpose                                                                     | Typical SLS example                         |
| ----------- | --------------------------------------------------------------------------- | ------------------------------------------- |
| Unit        | Verify an object's behavioral contract and numerical boundaries             | Antenna normalization                       |
| Integration | Verify collaborating components and public APIs                             | Job launch and persistence                  |
| E2E         | Verify complete workflows, including detailed failures/races                | Launch a scenario and verify its CSV result |
| Smoke       | Quickly detect a build that cannot launch or perform an essential operation | Start, obtain readiness, shut down cleanly  |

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
  stops a run; a scenario launched externally through the scenario route appears
  in the UI within one polling interval).
- Playwright reports JUnit to `target/ui/smoke-junit.xml` (and
  `target/ui/e2e-junit.xml` for the deep stage); both are required pipeline
  artifacts. Headless Chromium comes from `mise run ui:install-browsers`.

The smoke tests launch the actual Cargo-built executable with independently owned runtime and project
folders:

1. Explicit shutdown stops the owned isolated server and releases its lifetime lock.
2. Explicit help exits successfully.
3. Version exits successfully and reports this build's version.
4. Unsupported options retain the argument-error exit status.
5. Explicit help leaves an uninitialized project directory untouched.

Each test has one final assertion with diagnostics, uses a fixture object whose constructor only binds
arguments, and stays below 40 nonblank body lines after formatting. The version assertion checks
one response contract: exit status and version text belong to that same operation. The legacy
TOML-submission `sls run`/`sls export`/interactive-monitor invocation paths left the suite when
those workflows were retired; launching, progress, and cancellation are now covered through the
co-equal Scenario CLI and browser frontends in the E2E scenario and browser suites.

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
  shutdown. Evolve the current plain-invocation check into a controlled browser readiness check as
  the UI surface grows; never leave it hanging on terminal input.
- Antenna/LOS/PDSCH jobs: one tiny supported scenario, successful terminal state, and an interpretable
  result. Leave exhaustive physics, edge cases, and reference comparisons in unit/integration tests.
- Cancellation: one small controlled workload that reaches the promised cancelled state.
- Persistence: reopen one completed result in an isolated project after service restart.
- Results: verify one completed run's job-owned CSV in the project store, readable with the promised
  fields and units.

Own temporary directories and server processes. Use ephemeral ports and event-driven/bounded readiness
waiting, not arbitrary sleeps. Do not reuse a real user's running daemon or contact an external
reference service. Offline reference generation does not belong in smoke execution.

The current suite checks a Cargo-built development executable. When installable/release artifacts
exist, add a smoke invocation against the actual packaged artifact; development-binary success alone
must not be presented as release-package verification. Deployment is not implemented by this suite.

For the macOS menu bar companion, the installed-artifact check lives in the e2e tray suite, not in
smoke: `serves_the_verified_boot_from_the_installed_build` and
`stops_the_installed_servers_boot_cleanly` exercise a copied build artifact outside the checkout on
every host, while the native appearance cases
(`loads_the_tray_from_an_installed_executable_outside_the_checkout`,
`hands_the_tray_lease_to_a_replacement_server`) run only in a genuinely eligible macOS desktop
session and report a skip otherwise. The actual menu interaction and accessibility acceptance on an
installed copy is a manual procedure recorded in `.scratch/tray-icon/verification/macos-menu.md`,
currently **pending**; no hosted runner claim substitutes for it.

The legacy TOML-submission, interactive-monitor, and `sls export` smoke paths described in the
original per-ticket notes (tickets 05–12) retired alongside the configuration-submission,
tick-upload, and result/export HTTP routes. The CLI smoke suite is the five lifecycle/argument
checks listed above, while launch/progress/cancellation behavior across the co-equal Scenario CLI
(`aestra`, with the `sls` alias) and browser frontends lives in the browser smoke and E2E suites.
The historical notes are kept in the repository history, not here, so this page describes only
the current gate.
