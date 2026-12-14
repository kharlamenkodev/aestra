# 01: Remove the web UI; make bare invocation show help

**What to build:** A user controls the simulator through the CLI and shared server without any
bundled browser application. Invoking the executable with no arguments explains available commands
without starting a service or opening a browser. This implements the web-removal slice of the
approved Aestra-only transition.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] Remove the frontend crate and application, committed production bundle, embedded browser
      assets, static-page serving, browser-launch code, and `ui` command. Do not retain a stub
      page, compatibility command, or optional frontend feature.
- [x] Bare invocation displays CLI help and exits successfully without spawning a server or
      browser or writing Project/runtime state. Explicit help and version retain information-only
      behavior; `ui` is rejected as an unsupported command.
- [x] Preserve the shared loopback HTTP API, online-command service discovery and automatic
      startup, Catalog and Scenario access, Project/Job operations, filesystem Results, and offline
      plotting. Unknown page and asset paths do not serve a browser application.
- [x] Server composition no longer depends on a browser asset provider or a replacement dummy
      implementation. Preserve numerical-engine independence and existing scientific behavior.
- [x] Remove frontend-only packages, lockfiles, scripts, browser installation, build stages,
      formatting configuration, test suites, and CI artifact requirements. Remove dependencies
      only when they have no retained consumer; plotting and brand tooling are not discarded merely
      because a dependency was also used by the frontend.
- [x] Retain meaningful public-contract coverage formerly exercised through the browser by reusing
      CLI or HTTP boundaries where needed. Test bare invocation, removed command behavior, absent
      page serving, and a real isolated CLI/server Scenario-to-Result workflow.
- [x] Record the CLI-only architecture decision, supersede conflicting current browser guidance,
      and update current onboarding and glossary descriptions. Preserve historical decision bodies,
      reports, published artifacts, and scientific references.
- [x] This ticket does not remove the independently scoped tray, introduce legacy compatibility,
      migrate stored data, or change physical calculations and model revisions.
- [x] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.

## Comments

### Completed 2026-12-14

- Removed the browser frontend, embedded assets, page serving, browser launcher, and UI command.
  Bare invocation displays help without runtime/Project writes; retained HTTP/CLI workflows remain.
- Complete local `mise run ci`: **18/18 stages PASS** after the final code/tooling edit.
  Server persistence E2E: 49/49; CLI E2E: 69/69. Coverage: 70.23% lines, 70.06% functions,
  66.36% regions, with unchanged required thresholds. Log: `/tmp/aestra-ticket01-ci-final.log`.
- Earlier gate failed with three persistence HTTP timeouts; untouched HEAD passed targeted
  comparisons. A subsequent diagnostic build exhausted disk space. Disposable build caches were
  cleared before the successful full gate. No timeout/concurrency relaxation or numerical/CSV
  implementation change was retained; exact causality of the earlier timeouts is not claimed.
- Separate EO/Angry Tests review: changed constructors only bind dependencies, the parser remains
  a mechanical framework boundary, and new public-boundary tests use owned isolated resources and
  single assertions with diagnostics. No new design-standard violations found in the changes.
