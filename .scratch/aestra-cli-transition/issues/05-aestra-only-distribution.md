# 05: Ship only the Aestra executable

**What to build:** A user installs or unpacks one Aestra executable and controls the simulator
from outside the checkout. The installer and release packaging require Aestra artifacts and never
fall back to legacy SLS commands or archives.

**Blocked by:** 03: Use Aestra-only configuration and Project storage; 04: Rename the remaining
Rust workspace and development tooling.

**Status:** ready-for-agent

- [x] Build and Cargo-install only the `aestra` executable. Remove the legacy binary target,
      entry point, dual-name help text, compatibility workflows, and compatibility-only fixtures.
- [x] Release archives contain the Aestra executable and required notices/resources, with Aestra
      archive names and checksums. Packaging no longer requires or includes a legacy executable.
- [x] The installer uses Aestra settings and requires an Aestra archive and executable. Remove
      legacy archive probing and fallback; an old-only release produces a clear installation
      failure rather than installing or presenting a legacy build as Aestra.
- [x] Do not delete pre-existing user-installed legacy binaries, migrate configuration or user
      data, rewrite published historical archives, or publish a release as part of this ticket.
- [x] Verify packaging and installation using local owned release artifacts and a local release
      service fixture, without an Internet dependency. Exercise successful installation, archive
      validation/failure, and rejection of old-only artifacts.
- [x] From an isolated installation outside the checkout, verify help/version and bare-command
      behavior, a real Project/Scenario/Job/Result workflow, service status/shutdown, and offline
      plotting. These workflows require neither a browser nor a native desktop component.
- [x] Replace removed dual-name checks with meaningful single-executable process checks rather
      than dropping coverage of retained behavior. Confirm packaged runtime resources are
      self-contained and use no checkout-relative frontend or tray files.
- [x] Update current onboarding, install/update guidance, examples, and release descriptions to
      promise only implemented Aestra behavior and explicitly describe the compatibility break.
      Actual repository URL and checkout relocation are completed in 06.
- [x] After the final source, test, fixture, build, or tooling edit, run the complete local
      `mise run ci` gate. Report its result and any failed stage or blocker; fix failures and rerun.
      Review EO and Angry Tests compliance separately.

## Comments

Completed: Cargo, release archives, notices, and the installer expose only Aestra. The installer
rejects old-only releases and branded archives without the executable, preserves existing legacy
binaries, and reports version-probe failures. Real installed workflows retain completion,
cancellation, filesystem Results, service lifecycle, and plotting after shutdown.

Final `mise run ci` passed all 18 stages (server E2E 49/49; CLI E2E 70/70). An earlier run failed
in server E2E with `Transport(Timeout(Global))` during the unchanged timeline CSV persistence check.
That check and its neighboring persistence workload both passed a focused concurrent run; the full
gate then passed without changing code, timeouts, concurrency, or filesystem settings. The cause of
the intermittent timeout is unproven. Logs: `/tmp/aestra-ticket05-ci.log`,
`/tmp/aestra-ticket05-server-diagnostic.log`, `/tmp/aestra-ticket05-ci-final.log`.

EO/Angry Tests review completed separately: changed observation objects bind their release/path
collaborators, constructors perform no acquisition or validation, effects occur in observation
behavior, and tests assert one coherent response/workflow through owned isolated resources.

Follow-up in ticket 06: a controlled reproduction of the timeout located a full Job-read deadline
mismatch. Prerequisite fix `2337a4c` and its regression evidence are documented in the
[final audit](../rename-audit.md). Historical failed-run evidence above remains preserved.
