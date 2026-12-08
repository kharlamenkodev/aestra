# Ticket 06 implementation handoff: native tray feasibility

Status: **safe route established at the API/type level; native macOS run
pending. Independent review found the initial "BLOCKED" conclusion wrong —
`dispatch2::MainThreadBound` provides the safe worker-to-main handoff — and
this revision adopts that route, withdraws the Swift/AppKit fallback
recommendation, and applies the review's standards and spec corrections.
No production code, workspace file, or policy was changed. Nothing is
committed; the parent orchestrator commits after re-review.**

## What was built

- [Disposable experiment](spikes/safe-appkit/README.md) at
  `.scratch/tray-icon/spikes/safe-appkit/`: standalone Cargo project with an
  explicit empty `[workspace]` table, committed `Cargo.lock`, edition 2024,
  `#![forbid(unsafe_code)]`, split into a library (`observation`,
  `presentation`, `delivery`, `watchdog`, `readiness`) plus a mechanical
  `main` entry-point adapter. It implements the complete interaction with
  safe public APIs only:
  - `Presentation::acquire(mtm)` builds and owns the `NSStatusItem`, a
    composed `NSMenuItem.view` header (placeholder logo `NSImageView` via SF
    Symbol, `sls server` label, `circle.fill` indicator `NSImageView` with
    gray/green `setContentTintColor`, status text), a separator, and a
    separate version row. Click-to-open is AppKit-provided via `setMenu`.
  - `Watchdog` (worker) runs bounded loopback probes of `/v1/health` and
    `/v1/server` (1 s timeouts, 1 s pause, sequential) and owns the stop
    policy: transient failures map to `Unknown`, two consecutive connection
    refusals map to verified `Stopped`.
  - `MainQueueDelivery` hands each immutable observation through
    `DispatchQueue::main().exec_async` to an
    `Arc<MainThreadBound<Presentation>>`; the main-queue closure (which runs
    during menu tracking) guards `MainThreadMarker::new()` and mutates the
    labels, version, and indicator tint live via `get(mtm).present(...)`.
  - On verified stop, `present` removes the status item
    (`NSStatusBar::removeStatusItem`) and stops the application
    (`NSApplication::stop`, which returns and lets `run()` return, unlike
    `terminate:`); the
    worker returns, `main` joins it, and the presentation is released with
    `MainThreadBound::into_inner(mtm)` on the main thread (avoiding the
    drop-time run-loop hop). No `process::exit` in the worker, no quit
    command, no signals.
  - `ReadinessRelay` demonstrates the production readiness handoff in
    isolation: a mechanical `Write` adapter that forwards bytes/flush
    unchanged, frames the one complete flushed record, and notifies an
    `Announce` listener only after completion (see `service.rs:140-142`
    and `application.rs:94-103`); one unit test pins it.
  - The E0277 negative control is retained as a `compile_fail` doctest in
    `delivery.rs`.
- [Research report](research/02-native-feasibility.md): corrected
  conclusion, the safe event-delivery/ownership strategy, a correction
  record of the superseded claims, versions, unsafe obligations (none used),
  minimum macOS evidence, blockers, and the route for ticket 07.
- This report.

## Review corrections applied

- Adopted `dispatch2::MainThreadBound` (dispatch2 0.3.1); conclusion changed
  from BLOCKED to "safe route established at type level; macOS run pending".
- Removed the Swift/AppKit companion recommendation (permitted only when the
  safe path is blocked; it is not).
- Corrected the false "no safe API to re-derive the instances" and "no
  restructuring removes step 3" claims; reframed the E0277 control; marked
  the winit/tao claim as an unmeasured hypothesis; replaced the wrong
  third-party-crate search criterion; "labels stay frozen" became live
  updates.
- EO: worker loop and stop policy live in `Watchdog` behind the `Watch`
  trait; delivery is the stateful `MainQueueDelivery` owning its `Arc`;
  `main` is a mechanical adapter; no unit-struct/free-function behavior.
