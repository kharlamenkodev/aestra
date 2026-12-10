# Ticket 10 implementation handoff: installed macOS tray and native acceptance evidence

Status: **portable/headless parts implemented and verified on the Linux dev host (2026-12-09);
the macOS native menu run remains host-blocked and is recorded as a precise manual Mac procedure
plus an evidence template, every native outcome marked "pending". Nothing is committed; the parent
orchestrator commits after independent review.**

Ticket: [10 — Deliver the installed macOS tray and native acceptance evidence](issues/10-installed-macos-acceptance.md).
Route: builds on the committed ticket 06–09 tray (safe objc2-app-kit + dispatch2
`MainThreadBound` native path, `sls-tray` companion crate, hidden `sls server tray` command,
automatic launch with singleton lease, freshness/replacement handling).

## What was built

### Installed/copy-outside-checkout launch path (portable + native tests)

`crates/sls-cli/tests/support/mod.rs`:

- `Process` gained an `executable` binding and two constructors — `with_executable` (portable) and
  a `with_path` that now also takes the executable (macOS). `new` delegates with
  `CARGO_BIN_EXE_sls`, so every existing call site is unchanged in behavior.

`crates/sls-cli/tests/support/tray.rs` — new owned fixtures:

- `Installation`: binds an isolated install root and executable path (`bound`,
  side-effect-free); `copied()` performs the copy of this build's `CARGO_BIN_EXE_sls` into a fresh
  temporary root outside the checkout as its explicit behavior, and the tempdir stays owned for
  the exercise lifetime. It is a **copied build artifact**, not the `cargo install` package; both
  routes exercise the same single executable with the embedded C3 assets (`include_bytes!`), so no
  launch can reach `.scratch`, the working directory, or a home cache. The fixture owns the
  launches — `serve`, `client` (macOS), `shutdown` — and exposes no path getter.
- `DesktopSpace::serve_from` / `client_from` (macOS) / `shutdown_from`: the existing
  isolated-runtime workspace, stubbed browser, event-based readiness wait, and owned
  process/lease cleanup, launched from the copied build artifact and from a temporary working
  directory outside the checkout.
- `InstalledAppearance` (macOS): the copied build artifact's `sls ui` starts the shared server
  and the companion lease activates, recording the served boot UUID.
- `InstalledLeaseHandoff` (macOS): after the predecessor server stops and its companion releases
  the lease, the fixture **explicitly holds the lease for the stopped boot** with a fixture-owned
  `sls_tray::CompanionLease` — deterministically delaying the predecessor's exit, with no reliance
  on the observation cadence. The replacement server then starts while that lease is held, so the
  replacement companion must enter the product's bounded `handoff` (`lease.rs`) instead of
  acquiring a free lock. The fixture confirms the lease is still held with the predecessor boot
  recorded (`LeaseProbe::awaits_boot`) after the replacement server is ready, releases it, and the
  witness asserts that exactly one lease is held recording the replacement boot. `first != second`
  alone can no longer pass: a replacement that never won the lease fails the recorded-identity
  assertion.
- `InstalledServe` (portable): the copied build artifact serves a boot whose health answers 200
  with the server's own identity.
- `InstalledShutdown` (portable): the copied build artifact's server stops cleanly through the
  public lifecycle command issued by the copied build artifact itself (exit 0).

`crates/sls-cli/tests/e2e/tray.rs` — the named cases, each one assertion expression with
diagnostics; the two native ones skip with an explicit message when no eligible desktop session
exists (never reported as passed):

- `serves_the_verified_boot_from_the_installed_build` and
  `stops_the_installed_servers_boot_cleanly` (every host; the former
  `preserves_headless_startup_in_the_installed_build` was split in review so no test asserts two
  behaviors in one tuple).
- `loads_the_tray_from_an_installed_executable_outside_the_checkout` (macOS).
- `hands_the_tray_lease_to_a_replacement_server` (macOS): asserts `(held, recorded) ==
  (true, Some(second_boot))`.

### Packaging

- Verified (grep over the crates): the only runtime resources are the two embedded PNGs in
  `crates/sls-tray/src/native/macos.rs` via `include_bytes!`; there are no checkout-relative,
  cwd-relative, or home-cache resource paths in `sls-tray`/`sls-cli`. Packages stay
  `publish = false` with the single-executable route (`cargo install --path crates/sls-cli
  --locked`), so no manifest change was needed; the assets are compiled into the binary.
- `crates/sls-tray/assets/` was left unchanged: the approved C3 exports landed with ticket 07, and
  no native layout/appearance defect can be observed without a GUI session. Claiming "final"
  geometry without seeing it would be fabrication; the manual acceptance procedure inspects it.

### macOS CI (`.github/workflows/ci.yml`)

