# Ticket 07 implementation handoff: live C3-branded menu

Status: **implemented and verified headless on the Linux dev host (2026-12-08);
the macOS menu run remains host-blocked and is recorded as a manual Mac step.
Nothing is committed; the parent orchestrator commits after independent
review.**

Ticket: [07 — Show the live server in a C3-branded native menu](issues/07-live-branded-menu.md).
Route: the safe objc2/dispatch2 stack established by
[ticket 06](research/02-native-feasibility.md).

## What was built

- **New workspace crate `crates/sls-tray/`** — the companion's observation and
  presentation session:
  - `src/presence.rs`: `Presence` observes the expected boot read-only through
    the shared `Discovery`/`Registration`/`ServiceRecord`/`HttpClient`
    contracts (`GET /v1/health` via `Discovery::live_record`, then
    `GET /v1/server`). A verified `Running { version }` requires: a valid
    registration record, health readiness, registration/health identity equal
    to the expected boot UUID, and a server-information document whose
    `server_id` matches the same boot (parsed and compared as a typed `Uuid`)
    and whose `server_version` is nonempty.
    The displayed version is the **server's** version, never
    `CARGO_PKG_VERSION`. Normal absence, refusal, or a different boot maps to
    `Stopped`; unproven states (transport failure, non-200, incomplete or
    malformed server information, or server information naming another
    identity) map to `Unknown { reason }`. Note the exact split: a
    registration/health identity mismatch (a *different boot*) maps to
    `Stopped` (`discovery.rs` live-record filtering → `presence.rs`), while a
    health/registration-vs-server-information mismatch maps to `Unknown`. A
    single connection refusal during `live_record()` currently maps to
    `Stopped` and ends the companion; distinguishing a transient refusal from
    a confirmed stop is **ticket 09 scope** (adversarial recovery), recorded
    here rather than claimed as "unproven states stay unknown."
    Observation never
    calls `connect`, never spawns `sls server status`, and never POSTs.
  - `src/session.rs`: the portable session — one sequential observation
    worker (`Session<Server, Presenter>`) handing each whole immutable
    `Observation` to the `Present` boundary; `Running` carries its version
    together with readiness (no green-first/version-later split). The loop
    ends after a `Stopped` observation.
  - `src/native/mod.rs` + `src/native/macos.rs` (macOS-gated): the `Companion`
    bound to the selected runtime path and expected boot UUID. `Run::run`
    acquires the accessory `NSApplication`, the owned `Presentation`
    (status item with the embedded monochrome C3 template image, an attached
    `NSMenu` with a composed header view — C3 symbol image, the text
    `sls server`, dot indicator + status line — a separator, and one version
    row), wraps it in `Arc<MainThreadBound<Presentation>>`, spawns the single
    worker running the portable session with a 1 s observation pause, and
    delivers each observation through `DispatchQueue::main().exec_async`
    (drained during menu tracking). On `Stopped` the presentation removes the
    status item and calls `NSApplication::stop` (not `terminate`), the worker
    returns, `run` joins it, and the presentation is released with
    `MainThreadBound::into_inner(mtm)` on the main thread. No selector,
    delegate, subclass, timer, global registry, or first-party `unsafe`
    anywhere; `unsafe_code = "forbid"` stays inherited and untouched.
  - `assets/`: production C3 artwork — `sls-symbol.svg` (four rounded tiles
    in the reference's pinwheel stagger: tall tiles top-left and
    bottom-right, non-equal tile heights, aligned outer edges, geometry
    measured from the approved C3 reference and normalized to the 512-unit
    canvas) and `sls-wordmark.svg` (heavy angular chamfered SLS
    lettering; reconstructed geometry, no font family named, no editorial
    caption/background/preview strips traced), plus transparent raster
    exports rendered from the symbol geometry by the committed stdlib-only
    `rasterize.py`: `sls-menubar-template.png` (36 px, black+alpha, applied
    with `setTemplate(true)`) and `sls-menu-symbol.png` (72 px, also applied
    with `setTemplate(true)` — `NSImageView.contentTintColor` only affects
    template image content, so header tinting to `labelColor` requires the
    template marking). Both rasters are embedded with
    `include_bytes!`; nothing reads the planning directory at runtime.
