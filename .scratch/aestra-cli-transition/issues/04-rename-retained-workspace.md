# 04: Rename the remaining Rust workspace and development tooling

**What to build:** A developer builds, tests, documents, and runs the retained numerical engine,
server, and CLI using Aestra package and tool identities, with no graphical component remaining
in the workspace.

**Blocked by:** 01: Remove the web UI; make bare invocation show help; 02: Remove the macOS tray.

**Status:** ready-for-agent

- [ ] Rename the three retained crates and their source directories to the Aestra identity.
      Update workspace membership, package/dependency names and references, Rust imports,
      package-specific profiles, and lockfile entries together.
- [ ] Apply this mechanical rename atomically. Do not introduce duplicate compatibility crates,
      dependency aliases retaining the old identity, or temporary public legacy APIs.
- [ ] Update build, test, documentation, coverage, dependency-analysis, release-build, formatting,
      and workflow references so retained tasks select the renamed packages and actual source
      locations. No task depends on a removed frontend or tray crate.
- [ ] Rename remaining active product diagnostics, thread names, temporary resource prefixes,
      test identifiers, and software/engine identification to Aestra. New execution identifies the
      renamed software without changing scientific model revisions or numeric reference values.
- [ ] Preserve numerical-engine independence, HTTP contracts, Job outcomes, persisted scientific
      meaning, and filesystem Result access. Do not rewrite existing Results or claim historical
      scientific outputs were produced by the renamed software.
- [ ] Current developer and architecture documentation describes the renamed retained workspace.
      Preserve historical report/decision bodies and valid scientific references; update active
      links when moved sources would otherwise make them stale.
- [ ] Verify builds and documentation for the renamed workspace and a real CLI/server Scenario
      execution. Existing independent scientific tests continue to validate the same calculations.
- [ ] Leave executable/archive compatibility removal to 05; no new compatibility is introduced
      here. Coordinate shared configuration edits with the independently executable storage ticket.
- [ ] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.
