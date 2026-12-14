# 02: Remove the macOS tray

**What to build:** A user starts and controls the shared simulator service from the CLI without
any desktop companion, tray icon, or desktop-session requirement, on macOS and headless hosts alike.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Remove the tray crate, hidden tray command, automatic companion launch, lease and handoff
      machinery, status observation, native menu implementation, embedded tray resources, and
      companion-specific process/thread management.
- [ ] Remove desktop-session eligibility probing and native dependencies used only for the tray.
      Do not replace the tray with an optional feature or retain no-op desktop abstractions solely
      to preserve the old composition.
- [ ] Shared-server readiness, discovery, on-demand startup, status, shutdown, and Job execution
      remain usable without a desktop session. Preserve server ownership, cleanup, and lifetime
      behavior independently of any graphical client.
- [ ] Remove tray-specific tests, fixtures, CI tasks, native-interaction instructions, and pending
      tray acceptance requirements. Keep checks that cover retained server-process contracts.
- [ ] Verify actual CLI/server lifecycle through isolated owned processes, including readiness,
      normal shutdown, and absence of companion startup. Remove reliance on macOS-only tray
      libraries from retained build targets.
- [ ] Update current installation, lifecycle, architecture, and development guidance. Keep the
      canonical Aestra brand collection and historical tray reports; obsolete crate-local runtime
      resources are removed with their consumer.
- [ ] Web removal and the breaking name/storage transition remain in their separate tickets;
      preserve numerical behavior, model revisions, and existing user data.
- [ ] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.