- **Hidden `sls server tray <uuid>` companion command** in `crates/sls-cli/`:
  `ServerAction::Tray` (`#[command(hide = true)]`) parses the expected boot
  identity into a typed `Uuid` (workspace `uuid` moved from dev-only to
  normal dependencies per the ticket); `Action::Tray { server }` dispatches
  mechanically in `Application::execute`: on macOS it runs
  `sls_tray::Companion` on the main thread; on every other target it fails
  clearly ("the tray companion runs only on macOS") without touching the
  network or the runtime. Public commands, JSON status output, health
  routes, shutdown behavior, browser assets, and numerical modules are
  unchanged; the runtime still comes from the existing `SLS_RUNTIME_DIR`/
  `UserRuntime` resolution, and `sls-tray` does not depend on `sls-cli` or
  add a second HTTP stack.
- **Tests** (real local HTTP + recording presenter, no native-call mocks):
  - `crates/sls-tray/tests/session.rs` + `tests/support/mod.rs`: a scripted
    owned loopback boot (tiny_http, event-synchronized closure — no sleeps
    as synchronization), an absent-runtime fixture, and a recording
    presentation adapter. Cases: `presents_the_verified_servers_version`
    (distinctive remote version `9.9.9-remote` ≠ build version),
    `refuses_to_present_a_different_boot_as_running`,
    `keeps_an_unverified_server_information_unknown` (info naming another
    identity never becomes green; asserts the full deterministic sequence
    `[Unknown { .. }, Stopped]`),
    `leaves_an_absent_server_stopped` and
    `creates_no_registration_for_an_absent_server` (split one-assertion
    cases; the absent-runtime fixture owns no listener and no launch path,
    so absence of a service start is structural — the tests prove what the
    companion presents and writes, not a start attempt the fixture could
    never observe), and
    `removes_the_presentation_after_normal_server_stop` (full sequence
    `[Running { version }, Stopped]` after the owned server stops, with the
    session returning).
  - CLI regression: unit cases in `crates/sls-cli/src/lib.rs`
    (`selects_the_hidden_tray_companion`,
    `rejects_a_tray_companion_without_a_server_identity`,
    `rejects_a_malformed_tray_server_identity`,
    `keeps_the_tray_companion_out_of_the_public_server_help`) and an
    integration case in `crates/sls-cli/tests/application.rs`
    (`rejects_the_tray_companion_on_unsupported_targets`, cfg-gated to
    non-macOS). Existing help/version/status contract tests are unchanged
    and pass (the long-help fixture is untouched because the command is
    hidden).
- **Tooling/docs**: `Cargo.toml` workspace members + `Cargo.lock` (objc2
  0.6.5, objc2-app-kit 0.3.2, objc2-foundation 0.3.2, dispatch2 0.3.1, all
  macOS-target-gated so Linux builds need no AppKit/GTK/webview);
  `mise.toml` `test:integration` enrolls `sls-tray` (no unit-test
  participation added — the crate has no unit tests, and no placeholder
  tests were created); root `README.md` workspace table gained the
  `sls-tray` row.

## Verified (headless, this Linux host)

- `cargo nextest run -p sls-tray -E 'kind(test)'`: 6/6 session tests pass
  (~0.03 s, event-synchronized, offline).
- `cargo nextest run -p sls-cli -E 'kind(lib) | binary(application) |
  binary(cli_contract)'`: 139/139 pass, including the new hidden-command
  cases and the unsupported-target rejection.
- `cargo check --target aarch64-apple-darwin -p sls-tray --all-targets` and
  `-p sls-cli --all-targets`: pass — the macOS-gated native module and the
  companion dispatch compile for macOS (type-check only; no link, no GUI).
- `cargo clippy --target aarch64-apple-darwin -p sls-tray -p sls-cli
  --all-targets -- -D warnings`: pass.