- The macOS job now runs `mise run clippy:native` after `test`/`test:ui-smoke`, with a comment
  stating that we assume hosted runners have no usable GUI session (not demonstrable from a Linux
  host): the step proves the native code compiles and lints for the real target; it claims no GUI.
  Linux pipeline job untouched.

### `mise.toml`

- New explicit task `clippy:native` (`cargo clippy --target aarch64-apple-darwin -p sls-tray -p
  sls-cli --all-targets --locked -- -D warnings`). Its description reports the requirement (macOS
  host with the target installed) instead of silently skipping; no ignored never-run native test
  was added. Existing portable suites already enroll sls-cli e2e (`test:e2e`) and sls-tray
  (`test:integration`), which now include the new portable installed-headless case.
- `.config/ci/pipeline.sh` and `.config/ci/preflight.sh` were not touched: no new local pipeline
  artifact was required.

### Docs

- `docs/build-and-run.md`: the menu bar section now documents embedded assets, the installed copy
  working from any directory without checkout-relative resources, automatic lease handoff across a
  quick restart, the macOS SDK baseline as "written and checked against" (no minimum version is
  invented), and the honest pending status of native acceptance.
- `docs/development.md`: the companion verification section gains the installed-executable and
  lease-handoff e2e cases and the enrolled `clippy:native` task with its host requirement.
- `docs/smoke-tests.md`: records that installed-artifact acceptance for the tray lives in the e2e
  tray suite, and the native menu acceptance is the pending manual procedure — no hosted-runner
  claim substitutes for it.

### Evidence template (`.scratch/tray-icon/verification/macos-menu.md`)

- New: environment/machine/SDK/build fields, exact installed-copy preparation, ten numbered
  native steps (click/open/dismiss, light/dark/Retina, open-menu failure/recovery, VoiceOver,
  stop/removal, replacement handoff), screenshot placeholders, automated-check and pipeline log
  tables, and remaining blockers. Every outcome is marked **pending**; the file is explicitly
  separate from the feature contract.

## Verified (headless/portable, this Linux host)

- `cargo check --workspace --all-targets --all-features --locked`: pass.
- `cargo clippy --target aarch64-apple-darwin -p sls-tray -p sls-cli --all-targets --locked
  -- -D warnings`: pass (native-gated tests and adapter type-check for the real target; no link,
  no GUI).
- `cargo nextest run -p sls-cli --test e2e -E 'test(tray)'`: 4/4 pass on this headless host
  (`serves_the_verified_boot_from_the_installed_build` and
  `stops_the_installed_servers_boot_cleanly` ~4 s each; the native cases skip with the explicit
  no-eligible-session message).
- `cargo nextest run -p sls-tray`: 19/19 pass.
- `cargo nextest run -p sls-cli --lib`: 79/79 pass.
- `cargo nextest run -p sls-cli --test application`: 79/79 pass.
- `cargo fmt --all` then `cargo fmt --all -- --check`: clean.
- `mise run lint:workflows` (actionlint): clean.
- `mise run lint:spelling`: clean.

The full `mise run ci` is the parent's gate per the ticket instructions and was not run here.

## Blocked (host limitations, honestly stated)

- **No macOS GUI session exists** on hosted `macos-15` runners or this Linux host. Actual menu
  appearance (C3 proportions, light/dark/Retina), click/open/dismiss interaction, VoiceOver
  labels/reading order, menu placement, and open-menu status tracking are **not** verified. The
  two new native e2e cases (`loads_the_tray_from_an_installed_executable_outside_the_checkout`,
  `hands_the_tray_lease_to_a_replacement_server`) and the prior native lifecycle cases are
  compiled and linted for the native target but have never executed. The manual procedure and
  evidence template live in `.scratch/tray-icon/verification/macos-menu.md`; every native outcome
  there is marked pending. No browser screenshot or recording fake is presented as native proof.
- `crates/sls-tray/src/native/macos.rs` needed no change: with no GUI available, no actual native
  layout/accessibility defect could be observed, and inventing "fixes" without evidence would
  violate the ticket's honesty rule.

## Deviations from the ticket's proposed file map

- `crates/sls-tray/src/native/macos.rs` and `crates/sls-tray/assets/`: unchanged for the reason
  above (no observable native defect; geometry finalization requires eyes on a real menu).
- The ticket's `crates/sls-cli/Cargo.toml` / `crates/sls-tray/Cargo.toml` row is satisfied by
  verification rather than edit: assets are already embedded, no checkout-relative resource exists,
  and the single-executable route is retained.
- `Process::with_path` gained an `executable` parameter instead of adding a third overlapping
  constructor; the smoke suite compiles the same support module and would flag a macOS-only unused
  constructor.

## Review corrections applied (2026-12-10, HOLD response)

An independent review returned HOLD (Spec S1/S2/S3/S4/S5/S6, Standards E1/E2/A1); the fixes are in
the same uncommitted working tree.

