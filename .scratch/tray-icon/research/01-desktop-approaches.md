# Desktop approaches for the SLS tray

Research for [Which desktop approach can provide the requested tray menu?](../issues/01-desktop-approaches.md).
Sources checked on 2026-12-07; this is a planning recommendation, not an accepted stack decision or
an implemented prototype. The user has confirmed macOS first, the reference's custom header layout,
and automatic appearance with a desktop-session server, disappearing when that server stops.

## Recommendation

Use native AppKit for the macOS presentation: an `NSStatusItem` with an `NSMenu`, whose first item
has a composed `NSView` containing the large SLS image, "sls server", and a green indicator beside
"Running" underneath; put the server version in a separate row. This is a direct fit for Apple's
custom menu-item view API. A popover is available if the desired interaction becomes a small panel,
but the requested informational header does not require one. This recommendation follows from the
API capabilities, rather than a measured comparison of implementations.
[Apple: custom item view](https://developer.apple.com/documentation/appkit/nsmenuitem/view),
[Apple: popovers](https://developer.apple.com/documentation/appkit/nspopover).

Keep this presentation in an automatically launched companion process. A Rust companion can be a
mode of the existing executable; a Swift companion would be another executable. Either keeps the
headless server and numerical engine free of AppKit event-loop ownership. Automatic launch does not
require putting UI in the server process. Session eligibility, launch handoff, duplicate prevention,
and what happens when the original launching client exits still need a lifecycle decision.

For the binding language, prefer a small Rust/AppKit feasibility check before selecting the stack:
compose existing AppKit views without subclassing, keep `unsafe_code = "forbid"`, and prove event
startup, worker-to-main delivery, updates during an open menu, and clean disappearance. The inspected
safe methods make that route credible, but do not prove the entire feature can be implemented with
safe Rust. If it needs unsafe callbacks or subclassing, prefer evaluating a Swift/AppKit companion while
preserving the Rust policy. Do not silently relax the workspace lint or conceal unsafe code in a
new first-party crate. Any FFI-policy change would be a separate explicit decision, not a
recommendation of this report. Swift/AppKit is the strongest alternative when an extra native
build target is acceptable.

## Comparison

| Approach                         | Requested layout                                                                                                                                | Main constraints and fit                                                                                                                                                                   |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `tray-icon` + `muda` + Tao/Winit | Standard icon/text items and a separate status/version row; the public menu item types do not provide the arbitrary two-line header composition | Good initial choice if standard menus are accepted or broader OS support becomes primary. It does not satisfy the confirmed custom-layout requirement by itself.                           |
| Rust + `objc2-app-kit`           | Custom `NSMenuItem.view`, or `NSPopover` with a content view controller                                                                         | Direct macOS match; no web renderer. Main-thread ownership and unsafe API obligations need explicit evaluation.                                                                            |
| Swift + AppKit                   | Same custom menu item or popover                                                                                                                | Direct macOS match using native APIs; another language, toolchain, executable, and packaging path. No Rust FFI is needed if it talks to the server through HTTP.                           |
| SwiftUI `MenuBarExtra`           | Custom arrangement with `.window`; default menu style is a different rendering path                                                             | macOS 13 minimum for this API. Window style is a popover-like window rather than an `NSMenu` item; use AppKit when native menu behavior matters.                                           |
| Tauri + custom webview window    | HTML/CSS can arrange the large image, two text lines, colored dot, and version                                                                  | Capable custom popup, but a webview window has to implement placement, dismissal, focus, and accessibility behavior. Larger dependency surface than the requested native informational UI. |

Capabilities behind the table are documented in
[Muda's item catalogue](https://docs.rs/muda/latest/muda/),
[AppKit custom views](https://developer.apple.com/documentation/appkit/nsmenuitem/view),
[SwiftUI MenuBarExtra](https://developer.apple.com/documentation/swiftui/menubarextra), and
[Tauri window customization](https://v2.tauri.app/learn/window-customization/).
The relative complexity assessment is an engineering inference; no footprint or latency benchmark
was run.

## Rust wrappers and the unsafe boundary

The distinction is between safe standard-menu wrappers and typed AppKit bindings, which contain a
mixture of safe and unsafe APIs. The retrieved documentation identified `tray-icon` 0.28.0,
`muda` 0.22.2, `objc2-app-kit`/`objc2-foundation` 0.3.2, Tao 0.38.0, and Winit 0.30.13.
These are inspected documentation versions, not a selected or lockfile-tested dependency set.

`tray-icon` safely builds and owns an OS tray icon; its menu support reuses Muda. Muda exposes ordinary,
icon, check, predefined, and submenu items. The inspected `MenuItem` API exposes text and enabled
state, not an arbitrary native view. Its `IconMenuItem` is an image plus text item. This establishes
a safe standard-menu route, not a supported custom-header route. Enlarging an image or embedding a
newline in a string does not establish control over the reference's independent columns, baseline,
color, and row geometry.
[TrayIcon API](https://docs.rs/tray-icon/latest/tray_icon/struct.TrayIcon.html),
[Muda MenuItem](https://docs.rs/muda/latest/muda/struct.MenuItem.html),
[Muda IconMenuItem](https://docs.rs/muda/latest/muda/struct.IconMenuItem.html).

Direct typed bindings have more safe support than the phrase "unsafe AppKit FFI" suggests:
`NSMenuItem::new` and `setView`, `NSStatusBar::systemStatusBar` and `statusItemWithLength`,
`NSStatusItem::setMenu`, `NSView::initWithFrame` and `addSubview`, and
`NSTextField::labelWithString` are public safe methods in the inspected APIs. A static composed
header therefore does not inherently require a custom Objective-C class or raw-pointer messaging.
[NSMenuItem](https://docs.rs/objc2-app-kit/0.3.2/objc2_app_kit/struct.NSMenuItem.html),
[NSStatusBar](https://docs.rs/objc2-app-kit/0.3.2/objc2_app_kit/struct.NSStatusBar.html),
[NSStatusItem](https://docs.rs/objc2-app-kit/latest/objc2_app_kit/struct.NSStatusItem.html),
[NSView](https://docs.rs/objc2-app-kit/latest/objc2_app_kit/struct.NSView.html),
[NSTextField](https://docs.rs/objc2-app-kit/latest/objc2_app_kit/struct.NSTextField.html).

However, `NSMenuItem::initWithTitle_action_keyEquivalent` and `setAction` are unsafe selector APIs;
`objc2::define_class!` requires explicit unsafe superclass/method declarations and unsafe protocol
implementations. Even block-based Foundation timers are not an automatic escape:
`scheduledTimerWithTimeInterval_repeats_block` and `timerWithTimeInterval_repeats_block` are unsafe,
with an obligation that the block be sendable. Merely wrapping these calls in a safe first-party
method would still violate the current prohibition on writing unsafe Rust.
[NSMenuItem safety contracts](https://docs.rs/objc2-app-kit/0.3.2/objc2_app_kit/struct.NSMenuItem.html),
[objc2 class-definition safety](https://docs.rs/objc2/latest/objc2/macro.define_class.html),
[NSTimer signatures and safety](https://docs.rs/objc2-foundation/latest/objc2_foundation/struct.NSTimer.html).

A safe event loop can provide startup/wakeups without using a delegate written by SLS, but combining
it with direct AppKit ownership has not been demonstrated here. Treat it as a bounded feasibility
question, not evidence that a high-level library removes all unsafe obligations. No inspected
high-level tray/menu API documented an arbitrary macOS header view. Conversely, the evidence does
not justify declaring every custom AppKit header impossible under `forbid`.

## Event loops, platforms, and open-menu updates

On macOS, `tray-icon` requires an event loop running on the main thread and creation of the icon
on that thread after the loop starts; its docs call out Winit's `StartCause::Init`. Muda also requires
main-thread menu use. Tao documents main-thread loop construction, while Winit exposes a
`!Send`/`!Sync` event loop and an event-loop proxy. Worker HTTP observations should cross a narrow
message boundary; they should never block the UI thread.
[Tray-icon platform notes](https://docs.rs/tray-icon/latest/tray_icon/),
[Muda main-thread notes](https://docs.rs/muda/latest/muda/),
[Tao event-loop construction](https://docs.rs/tao/latest/tao/event_loop/struct.EventLoopBuilder.html),
[Winit event loop](https://docs.rs/winit/latest/winit/event_loop/struct.EventLoop.html).

Apple assigns all drawing of a custom menu item to its view. Its archived guide warns that menu
tracking uses `NSEventTrackingRunLoopMode`: timers that must update while the menu remains open need
that mode. The same guide warns that embedded item views do not receive keyboard events normally.
Keep this header informational, retain useful titles, and verify VoiceOver, keyboard navigation,
appearance, and status changes while open on a real Mac. A normal worker wakeup must not simply be
assumed to execute inside menu tracking.
[Apple: Views in Menu Items](https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/MenuList/Articles/ViewsInMenuItems.html).

Linux is a separate presentation target. The inspected tray-icon docs describe an AppIndicator
backend needing GTK plus AppIndicator libraries and an event loop; its KSNI backend runs a D-Bus
service on a worker and avoids that GTK-loop requirement. Muda's desktop Linux menus use GTK 3 or
GTK 4. Those backends do not promise transmission of an AppKit custom `NSView`. A future Linux
version must choose a standard-menu adaptation or its own popup and verify actual desktop-host
support rather than promise the macOS layout everywhere.
[Tray-icon backend notes](https://docs.rs/tray-icon/latest/tray_icon/),
[Muda features and dependencies](https://docs.rs/muda/latest/muda/).

## Native Swift and Tauri costs

Swift can use the same AppKit custom view/menu APIs, including `NSImageView` and text controls.
SwiftUI `MenuBarExtra` is available from macOS 13; `.window` explicitly supports content laid out as
a popover-like window. An `LSUIElement` app can avoid a Dock icon. A Swift companion avoids Rust FFI
by using the shared server's existing HTTP surface, at the cost of a macOS Swift build and
cross-language integration. Its framework/runtime dependencies are native, not a web renderer;
no assumption about a zero-byte runtime or fixed memory advantage is warranted.
[Apple MenuBarExtra](https://developer.apple.com/documentation/swiftui/menubarextra),
[Apple NSImageView](https://developer.apple.com/documentation/appkit/nsimageview).

Tauri's native menu remains a native menu; custom HTML belongs in a separate webview window. On
macOS it uses system `WKWebView`; on Linux it uses WebKitGTK. Linux prerequisites include WebKitGTK
and tray/GTK packages; macOS development requires Apple development tools. Thus Tauri can reuse web
skills and assets, but adds window/renderer integration for a very small surface. Its tray click
callbacks are unsupported on Linux, and tray rectangle support is platform-specific, so a custom
popup cannot be assumed to anchor and open identically across systems.
[Tauri tray guide](https://v2.tauri.app/learn/system-tray/),
[Tauri tray rectangle API](https://docs.rs/tauri/latest/tauri/tray/struct.TrayIcon.html),
[Tauri webview dependencies](https://v2.tauri.app/reference/webview-versions/),
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

All options need macOS packaging and real desktop validation. A polished distributed macOS helper
needs its own bundle/resource and signing/notarization plan; AppKit bindings alone do not provide
that workflow. Tauri supplies bundling machinery. Swift adds a native target; Rust/AppKit keeps the
Rust build graph but still needs Apple SDK/linking and native assets. No dependency-size or build-time
numbers were measured. Tauri's test guide now documents embedded WebDriver support for macOS;
its direct `tauri-driver` path supports Windows/Linux only. Renderer tests still do not establish
tray placement or native-menu accessibility.
[Apple distribution](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases/),
[Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution),
[Tauri bundling](https://v2.tauri.app/distribute/macos-application-bundle/),
[Tauri desktop testing](https://v2.tauri.app/develop/tests/webdriver/).

## SLS boundaries and remaining proof

[ADR-0006](../../../docs/adr/0006-cli-first-class-frontend.md) makes the automatically started shared
server independent of CLI/browser lifetime. The tray should be another client, scoped to the local
server and desktop session. [Discovery](../../../crates/sls-server/src/discovery.rs), lines 64–95,
already probes health and compares UUIDs; absence/refusal differs from malformed responses and
other failures. [Server status](../../../crates/sls-cli/src/application.rs), line 118, composes
discovery with server information. [GET /v1/server](../../../crates/sls-server/src/service.rs),
line 414, supplies `server_version` and `server_id`.
[HttpClient](../../../crates/sls-server/src/lib.rs), line 86, bounds each exchange to one second.
Reusing those contracts is preferable to a separate tray-side definition of "Running" or a version
compiled into a potentially mismatched companion. The tray still needs a defined observation
interval, stale/error presentation, and a policy for following a restarted server; those are not
resolved by desktop libraries.

The companion needs its own single-instance claim: server startup locks do not automatically
prevent duplicate UI clients. On server stop it should remove its icon and terminate without
owning server shutdown. Server startup should select desktop launch only in the appropriate session;
headless startup must remain usable without GUI runtime initialization. These are architectural
recommendations for the lifecycle ticket, not claims about existing behavior.

[Cargo.toml](../../../Cargo.toml), line 23, forbids unsafe code. An unsafe first-party native adapter
would require an explicit policy decision. Third-party dependencies containing unsafe internally
are a different question from writing it in SLS. Keep all framework calls at a narrow desktop
boundary; EO still governs construction, resource acquisition, contracts, mutation, and failures.
Library examples with global state, interior mutability, heavy constructors, or `unwrap` are API
illustrations, not exemptions from [SLS EO rules](../../../docs/standards/elegant-objects.md).

Before implementation is called ready, use
[Can the native menu preserve the project's unsafe-code prohibition?](../issues/05-native-boundary-feasibility.md)
to prove the complete safe-Rust event path or evaluate the Swift fallback. Verify the custom view
and status updates on macOS, decide minimum macOS and
packaging, and specify session launch and duplicate prevention. Existing Linux checks and a macOS
Rust CI job cannot certify the visual menu. No source, tests, build files, or tooling were changed
by this research.
