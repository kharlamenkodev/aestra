# Proposed SLS tray architecture

This is a recommendation for discussion, not an accepted implementation decision. The user has
confirmed macOS first, the reference's custom header layout, and automatic appearance for the
server's lifetime in a desktop session. The requested contents are the SLS icon, "sls server",
status with a green indicator when running, and one SLS version row.

## Native presentation

Prefer an AppKit status item with an attached native menu. A custom menu-item view can contain
the large icon and two-line server/status header; a separator and version row complete the menu.
Apple explicitly supports replacing a menu item's drawing with a custom
[NSMenuItem view](https://developer.apple.com/documentation/appkit/nsmenuitem/view).
There is no need to introduce a webview just to render these contents. Match the reference's
structure while letting macOS supply menu placement and system appearance.

The [desktop approach research](research/01-desktop-approaches.md) compares alternatives and the
native boundary's limitations. Rust AppKit bindings are the first candidate; the
[native-boundary feasibility task](issues/05-native-boundary-feasibility.md) must establish the
complete event-delivery and lifecycle path under the existing unsafe prohibition. Safe label/view
methods are insufficient evidence. A small Swift companion is an alternative if safe Rust cannot
provide the complete interaction without a policy change.

## Process and responsibility boundaries

Prefer an automatically launched companion process. It may be another mode of the same executable
if the selected native integration permits that packaging; this does not require another service.
Keep the existing server headless and independently usable. Reserve the companion's main thread
for native UI work, and use a worker for bounded discovery and HTTP observations. The server and
numerical engine receive no menu-rendering responsibilities.

Reuse these existing seams rather than inventing a second server registry or status protocol:

- [Discovery::live_record](../../crates/sls-server/src/discovery.rs) probes readiness and verifies
  the registered server's boot identity. Preserve its distinction between absence and errors.
- [The CLI status operation](../../crates/sls-cli/src/application.rs) already observes the service
  without starting it, then requests server information.
- [The HTTP service](../../crates/sls-server/src/service.rs) exposes `/v1/health` and `/v1/server`;
  the latter carries the running server's version and identity.

Ordinary tray refreshes must discover only. Calling `LocalService::connect` in a refresh would
restart a deliberately stopped server. Server startup can request the companion after readiness,
subject to desktop-session detection and a companion-specific singleton lease. Existing startup
and service locks have other owners and do not establish a tray singleton.

The exact launch, stop, restart, duplicate-start, and native-error mechanics belong to the
[lifecycle decision](issues/03-lifecycle-and-status.md). Recommend keeping tray failure independent
of server readiness, with an observable diagnostic, and removing the tray after a verified server
stop. A transient probe error must not fabricate healthy status or be confused with a proven stop.

## Objects and observations

Use narrow contracts for observing the shared service, presenting its status, and owning the
desktop session. Constructors only bind dependencies; starting processes, acquiring leases,
probing HTTP, and creating UI resources happen through explicit behavior. Own native resources
and leases for deterministic release. Keep framework-required mutation inside the OS boundary,
and pass immutable observations from the worker to the UI. Do not copy toolkit examples' global
registries, mutable domain state, or constructor side effects.

Recommend green only after verified server readiness, independently of whether a Job is executing.
Use the running server's version from `/v1/server` for the one requested version row, checking
boot identity across the observation so a restart cannot mix one server's health with another's
version. These status and version semantics still need confirmation in the lifecycle decision.

## Verification before implementation is accepted

First establish native feasibility on macOS, including click-to-open, updates while the menu is
open, dismissal, and release on server stop. Verify keyboard and accessibility behavior and
light/dark appearance with the eventual SLS artwork. This Linux investigation does not establish
macOS runtime correctness.

Implementation checks should exercise public observation and process behavior: readiness/identity,
unavailable and malformed discovery, version changes across server restart, duplicate companion
launch, shutdown, and preserved headless use. Use real local resources and focused contractual
fakes according to the EO/Angry Tests policies. After the final implementation edit, run the full
local `mise run ci`; native platform verification supplements that mandatory gate.
