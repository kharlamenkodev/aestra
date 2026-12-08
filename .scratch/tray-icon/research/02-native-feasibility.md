# Native feasibility of the safe-Rust AppKit tray (ticket 06)

Research for
[Prove the complete native tray interaction without unsafe Rust](../issues/06-native-feasibility.md).
Sources and compiler evidence gathered on 2026-12-08 on the Linux dev host;
**no macOS linking or GUI run was possible here**, so the ticket's native
acceptance criteria remain open pending the reproduction run below.

This report supersedes an earlier revision that concluded the safe path was
blocked; independent review identified `dispatch2::MainThreadBound`, which
that revision had missed. The correction is recorded honestly below.

## Outcome

**The safe route is established at the API/type level; the native macOS run
is pending.** Every piece of the requested interaction — status item,
click-to-open menu, composed custom header with logo and green indicator,
separate version row, **live updates from a worker while the menu is open**,
and deterministic removal on verified server stop — is expressible with safe
public APIs in the objc2/dispatch2 stack under `unsafe_code = "forbid"`. The
complete spike type-checks and passes Clippy with warnings denied; only
linking and GUI execution require a Mac.

### The safe event-delivery and ownership strategy

1. The main thread builds the UI once: `Presentation::acquire(mtm)` returns
   an owned object holding the `NSStatusItem`, both `NSTextField`s, the logo
   `NSImageView`, and the indicator `NSImageView`. Construction binds only;
   `acquire` is the explicit resource-acquiring behavior.