- Worker no longer calls `process::exit`; shutdown is removeStatusItem +
  `stop` + join + `into_inner`.
- `Presentation` holds the item, both labels, and both image views; logo and
  green indicator are mutated live.
- Edition 2024; readiness relay implemented and tested; reproduction
  procedure now covers port/boot UUID/isolated runtime and minimum macOS.

## What was verified (Linux host, 2026-12-08)

- `cargo +1.94.0 check --target aarch64-apple-darwin --all-targets` passes
  with `unsafe_code = "forbid"` active (type-check only; no link).
- `cargo +1.94.0 clippy --target aarch64-apple-darwin --all-targets -- -D warnings`
  and host `cargo +1.94.0 clippy --all-targets -- -D warnings` pass.
- `cargo +1.94.0 test` **runs on this host** and the readiness unit test
  **passes** (1 passed): the AppKit modules and dependencies are gated to
  `cfg(target_os = "macos")`, so the std-only modules build and test
  anywhere. The test flushes after an incomplete record and asserts nothing
  is announced, then asserts forwarded bytes, forwarded flush count (2), and
  exactly one announced complete record.
- `cargo +1.94.0 fmt --check` passes.
- Repository-scope: `mise run fmt`, `mise run fmt:check`, and
  `mise run lint:spelling` pass. Per orchestrator instruction, the parent
  `mise run ci` was **not** run here (it is being run separately; no
  concurrent coverage).

## What is blocked (host limitations, honestly stated)

- **macOS linking/compilation** of the experiment and **any actual macOS
  run** (click/open/dismiss, light/dark appearance, responsiveness, live
  updates while the menu is open, removal timing, and the macOS-gated
  `compile_fail` doctest). None of the ticket's
  native acceptance checkboxes are marked done. The readiness unit test is
  **not** blocked: with the AppKit modules/dependencies target-gated to
  macOS, `cargo +1.94.0 test` runs it on this host (1 passed).
