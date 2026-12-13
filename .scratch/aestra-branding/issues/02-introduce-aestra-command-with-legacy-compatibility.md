# 02: Introduce aestra with legacy compatibility

**What to build:** Let a terminal user invoke the simulator as `aestra` while existing `sls` scripts
continue to work. Both names perform the same operations on the same Projects, Jobs, Results, and
shared server, with Aestra as the primary product identity in help and lifecycle output.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). This is an additive introduction
of the new command, not a destructive mechanical rename or a second frontend implementation. It
does not depend on visual assets or distribution changes.

- [x] The built executables provide both `aestra` and `sls`, backed by the same command behavior.
      The legacy spelling is retained rather than scheduled for removal.
- [x] Help, version presentation, and relevant CLI lifecycle messages identify Aestra consistently
      and make the preferred command spelling clear. Existing commands and flags remain usable.
- [x] Public structured output, machine-readable field names, Job outcome exit semantics, and
      online/offline command behavior are preserved. Product naming does not rewrite scientific
      Provenance, model revisions, or existing Result content.
- [x] Both command names discover and control the same shared server. A mixed-name workflow can
      launch a bundled Scenario as a Job with one spelling and inspect or wait for that Job with
      the other, without creating an independent runtime or duplicate service.
- [x] Existing Project discovery, persisted Jobs and Results, runtime configuration, and
      environment-variable overrides retain their current meaning. Stored work remains usable
      without copying, migration, or user reinitialization.
- [x] Actual executable tests cover successful invocation of both names, an existing failure
      contract, and mixed-name operation against one owned server and Project. Tests observe
      process output, outcomes, and public lifecycle behavior rather than internal dispatch state.
- [x] The installed-build process boundary verifies operation from isolated locations outside the
      checkout. Reuse existing executable invocation, readiness, shutdown, Scenario, and plotting
      support rather than adding a production-only testing interface.
- [x] Test resources are owned and isolated, with no global current-directory or user-runtime
      mutation and no Internet dependency. Changed tests and fixtures follow EO and Angry Tests
      requirements and provide specific failure diagnostics.
- [x] The numerical engine remains independent, and scientific references, HTTP contracts,
      persistence formats, and Result ownership stay unchanged. Internal identifiers are not
      mechanically renamed merely to match the new public name.
- [x] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance separately; this ticket must be verifiable before packaging work begins.

## Comments

### Implementation notes (2026-12-13)

- **Mechanism:** Two Cargo `[[bin]]` targets in `sls-cli` build `aestra` (primary, `default-run`) from
  `src/main.rs` and the retained `sls` compatibility spelling from `src/bin/sls.rs`. Both mechanical
  entry points delegate execution to the immutable `Entry` object (`src/entry.rs`, implementing
  `Execution`) and keep clap and `std::process::exit` mapping at the binary boundary; no library
  code terminates the process.
- **Identity and compatibility:** Clap pins the canonical `aestra` usage/version presentation and
  names the retained `sls` alias in `--help`; lifecycle output uses `Aestra UI: <url>`, `aestra:`
  error prefixes, and `aestra project init` guidance. Both names resolve the same `SLS_RUNTIME_DIR`
  / user runtime and `.sls/` Project store, sharing one live server boot and preserving JSON fields,
  scientific Provenance (`uma-los-timeline-v3`), offline CSV Results, and Job exit codes (0/1/2/3).
- **Verification:** Dual-name E2E checks (`crates/sls-cli/tests/e2e/aestra.rs` and
  `tests/support/commands.rs`) exercise copied `aestra` and `sls` executables outside the checkout in
  both mixed-name directions, reusing the shared `Process`/`Capture`/`ServiceCleanup` (pidfd) seam.
  Local `mise run ci` gate: **23/23 stages PASS** (338/338 instrumented unit tests, 681/681
  integration tests, 111/111 E2E tests including 8/8 dual-name checks, 5/5 smoke, and browser suites).
