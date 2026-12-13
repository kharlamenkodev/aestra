# 02: Introduce aestra with legacy compatibility

**What to build:** Let a terminal user invoke the simulator as `aestra` while existing `sls` scripts
continue to work. Both names perform the same operations on the same Projects, Jobs, Results, and
shared server, with Aestra as the primary product identity in help and lifecycle output.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

Source of truth: the approved [feature specification](../spec.md). This is an additive introduction
of the new command, not a destructive mechanical rename or a second frontend implementation. It
does not depend on visual assets or distribution changes.

- [ ] The built executables provide both `aestra` and `sls`, backed by the same command behavior.
      The legacy spelling is retained rather than scheduled for removal.
- [ ] Help, version presentation, and relevant CLI lifecycle messages identify Aestra consistently
      and make the preferred command spelling clear. Existing commands and flags remain usable.
- [ ] Public structured output, machine-readable field names, Job outcome exit semantics, and
      online/offline command behavior are preserved. Product naming does not rewrite scientific
      Provenance, model revisions, or existing Result content.
- [ ] Both command names discover and control the same shared server. A mixed-name workflow can
      launch a bundled Scenario as a Job with one spelling and inspect or wait for that Job with
      the other, without creating an independent runtime or duplicate service.
- [ ] Existing Project discovery, persisted Jobs and Results, runtime configuration, and
      environment-variable overrides retain their current meaning. Stored work remains usable
      without copying, migration, or user reinitialization.
- [ ] Actual executable tests cover successful invocation of both names, an existing failure
      contract, and mixed-name operation against one owned server and Project. Tests observe
      process output, outcomes, and public lifecycle behavior rather than internal dispatch state.
- [ ] The installed-build process boundary verifies operation from isolated locations outside the
      checkout. Reuse existing executable invocation, readiness, shutdown, Scenario, and plotting
      support rather than adding a production-only testing interface.
- [ ] Test resources are owned and isolated, with no global current-directory or user-runtime
      mutation and no Internet dependency. Changed tests and fixtures follow EO and Angry Tests
      requirements and provide specific failure diagnostics.
- [ ] The numerical engine remains independent, and scientific references, HTTP contracts,
      persistence formats, and Result ownership stay unchanged. Internal identifiers are not
      mechanically renamed merely to match the new public name.
- [ ] After the final retained source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate, fix failures, and report its result or explicit blocker. Review EO and
      Angry Tests compliance separately; this ticket must be verifiable before packaging work begins.
