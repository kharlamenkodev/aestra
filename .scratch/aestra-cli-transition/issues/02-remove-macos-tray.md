# 02: Remove the macOS tray

**What to build:** A user starts and controls the shared simulator service from the CLI without
any desktop companion, tray icon, or desktop-session requirement, on macOS and headless hosts alike.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] Remove the tray crate, hidden tray command, automatic companion launch, lease and handoff
      machinery, status observation, native menu implementation, embedded tray resources, and
      companion-specific process/thread management.
- [x] Remove desktop-session eligibility probing and native dependencies used only for the tray.
      Do not replace the tray with an optional feature or retain no-op desktop abstractions solely
      to preserve the old composition.
- [x] Shared-server readiness, discovery, on-demand startup, status, shutdown, and Job execution
      remain usable without a desktop session. Preserve server ownership, cleanup, and lifetime
      behavior independently of any graphical client.
- [x] Remove tray-specific tests, fixtures, CI tasks, native-interaction instructions, and pending
      tray acceptance requirements. Keep checks that cover retained server-process contracts.
- [x] Verify actual CLI/server lifecycle through isolated owned processes, including readiness,
      normal shutdown, and absence of companion startup. Remove reliance on macOS-only tray
      libraries from retained build targets.
- [x] Update current installation, lifecycle, architecture, and development guidance. Keep the
      canonical Aestra brand collection and historical tray reports; obsolete crate-local runtime
      resources are removed with their consumer.
- [x] Web removal and the breaking name/storage transition remain in their separate tickets;
      preserve numerical behavior, model revisions, and existing user data.
- [x] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.

## Comments

### Completed 2026-12-14

- Removed the tray crate, hidden command, desktop eligibility/launch composition, readiness relay,
  native dependencies, runtime artwork copies, and dedicated native checks. Canonical brand masters
  and historical reports remain. The CLI serves directly through the service contract.
- Preserved installed executable health/shutdown coverage in two desktop-free lifecycle tests;
  the removed tray command is rejected before startup. Updated the current architecture and glossary.
- Complete local `mise run ci`: **18/18 stages PASS** after the final Rust edit. Server E2E49/49,
  CLI E2E67/67; coverage71.75%lines/70.52%functions/67.32%regions with unchanged thresholds.
  Log: `/tmp/aestra-ticket02-ci-final.log`. An earlier check-stage failure from a missing test I/O
  trait import was corrected before the successful full rerun. Prose edits passed formatting/spelling.
- Separate EO/Angry Tests review: removed optional desktop abstractions rather than replacing them
  with dummy objects; new installed-boot fixture construction only binds its executable and its
  behavior owns isolated resources. New tests are single assertions over process/API outcomes.
  No new design-standard violations found in the changes; numerical behavior is unchanged.