2. The presentation is wrapped in `Arc<MainThreadBound<Presentation>>`.
   [`MainThreadBound<T>`](https://docs.rs/dispatch2/latest/dispatch2/struct.MainThreadBound.html)
   (dispatch2 0.3.1) is `Send + Sync` **for any `T`**: its `const fn new`
   requires a `MainThreadMarker`, and `get(mtm)`/`get_mut(mtm)`/
   `into_inner(mtm)` are the only access paths, so the UI can only ever be
   touched from the main thread. This is the thread-affine `Send` wrapper
   the earlier revision claimed did not exist.
3. One worker performs bounded loopback HTTP probes (1 s exchange timeouts,
   1 s pause after each completed observation, no overlapping requests) and
   hands each immutable observation to
   `DispatchQueue::main().exec_async`. The main queue is drained by the main
   run loop in the common modes, which include `NSEventTrackingRunLoopMode`,
   so delivered blocks run **while the menu is tracking**
   ([Apple: Views in Menu Items](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MenuList/Articles/ViewsInMenuItems.html)).
   The closure guards `MainThreadMarker::new()` and calls
   `presentation.get(mtm).present(mtm, &observation)`, mutating label text,
   version text, and indicator tint in place.
4. On a verified stop (two consecutive connection refusals; a transient
   error yields `Unknown`, never `Stopped`), the presentation calls the safe
   `NSStatusBar::removeStatusItem` and `NSApplication::stop` (`stop:` returns
   and makes `run()` return, unlike `terminate:`, so the join below actually
   runs); the
   worker returns, `main` joins it, and unwraps the presentation with
   `into_inner(mtm)` so it drops on the main thread. Caveats honored:
   `MainThreadBound::drop` otherwise hops to the main queue and can
   deadlock once the run loop is gone, so an authoritative `Arc` stays on
   the main thread until after the worker joins; `dispatch_main()` is not
   used (the app runs `NSApplication::run`).

### Correction record (superseded claims)

- The earlier claim that "there is no safe API to re-derive the specific
  status item/menu instances" on the main thread was **wrong**:
  `MainThreadBound::get(mtm)` is exactly that access path.
- The claim that "no restructuring removes the `Send` wall" was **wrong**:
  the wall applies to capturing raw AppKit objects, not to capturing a
  `MainThreadBound`-wrapped owner of them.
- The E0277 negative control is retained (as a `compile_fail` doctest in
  `src/delivery.rs`), but its meaning is narrower than first reported: it
  proves that capturing a raw `Retained<NSStatusItem>` in a `Send` closure
  does not compile — evidence of the original mistake, not of an
  impossible safe route.
- The "no third-party crate exposes a custom `NSMenuItem.view`" search was
  the wrong criterion: no wrapper crate was needed, because the missing
  piece was a thread-affine `Send` wrapper, which dispatch2 provides.
- The `winit`/`tao` `EventLoopProxy` discussion below is an **unmeasured
  hypothesis** about nested menu tracking; it was never load-bearing and is
  now moot.

## Environment and versions

- Host: Linux x86_64, rustc/cargo 1.94.0 (repo pin), check target
  `aarch64-apple-darwin` (type-check only; no link, no SDK, no GUI).
- Resolved experiment set (committed `Cargo.lock`): `objc2 0.6.5`,
  `objc2-app-kit 0.3.2`, `objc2-foundation 0.3.2`,
  `objc2-core-foundation 0.3.2`, `dispatch2 0.3.1`, `block2 0.6.2`.
- Experiment: [`.scratch/tray-icon/spikes/safe-appkit/`](../spikes/safe-appkit/README.md),
  standalone workspace, `#![forbid(unsafe_code)]`, edition 2024.

## What was verified (Linux, type level)

`cargo +1.94.0 check --target aarch64-apple-darwin --all-targets` and
`cargo +1.94.0 clippy --target aarch64-apple-darwin --all-targets -- -D warnings`
pass with the unsafe prohibition active while exercising these safe APIs:

- `NSApplication::sharedApplication`, `setActivationPolicy(Accessory)`,
  `run`, `stop`; `NSStatusBar::systemStatusBar`,
  `statusItemWithLength`, `removeStatusItem`; `NSStatusItem::setMenu`,
  `button`
- `NSMenu::new`, `setAutoenablesItems`, `addItem`; `NSMenuItem::new`,
  `setView`, `separatorItem`
- `NSView::alloc`/`initWithFrame`/`addSubview`; `NSTextField::labelWithString`,
  `setStringValue`; `NSImageView` with `NSImage` SF Symbols and
  `setContentTintColor` (gray/green indicator, tinted logo)
- `MainThreadMarker::new`; `MainThreadBound::new`/`get`/`into_inner`;
  `DispatchQueue::main().exec_async`

Click-to-open needs no callback: with `setMenu`, AppKit presents the menu
itself. `NSMenuItem::new` + `setView` avoids the unsafe
`initWithTitle:action:keyEquivalent:` entirely, so **no selector, delegate,
subclass, timer, or first-party `unsafe` appears anywhere in the spike**.

## What was NOT verified (blockers)

- **macOS linking.** AppKit links only on macOS; the headless `macos-15`
  CI runner can compile but not run the GUI.
- **Actual macOS run.** Click/open/dismiss, light/dark appearance,
  responsiveness, live updates while the menu is open, removal timing, and
  the `compile_fail` doctest execution need a Mac. (The readiness unit test
  does **not**: the AppKit modules/dependencies are macOS-target-gated, so
  `cargo +1.94.0 test` runs it on this Linux host — 1 passed.)
- Reproduction procedure (including how to obtain the port, boot UUID, and
  an isolated runtime via `SLS_RUNTIME_DIR`, plus `sls server status`
  (non-JSON, which prints both `server_id` and `port`; the `--json` variant
  prints the `/v1/server` body, which has no port) or the runtime's
  `server.json`)
  is in the [spike README](../spikes/safe-appkit/README.md#reproduction-on-macos).
- **Minimum macOS support:** the spike's newest API is the SF Symbol image
  factory (macOS 11.0); everything else is older. Spike minimum: macOS 11.
  The product minimum remains a spec/packaging decision for the installed
  companion ticket.

## Exact unsafe obligations (if this route were not available)

For reference, the APIs that *would* require first-party `unsafe` — none of
which the adopted route uses:

- `NSMenuItem::initWithTitle_action_keyEquivalent` and `setAction`:
  `unsafe` selector APIs
  ([NSMenuItem](https://docs.rs/objc2-app-kit/0.3.2/objc2_app_kit/struct.NSMenuItem.html));
  avoided by `new` + `setView`.
- `objc2::define_class!`: expansion contains `unsafe impl ClassType` and
  requires `#[unsafe(super(...))]`/`#[unsafe(method(...))]` markers; needed
  only for delegates/subclasses/actions, none of which this design has
  ([define_class!](https://docs.rs/objc2/latest/objc2/macro.define_class.html)).
- `NSTimer` block constructors: `unsafe`
  ([NSTimer](https://docs.rs/objc2-foundation/latest/objc2_foundation/struct.NSTimer.html));
  replaced by the worker thread + main-queue delivery.
- `performSelectorOnMainThread:`, `MainThreadMarker::new_unchecked`, and
  any `unsafe impl Send` wrapper: replaced by `MainThreadBound`.
- `dispatch2` and `objc2` contain `unsafe` internally; that is third-party
  implementation detail, distinct from the first-party prohibition
  ([desktop approaches](01-desktop-approaches.md)).

## Readiness handoff (demonstrated in isolation)

`crates/sls-server/src/service.rs` (lines ~140–142) writes the readiness
record, newline, and flush before entering its HTTP receive loop, and
`crates/sls-cli/src/application.rs` (lines ~94–103) composes that writer at
`Action::Serve`. The spike's `readiness` module demonstrates the proposed
composition: `ReadinessRelay` is a mechanical `Write` adapter that forwards
every byte and flush unchanged, frames the one complete flushed record, and
notifies an `Announce` listener only after the record is complete. Launch
reactions (desktop-session detection, companion lease, spawn) belong to the
listener's owner, never to `write`/`flush`, so the server's startup receive
loop is never blocked, and the server library gains no AppKit dependency —
the companion runs from the installed executable as a hidden subcommand.
One unit test pins the forwarding/framing/notification behavior — including
that an incomplete record flushed early is **not** announced and that every
`flush()` reaches the inner writer — and **executes and passes on this Linux
host** (the module and its dependencies are std-only and target-gated).

## Remaining unmeasured hypothesis

Whether `winit`/`tao` `EventLoopProxy` user events would also arrive during
nested menu tracking is an unmeasured hypothesis (they are delivered as
application events, which the tracking loop plausibly does not dispatch);
it is no longer relevant, because the adopted dispatch2 route needs no
event-loop framework.

## Conclusion and route for ticket 07

The complete interaction is expressible in safe Rust with
objc2/objc2-app-kit + dispatch2. Ticket 07 should proceed with this stack:
the `MainThreadBound` handoff above as the event-delivery strategy, the
`Presentation` ownership pattern (main-thread authoritative `Arc`,
`into_inner` at shutdown), the readiness relay at the CLI seam, and the
removal/termination sequence on verified stop. The former Swift/AppKit
companion recommendation is **withdrawn**: the spec permits that fallback
only if the safe path is blocked, and it is not. What remains before any
production commitment is the macOS run per the spike README — compile,
link, unit test, and the click/update/stop observations — which this Linux
host cannot perform.
