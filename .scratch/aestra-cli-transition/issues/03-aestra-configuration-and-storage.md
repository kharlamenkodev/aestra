# 03: Use Aestra-only configuration and Project storage

**What to build:** A user initializes a new Aestra Project, runs and inspects Jobs through the
shared service, and plots Results using only Aestra configuration and storage locations. Old SLS
configuration and stored work are neither discovered nor migrated.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] Project initialization, explicit selection, closest-ancestor discovery, registration,
      persistence, recovery, Job/Result access, and offline plotting consistently use `.aestra/`.
      The shared glossary and current user guidance identify this as the Project marker.
- [x] Resolve the default runtime under the Aestra identity and use `AESTRA_*` overrides for
      runtime, port, installation, release-source settings, and retained test/tooling settings.
      Update child-process propagation, diagnostics, fixtures, and caller instructions together.
- [x] Legacy `.sls/` stores, old default runtimes, and `SLS_*` variables are not fallback inputs.
      A legacy-only Project is not silently reopened; error guidance explains initializing or
      selecting an Aestra Project. Conflicting legacy variables cannot override Aestra settings.
- [x] Never automatically rename, copy, rewrite, or delete old Projects, Results, runtime files,
      browser storage, or installed binaries. Do not contact or stop an old runtime as part of
      discovering the new one. Browser recents are removed with the web UI, not migrated.
- [x] Verify a complete isolated Project-to-Job-to-Result workflow, ancestor and explicit Project
      selection, offline plotting, service discovery/shutdown, and Aestra environment overrides.
      Verify legacy-only inputs are ignored and old files remain unchanged through observable
      process/filesystem behavior rather than internal dispatch assertions.
- [x] Preserve HTTP field names, persistence record semantics apart from their location,
      filesystem Result ownership, Job outcomes, physical calculations, and model revisions.
- [x] Update current examples, ignore rules, and tools that operate on Project or runtime
      locations. Preserve historical evidence and defer removal of the legacy executable to 05.
- [x] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.

## Comments

Completed: Aestra-only runtime variables and storage, with observable legacy-input rejection and preservation checks. Full `mise run ci` passed all 18 stages (server E2E 49/49; CLI E2E 71/71). EO/Angry Tests review completed separately: constructors bind inputs; new process tests own isolated resources and use one assertion per observation.
