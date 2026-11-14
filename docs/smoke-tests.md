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

Five tests launch the actual Cargo-built executable in independently owned temporary project folders:

1. A plain invocation exits successfully for the current help-only scaffold.
2. An explicit help request exits successfully.
3. The version request exits successfully and reports this build's version.
4. An unsupported option exits with the promised argument-error status.
5. The current help-only invocation leaves an uninitialized project directory untouched.

Each test has one final assertion with diagnostics, uses a fixture object whose constructor only binds
arguments, and stays below twelve nonblank body lines after formatting. The version assertion checks
one response contract: exit status and version text belong to that same operation.

The smoke target has its own nextest profile and task. Public-interface integration selection excludes
the smoke target, so its two-second process allowance does not weaken the 100 ms fast-test policy.
Full test/coverage runs still include smoke tests with the same per-test limit.

## Pass/fail criteria

- At least one enabled smoke test must execute.
- Every executed test must pass, with zero retries and no success-on-timeout.
- Each smoke test must complete before 2 seconds; a timeout fails and terminates its process group.
- The dedicated smoke execution must finish before 30 seconds; compilation is outside this execution
  budget. These initial project limits are readiness limits, not simulator benchmarks.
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