- `mise run fmt`, `mise run clippy` (workspace, host), `mise run machete`,
  `mise run deny` (licenses/advisories/bans/sources for the new objc2 stack),
  `mise run docs`, `mise run lint:spelling`: pass.
- Full `mise run ci` after the final edit: see "Final gate" below.

## Blocked (host limitations, honestly stated)

- **No macOS GUI run was possible.** Linking against AppKit, the
  click/open/dismiss interaction, C3 geometry at native icon size,
  light/dark appearance, live updates while the menu is open, removal on
  server stop, and keyboard/accessibility behavior are **not** verified; no
  native acceptance criterion of the ticket is marked done. The headless
  recording adapter is not evidence that AppKit drew the menu.
- Manual Mac step (recorded for the reviewer/user): on macOS with Xcode CLT
  and the repo toolchain —
  1. `cargo check -p sls-tray && cargo clippy -p sls-tray --all-targets -- -D warnings`
     (links/builds the native module for real);
  2. `export SLS_RUNTIME_DIR="$(mktemp -d)"; sls server serve &` then read
     the boot UUID from `sls server status` (non-JSON) or
     `$SLS_RUNTIME_DIR/server.json`;
  3. `sls server tray <uuid>` — expect the C3 template icon in the menu bar;
     clicking opens the menu with the symbol, `sls server`, green dot +
     `Running`, separator, `Version <x.y.z>` matching `sls server status`;
  4. dismiss the menu (server and Jobs stay alive), then
     `sls server shutdown` — the item is removed and the companion exits
     within ~2 s;
  5. check light/dark appearance and that the icon reads at menu bar size.

## Deviations from the ticket's proposed file map

- None in module layout: `session.rs`, `presence.rs`, `native/mod.rs`,
  `native/macos.rs`, `assets/`, `tests/session.rs`, `tests/support/mod.rs`
  all exist as proposed. Two additions within the proposed areas:
  `assets/rasterize.py` (committed stdlib-only raster provenance, since no
  SVG rasterizer exists on the host and rasters must be reproducible) and
  one extra session test (`keeps_an_unverified_server_information_unknown`)
  pinning the no-fabricated-green contract.
- `crates/sls-cli/tests/cli_contract.rs` was left unchanged: the ticket's
  contract concerns there (preserved help/version behavior, hidden entry)
  are covered by the untouched long-help fixture test plus the new unit
  cases in `src/lib.rs`; duplicating them in the contract file would not
  add a distinct threatened contract.
- `mise.toml` `test:unit` intentionally unchanged (the new crate has no
  unit tests; placeholders were forbidden).

## EO / Angry Tests self-review notes

- Constructors bind only (`Presence::new`, `Session::new`, `Companion::new`,
  fixture constructors); all effects (HTTP probes, tempdir creation,
  listener binding, thread spawn, native acquisition) happen in explicit
  `observe`/`run`/`launch`/`acquire` behaviors. `Presentation::acquire`
  mirrors ticket 06's accepted pattern.
- One sequential worker; no global state, no getters added to production
  types for tests, no `unwrap`/`expect` in production paths; failures map
  to honest `Unknown`/`Stopped` observations or `Failure`.
- Each test is one assertion expression with a diagnostic message;
  fixtures own their resources with RAII cleanup; no mock frameworks; the
  recording presenter is a contractual adapter, and closure ordering is
  event-based (channel), not sleep-based.

## Review corrections applied

After the independent review (HOLD), the following corrections were applied
to the existing implementation (2026-12-08):

- **C3 symbol geometry rebuilt from the reference** (was: four identical
  200×200 tiles in a simple diagonal shift). The four tiles of
  `sls-logo-c3-reference.png` were measured independently (connected-component
  bounding boxes of the thresholded symbol region, reference pixels):
  TL 287×305 at (329, 204), TR 288×233 at (639, 204), BL 288×233 at (328, 544),
  BR 287×307 at (640, 470); corner radius ≈75; column gap 23–24, staggered row
  gaps 33–35; left/right outer edges and top/bottom edges aligned.
  `sls-symbol.svg` and the mirrored constants in `rasterize.py` now carry
  that pinwheel geometry normalized to the 512-unit canvas (tile width 117,
  heights 124/95, columns at x=134/261, radius 30, aligned outer edges), and
  both PNGs were regenerated (36 px and 72 px).
