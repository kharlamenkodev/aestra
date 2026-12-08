# Which desktop approach can provide the requested tray menu?

Label: wayfinder:research
Type: research
Status: resolved
Assignee: tray-desktop-research
Parent: ../map.md
Blocked by: none

## Question

Compare direct macOS AppKit integration from Rust, Rust tray/menu libraries, and a Tauri/webview
shell using primary sources. Which supports a large icon with a two-line server/status header and
a version row, and what are the tradeoffs in event-loop ownership, unsafe FFI, build dependencies,
platform support, packaging, testing, and maintenance?

Assess fit with a Rust workspace that forbids unsafe code, has a headless shared server and CLI,
and applies EO at framework boundaries. Distinguish a standard menu from an AppKit custom item view
or popover; do not assume the reference must be recreated pixel for pixel. Include native Swift
as an alternative boundary and explain its build/runtime cost. Do not select a final stack on the
user's behalf.

## Answer

Native AppKit best fits the confirmed macOS custom layout: an `NSStatusItem` menu with a custom
header view and a separate server-version row, hosted by an automatically launched companion.
Standard `tray-icon`/Muda items are suitable if a standard menu becomes acceptable; they do not
expose the requested arbitrary header.

Typed `objc2-app-kit` has safe view-composition APIs, but selectors, class/delegate definitions,
and Foundation block timers have unsafe obligations. Preserve the current Rust prohibition until
a complete safe event path is demonstrated; otherwise evaluate a Swift/AppKit companion. A
change to the unsafe policy would be a separate explicit decision, not this recommendation. Tauri can render a custom popup but adds a webview
and window behavior beyond this small surface.

See [Desktop approaches for the SLS tray](../research/01-desktop-approaches.md) for primary sources,
platform/build/testing tradeoffs, and remaining feasibility questions. This resolves the research
question; it does not select the final binding language on the user's behalf.