- **Spec S1 — the handoff test now actually contends, deterministically.** `InstalledLeaseHandoff`
  no longer waits for the predecessor's lease release before restarting and no longer derives
  contention from the observation cadence (re-review blocker B2: the companion observes
  immediately on start, so cadence-derived contention was flaky on its only platform). After the
  predecessor server stops and its companion releases, the fixture acquires the runtime lease for
  the stopped boot itself through the public `sls_tray::CompanionLease` — an explicit,
  fixture-owned delay of the predecessor's exit — then starts the replacement server, confirms the
  lease is still held with the predecessor recorded (`awaits_boot(first, 5s)`), releases it, and
  requires the replacement to win (`awaits_boot(second, BOUND)`). The lease is held continuously
  from before the replacement's launch, so the replacement can only win through the product's
  bounded `handoff`, never a free lock. The witness is `(held, recorded, second_boot)` and the
  single assertion is `(held, recorded) == (true, Some(second))`; `first != second` alone could
  pass without the replacement ever acquiring the lease, so it is gone. New `LeaseProbe::awaits_boot`
  polls held+recorded identity (event-based, bounded). If the replacement companion never launches
  or never wins, the exercise fails loudly ("the replacement boot never won the contended lease")
  — it cannot pass falsely.
- **Spec S2 — wording reconciled.** `docs/development.md` and this report now state exactly what
  the strengthened test proves (contended start, bounded handoff, single held lease recording the
  new boot) and no more.
- **Spec S3 — evidence links fixed** to `../issues/10-installed-macos-acceptance.md` and
  `../spec.md`.
- **Spec S4 — macOS baseline stated as provisional** in `docs/build-and-run.md`: no minimum
  version is invented; it stays unestablished until the manual Mac run records one.
- **Spec S5 — headlessness stated as an assumption.** The CI step comment and the `clippy:native`
  task description now say we *assume* hosted runners have no usable GUI session (cannot be
  demonstrated from a Linux host) rather than asserting it as fact.
- **Spec S6 — copied build artifact.** The report and evidence template call `Installation` what
  it is: a copy of the `CARGO_BIN_EXE_sls` build artifact, not the `cargo install` package; the
  manual procedure keeps `cargo install` as the human install route with both noted as the same
  single executable.
- **Standards E1 — constructor is side-effect-free.** `Installation::bound` binds only;
  `Installation::copied()` performs the tempdir + copy as its explicit behavior (mirroring the
  existing `DesktopSpace::acquire` precedent).
- **Standards E2 — getter removed.** `Installation` now owns `serve` / `client` / `shutdown`
  behaviors; the `executable()` path getter is deleted.
- **Standards A1 — tuple split.** `preserves_headless_startup_in_the_installed_build` became two
  single-behavior tests: `serves_the_verified_boot_from_the_installed_build` (asserts status 200)
  and `stops_the_installed_servers_boot_cleanly` (asserts exit 0), each with its own isolated
  space and installation.
- **Re-review B1 — `test:e2e` untouched.** The parent's `--test-threads` experiment was already
  reverted by the parent; this work does not re-add it and leaves `mise.toml`'s `test:e2e` exactly
  as it was before the ticket.
- **Re-review B2 — contention made deterministic.** See the Spec S1 bullet above: the fixture
  holds the predecessor's lease explicitly through the public `sls_tray::CompanionLease` instead
  of deriving contention from the observation cadence. The "hosted runners are headless" wording
  in the report and evidence template was reworded to the assumption formulation to match the
  corrected CI comment.

Targeted verification after corrections is listed below; the full `mise run ci` remains the
parent's gate.

## EO / Angry Tests self-review notes

- Constructors bind only: `Installation::bound` binds, `copied()`/`acquire()` perform effects as
  named behaviors; `Process` constructors bind; effects stay in `launch`, `serve_from`,
  `client_from`, `observed`. Cleanup remains bound to owned children (process-group kill in
  `OwnedProcess::drop`) and the owned lease/runtime tempdir — no kill-by-name or broad PID
  matching anywhere.
- Each new test is exactly one assertion expression with a diagnostic message; the multi-step
  installed flows are fixture-composed; waiting is event-based (lease probes, health exchange,
  exit receivers) with bounded deadlines, no sleeps.
- No `unwrap`/`expect` in production paths (all changes are test support, docs, and tooling);
  guards inside fixture behaviors return typed errors instead of panicking.
- Residual risk, restated honestly: the copied-artifact tests prove the executable needs no
  checkout files, but on a headless host they cannot prove the native menu renders — that is
  precisely what the pending manual procedure covers. The contended-handoff test no longer has a
  timing race at all: the predecessor's delayed exit is a fixture-owned lease held continuously
  from before the replacement's launch, so the replacement can only win through the product's
  bounded handoff; if its companion never launches or never wins, the exercise fails loudly.