- **Header logo is now a template image**: `symbol.setTemplate(true)` before
  `logo.setImage(...)`, so the `labelColor` `contentTintColor` actually
  follows dark mode (the tint only affects template content). The earlier
  "tinted labelColor at runtime" claim was wrong without this marking.
- **EO refactor of the native adapter**: the receiver-less static helpers on
  `Presentation` (`artwork`, `symbol`, `label`, `image_view`, `row`) were
  replaced by small collaborator objects with explicit acquisition behavior —
  `Artwork::decode`, `Header::acquire`/`show`/`item`,
  `VersionRow::acquire`/`show`/`item`, `MenuBarIcon::acquire`/`attach`/`remove`
  — with `Presentation::acquire` remaining the resource-acquisition seam.
- **Version label no longer clipped**: the 24-point label now sits at y=0
  with a 22-point height inside the 24-point row (was y=2, height 24).
- **Typed identity comparison**: `presence.rs` parses `server_id` into a
  `Uuid` and compares typed; malformed identity stays `Unknown`.
- **Test standards**: the tuple assertion in `leaves_an_absent_server_stopped`
  was split into `leaves_an_absent_server_stopped` and
  `creates_no_registration_for_an_absent_server`;
  `keeps_an_unverified_server_information_unknown` now asserts the full
  deterministic sequence `[Unknown { .. }, Stopped]`; the absent-runtime
  fixture documents that absence of a service start is structural.
- **`serde_json` moved to `[dev-dependencies]`** of `sls-tray` (only the
  tests name it; `cargo machete` confirms no unused dependencies).
- **Report inaccuracies corrected**: the header-tint claim (above), the
  "inconsistent information → Unknown" claim (a health/registration identity
  mismatch maps to `Stopped`), and the connection-refusal behavior (a single
  refusal ends the companion as `Stopped`; transient-refusal recovery is
  ticket 09 scope).

## Final gate

- `mise run ci`: **PASS — 23/23 stages** (2026-12-08, rerun after the review
  corrections). An earlier attempt stalled at `test:ui-smoke` because a
  leaked `sls server serve` on `127.0.0.1:44305` (~5 days
  old) interfered with the UI smoke tests' server discovery; after killing that
  leaked process, the complete gate passed — `fmt:check` 194s (taplo),
  `test:ui-smoke` 92s, `test:e2e` 281s, `test:ui-e2e` 150s, `coverage` 39s.

## Exact added files

- `crates/sls-tray/Cargo.toml`
- `crates/sls-tray/src/lib.rs`
- `crates/sls-tray/src/presence.rs`
- `crates/sls-tray/src/session.rs`
- `crates/sls-tray/src/native/mod.rs`
- `crates/sls-tray/src/native/macos.rs`
- `crates/sls-tray/assets/sls-symbol.svg`
- `crates/sls-tray/assets/sls-wordmark.svg`
- `crates/sls-tray/assets/rasterize.py`
- `crates/sls-tray/assets/sls-menubar-template.png`
- `crates/sls-tray/assets/sls-menu-symbol.png`
- `crates/sls-tray/tests/session.rs`
- `crates/sls-tray/tests/support/mod.rs`
- `.scratch/tray-icon/07-implementation-report.md` (this report)

Modified: `Cargo.toml`, `Cargo.lock`, `mise.toml`, `README.md`,
`crates/sls-cli/Cargo.toml`, `crates/sls-cli/src/lib.rs`,
`crates/sls-cli/src/application.rs`, `crates/sls-cli/tests/application.rs`.
`RemoteServer`, CLI JSON status output, health routes, shutdown behavior,
browser UI assets, numerical modules, `deny.toml`, and the lint policy are
untouched. Nothing was committed.
