# 10: Deliver the installed macOS tray and native acceptance evidence

**What to build:** an installed SLS binary, launched from outside the repository in a real macOS
desktop session, automatically shows the correct C3 menu, remains responsive and accessible, and
cleans up through stop/restart. Its native code is exercised by the macOS automation path, while
the complete local gate and existing headless workflows remain intact.

**Blocked by:** 08 — Launch one tray automatically with the desktop server; 09 — Keep the menu
honest through failures and server replacement.

**Publication:** review draft; assign `Status: ready-for-agent` when approved and published.

Parent: [Tray specification](../spec.md). Architecture: [Draft implementation guide](README.md).

This ticket adds the installed-user path and closes platform interaction gaps. It is not a cleanup
bucket for missing tests: each preceding slice must already include its own tests and full gate.

## Files to add or change

| File                                                                  | Work                                                                                                                                                                                                            |
| --------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-tray/src/native/macos.rs`                                 | Fix actual native layout, accessibility labels/reading order, appearance, menu dismissal, or tracking issues found during installed acceptance.                                                                 |
| `crates/sls-tray/assets/`                                             | Finalize source geometry and template/transparent high-DPI exports without altering the approved C3 design.                                                                                                     |
| `crates/sls-cli/Cargo.toml`, `crates/sls-tray/Cargo.toml`             | Ensure installation packages all embedded assets/native dependencies and does not rely on checkout-relative resources. Keep the single executable route if feasibility supports it.                             |
| `crates/sls-cli/tests/e2e/tray.rs`, owned support fixtures            | Test the installed/copy-outside-checkout launch path and combined stop/replacement/lease handoff.                                                                                                               |
| `mise.toml`                                                           | Retain/enroll substantive portable suites; add an explicit native macOS test task only where it runs a real native check and reports its requirements. Never silently report a skipped desktop suite as passed. |
| `.github/workflows/ci.yml`                                            | Ensure the macOS job builds/checks the native target and runs suitable portable/native checks. Hosted availability of a GUI must be demonstrated, not assumed from the runner label.                            |
| `docs/build-and-run.md`, `docs/development.md`, `docs/smoke-tests.md` | Document supported macOS baseline, installation, automatic tray behavior, headless behavior, native check steps, and any genuinely unavailable automation.                                                      |
| `.scratch/tray-icon/verification/macos-menu.md` — new evidence        | Record machine/OS/SDK/build, exact steps, screenshots, native outcomes, pipeline log references, and remaining blockers. Keep evidence separate from the parent feature contract.                               |

Only change `.config/ci/pipeline.sh`, `.config/ci/preflight.sh`, or artifact checks if a real new task
or artifact requires integration. Keep the established stages and checks intact; do not broaden
this ticket into a CI redesign or suppress missing-native-platform coverage with an exclusion.

## Code and verification work, in order

1. Use the existing locked installation path to build/install SLS into an isolated test location.
   Launch it from a temporary directory outside the checkout. Verify runtime assets load from the
   executable/package rather than `.scratch`, the current directory, or the developer's home cache.
   A development screenshot or `cargo run` from the repository is not this acceptance scenario.
2. Verify eligibility and automatic launch using the installed path, including CLI exit. Stop the
   owned server and restart it quickly: boot A's companion releases the singleton and cannot race
   boot B into losing its tray or keeping two icons. Exercise lease handoff from both predecessor
   tickets together rather than only testing them independently.
3. Inspect the real menu at normal/Retina scale in light and dark appearances. Check C3 proportions,
   the title/status alignment, green indicator, one version row, clipping, and actual small-icon
   legibility. The editorial caption and bottom preview strips must not appear in the application.
4. Verify native mouse, keyboard dismissal, VoiceOver labels/reading order, menu placement on an
   appropriate display, and status changes during open-menu tracking. Fix issues in the native
   adapter rather than introducing a webview or extra user settings.
5. Integrate native-target compilation and meaningful automated checks with the existing macOS job.
   If hosted execution cannot prove actual desktop interaction, keep that limitation explicit and
   retain a reproducible local native acceptance path. Do not add ignored tests that are never run,
   or treat browser screenshots/recording fakes as native proof.
6. Verify headless macOS and Linux paths separately. Neither may need a graphical session or native
   GUI runtime initialization. Keep release installation, help/version, discover-only status, Job
   execution, and shutdown behavior usable.
7. Write a short evidence record with exact successful checks and any blockers. Keep signing,
   notarization, marketplace publication, login auto-start, and alternate OS tray implementations
   outside this increment unless separately requested.

## Code to remove or replace

- Remove runtime paths into the planning-assets directory or checkout, temporary launcher shims,
  manually configured helper paths, experiment font labels, and development-only native shortcuts.
- Replace any GUI tests that silently skip on an unsuitable host with an explicitly reported
  platform requirement. Do not delete portable regression cases or reduce coverage thresholds.
- Do not add a permanent global daemon or require the user to invoke the hidden tray command.
  Do not remove the internal companion protocol that automatic launch still needs.

## Tests and acceptance observations

- `loads_the_tray_from_an_installed_executable_outside_the_checkout`: verify the actual installed
  artifact, owned server identity, companion activation, and embedded resource availability.
- `hands_the_tray_lease_to_a_replacement_server`: real process start/stop/restart with a deliberately
  delayed old companion exit; verify eventual single activation for the new boot.
- `preserves_headless_startup_in_the_installed_build`: the installed artifact still works without
  desktop activation. Retain the existing CLI and server regressions as the main protection.
- Native acceptance records click/open/dismiss, exact requested contents, C3 artwork, correct remote
  version, open-menu failure/recovery, server stop removal, light/dark/Retina, and accessibility.
- Use event-based waiting, isolated runtime directories, and cleanup bound to owned children and
  leases. Do not kill processes found by name or broad PID matching.

## Acceptance criteria and final checks

- [ ] The installed application demonstrates the full requested behavior outside the checkout.
- [ ] Automatic stop/restart handoff yields the correct single menu with no mixed boot/version state.
- [ ] C3 resources are packaged/embedded correctly and actual native interaction/accessibility is verified.
- [ ] Native target compilation and suitable checks run in the macOS path, with GUI limitations stated honestly.
- [ ] Existing headless/Linux workflows and all prior regression checks remain usable.
- [ ] Final `mise run ci` passes locally after the last source/test/asset/build/tooling edit; failures are fixed and rerun, or explicitly reported as blockers without a pass claim.
- [ ] MacOS native evidence, automated results, and EO/Angry Tests design review are recorded separately.
