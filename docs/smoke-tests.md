# Smoke tests

Smoke tests are a small black-box readiness gate: does the built executable launch and provide its
essential public behavior in a clean environment? They exercise the real executable, not the Rust
parser directly or a fake implementation of the application.

| Suite       | Purpose                                                                     | Typical Aestra example                      |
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

The smoke tests launch the actual Cargo-built executable with independently owned runtime and project
folders:

1. Explicit shutdown stops the owned isolated server and releases its lifetime lock.
2. Explicit help exits successfully.
3. Version exits successfully and reports this build's version.
4. Unsupported options retain the argument-error exit status.
5. Explicit help leaves an uninitialized Project directory untouched.
6. Bare invocation shows help without creating Project/runtime state.
7. Help succeeds without runtime environment variables.
8. The removed `ui` command is rejected.

Each test has one final assertion with diagnostics, uses a fixture object whose constructor only binds
arguments, and stays below 40 nonblank body lines after formatting. The version assertion checks
one response contract: exit status and version text belong to that same operation. The legacy
TOML-submission `aestra run`/`sls export`/interactive-monitor invocation paths left the suite when
those workflows were retired; launching, progress, and cancellation are now covered through the
Scenario CLI in the E2E scenario suite.

The smoke target has its own nextest profile and task. Public-interface integration selection excludes
the smoke target. Nextest has no per-test or run-level time budget; process fixtures bound
readiness and cleanup. Full test runs also include smoke tests; coverage instruments unit tests only.

## Pass/fail criteria

- At least one enabled smoke test must execute.
- Every executed test must pass, with zero retries and no success-on-timeout.
- Tests run to completion under `.config/nextest.toml`; stage durations are recorded without a speed threshold.
- The JUnit report must exist and be nonempty at `target/nextest/smoke/junit.xml`.
- Failure stops the local pipeline at its smoke stage. The complete pipeline still runs all other
  required suites and coverage after smoke passes.

The required smoke stage runs after formatting/type-checking and before the remaining static analysis
and detailed test suites. Run it independently for a quick launch check; agents still must run the
complete `mise run ci` gate after final changes.

## Growth with implementation tickets

Add a minimal readiness path when each capability lands; do not assert that missing features work:

- Shared server: automatic startup/discovery, bounded readiness, correct project identity, and owned
  shutdown. Keep plain invocation information-only; exercise readiness through an online CLI command.
- Antenna/LOS/PDSCH jobs: one tiny supported scenario, successful terminal state, and an interpretable
  result. Leave exhaustive physics, edge cases, and reference comparisons in unit/integration tests.
- Cancellation: one small controlled workload that reaches the promised cancelled state.
- Persistence: reopen one completed result in an isolated project after service restart.
- Results: verify one completed run's job-owned CSV in the project store, readable with the promised
  fields and units.

Own temporary directories and server processes. Use ephemeral ports and event-driven/bounded readiness
waiting, not arbitrary sleeps. Do not reuse a real user's running daemon or contact an external
reference service. Offline reference generation does not belong in smoke execution.

The smoke suite checks a Cargo-built development executable. The E2E installer suite separately
packages and installs locally owned release artifacts and exercises the installed Aestra executable
outside the checkout, including bare help, Jobs, Results, shutdown, and offline plotting. Neither
suite publishes or verifies deployment of a hosted release.