- Reproduction procedure, including obtaining the port/boot UUID from an
  isolated runtime (`SLS_RUNTIME_DIR` + non-JSON `sls server status`, which
  prints both `server_id` and `port`; `--json` prints the `/v1/server` body
  without a port, so the procedure also names `$SLS_RUNTIME_DIR/server.json`
  as the alternative) and the
  minimum-macOS note (spike: macOS 11, for the SF Symbol factory):
  [spike README](spikes/safe-appkit/README.md#reproduction-on-macos).

## Safe-path conclusion

The complete interaction — including live status/version/indicator updates
while the menu is tracking — is expressible in safe Rust with
objc2/objc2-app-kit 0.3.2 + dispatch2 0.3.1 under `unsafe_code = "forbid"`.
No selector, delegate, subclass, timer, `unsafe impl`, or global mutable
registry is needed. Remaining risk is runtime-only (linking and GUI
behavior on a real Mac), not API availability.

## Recommended route for ticket 07

Proceed with the Rust objc2/dispatch2 stack using the patterns proven here:
`MainThreadBound`-wrapped `Presentation` with a main-thread authoritative
`Arc` and `into_inner` shutdown; main-queue delivery of immutable worker
observations; `Watchdog`-style stop policy distinguishing `Unknown` from
verified `Stopped`; the `ReadinessRelay` CLI seam so server startup never
waits on desktop work. Gate ticket 07's start on the one remaining ticket-06
evidence item: the macOS run per the spike README (the parent/user may
accept running it as part of ticket 07's first step, since only a Mac can
produce it).

## Acceptance-criteria mapping

- macOS run demonstrating every interaction: **blocked** (no Mac available);
  full reproduction procedure supplied.
- Experiment/route preserve unsafe and EO rules: yes — forbid lint active,
  constructors bind, effects in explicit behaviors, trait-based behavior,
  no global registries, no `process::exit` in lower layers, no unsafe.
- Exact safe event-delivery/ownership strategy identified: yes —
  `Arc<MainThreadBound<Presentation>>` + main-queue `exec_async` +
  `MainThreadMarker::new()` guard + `into_inner` at shutdown.
- Readiness forwarding does not block HTTP startup: demonstrated in
  isolation by `ReadinessRelay` + unit test (byte/flush forwarding, notify
  after the complete record only).
- Native evidence distinguished from builds/headless checks: yes; the only
  evidence produced here is headless type-level checking and lints.
- Safe complete route exists: reported with its mechanism; the Swift
  fallback is withdrawn; no policy change is requested.
- Automated checks vs. observations vs. unresolved conflicts: reported
  separately above.

## Tests

One unit test (readiness relay; executes and passes on this Linux host) and
one `compile_fail` doctest (raw-capture E0277; lives in the macOS-gated
`delivery` module, so it executes only under `cargo test` on a Mac). A
disposable spike carries no further suite; this is recorded explicitly per
the review.

## Second review corrections applied

- Shutdown: `NSApplication::stop(None)` replaces `terminate(None)` in
  `presentation.rs`, so `run()` returns and the join + `Arc::into_inner` +
  `MainThreadBound::into_inner` sequence in `main` is reachable; the false
  shutdown claims in the README, research report, and this report were
  corrected, and the verified-API list now names `stop`.
- Reproduction: the port lookup uses non-JSON `sls server status` (prints
  `server_id` and `port`) or `$SLS_RUNTIME_DIR/server.json`; the incorrect
  `--json` claim was corrected in all three documents.
- Readiness test: now flushes after the incomplete record and asserts no
  announcement, and uses a recording inner writer to assert every `flush()`
  is forwarded; to make the test runnable here, the AppKit modules and
  dependencies are target-gated to macOS and `cargo +1.94.0 test` passes on
  this host.

## Verification commands run

- Spike: `cargo +1.94.0 generate-lockfile`, `cargo +1.94.0 check
  --target aarch64-apple-darwin --all-targets`, `cargo +1.94.0 clippy
  --target aarch64-apple-darwin --all-targets -- -D warnings`,
  `cargo +1.94.0 clippy --all-targets -- -D warnings`, `cargo +1.94.0 test`
  (readiness test passes), `cargo +1.94.0 fmt --check` (all pass).
- Repository: `mise run fmt`, `mise run fmt:check`, `mise run lint:spelling`
  (all pass). Parent `mise run ci` intentionally not run here.

## Exact added files

- [.scratch/tray-icon/research/02-native-feasibility.md](research/02-native-feasibility.md)
- [.scratch/tray-icon/06-implementation-report.md](06-implementation-report.md)
- [.scratch/tray-icon/spikes/safe-appkit/Cargo.toml](spikes/safe-appkit/Cargo.toml)
- [.scratch/tray-icon/spikes/safe-appkit/Cargo.lock](spikes/safe-appkit/Cargo.lock)
- [.scratch/tray-icon/spikes/safe-appkit/.gitignore](spikes/safe-appkit/.gitignore)
- [.scratch/tray-icon/spikes/safe-appkit/README.md](spikes/safe-appkit/README.md)
- [.scratch/tray-icon/spikes/safe-appkit/src/lib.rs](spikes/safe-appkit/src/lib.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/main.rs](spikes/safe-appkit/src/main.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/observation.rs](spikes/safe-appkit/src/observation.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/presentation.rs](spikes/safe-appkit/src/presentation.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/delivery.rs](spikes/safe-appkit/src/delivery.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/watchdog.rs](spikes/safe-appkit/src/watchdog.rs)
- [.scratch/tray-icon/spikes/safe-appkit/src/readiness.rs](spikes/safe-appkit/src/readiness.rs)

No existing file was modified. `Cargo.toml`, `crates/sls-cli/`,
`crates/sls-server/`, `mise.toml`, CI files, the tray spec, and Wayfinder
tickets are untouched. Nothing was committed.
