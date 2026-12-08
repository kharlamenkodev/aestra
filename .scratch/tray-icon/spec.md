# SLS menu bar icon and server status menu

Status: ready-for-agent

Synthesized from the tray-icon discussion and Wayfinder investigation on 2026-12-07. The user
confirmed macOS first, the reference's custom layout, and automatic appearance for the server's
lifetime in a desktop session, with headless operation preserved. Publishing this specification
does not implement the feature or establish native integration feasibility.

## Problem Statement

An SLS user cannot see whether the local server is running from the macOS menu bar. Checking server
status and version requires opening another SLS surface. The user wants a small, recognizable menu
bar presence that exposes those facts on click, following the supplied reference's visual structure.

## Solution

Show an SLS menu bar icon automatically when the local SLS server starts in a macOS desktop session.
Clicking the icon opens a compact native menu containing:

- A large SLS icon beside the label **sls server**.
- A second line beneath the label showing a green status indicator and **Running** when the server
  is verified ready.
- A separate row showing the SLS version.

Use the reference's large-icon header, two-line text arrangement, and separated version row. The
reference's Rex branding and additional actions are not SLS requirements. The icon disappears when
the server stops. Existing CLI and browser workflows continue to use the same shared server, and
headless operation remains available.

### Selected logo — C3

The user selected **C3 — Angular**: the four rounded, staggered array tiles paired with a bold,
angular SLS wordmark. Preserve the symbol's geometry and the wordmark's heavy strokes and chamfered
corners when preparing production assets. This selection specifies the lettering style, not a
verified font family.

![Selected C3 logo reference: array symbol with bold angular SLS lettering](assets/sls-logo-c3-reference.png)

The attached concept board is the visual reference. Its "C3 — Angular" caption and bottom light/dark
preview strips are presentation aids and are not part of the logo.

## User Stories

1. As an SLS user on macOS, I want an SLS icon in the menu bar, so that I can recognize the local server's presence without opening the browser.
2. As an SLS user, I want the icon to appear automatically when the local server starts in my desktop session, so that I do not have to launch a separate status application manually.
3. As an SLS user, I want automatic appearance to work with existing server startup workflows, so that the menu bar feature fits how I already use SLS.
4. As an SLS user, I want a single icon when several clients discover the same server, so that repeated client launches do not clutter the menu bar.
5. As an SLS user, I want clicking the icon to open its menu, so that status and version are immediately available.
6. As an SLS user, I want a large SLS icon in the menu header, so that I can recognize the application as in the reference.
7. As an SLS user, I want the header to say "sls server", so that I know which component the menu describes.
8. As an SLS user, I want the status beneath the server label, so that I can scan the two-line header quickly.
9. As an SLS user, I want a green indicator beside "Running" when the server is ready, so that its availability is clear at a glance.
10. As an SLS user, I want text as well as color to communicate status, so that I can understand it without relying on the green indicator alone.
11. As an SLS user, I want the SLS version in a separate row, so that I can identify the software version quickly.
12. As an SLS user, I want the displayed version to describe the server whose status is shown, so that a mismatched desktop component does not mislead me.
13. As an SLS user, I want an idle ready server to remain "Running", so that server availability is not confused with whether a Job is executing.
14. As an SLS user, I want the icon to disappear after the server stops, so that an absent server is not presented as available.
15. As an SLS user, I want a restarted server to have the correct status and version, so that the menu does not retain information from a previous server instance.
16. As an SLS user, I want an uncertain or failed status check to avoid claiming healthy operation, so that I can trust the green indicator.
17. As an SLS user, I want a temporary status-check failure to be distinguished from a confirmed server stop, so that the tray does not disappear on an unproven assumption.
18. As an SLS user, I want opening and dismissing the menu to leave the server and its Jobs running, so that inspecting status has no effect on work.
19. As an SLS user, I want the menu to remain responsive during a slow status check, so that the desktop interaction does not hang.
20. As an SLS user, I want visible status to remain accurate while the menu is open, so that leaving it open does not preserve a stale healthy display.
21. As an SLS user, I want the menu to follow normal macOS placement and dismissal behavior, so that it feels familiar.
22. As an SLS user, I want the icon, text, and status to remain legible in light and dark appearances, so that I can use my normal desktop settings.
23. As an SLS user using assistive technology, I want the server label, status, and version to be understandable, so that the custom header remains accessible.
24. As an SLS user, I want the menu limited to the requested information, so that settings, update checks, and controls do not complicate this first version.
25. As a CLI user, I want status observation to leave a deliberately stopped server stopped, so that the desktop feature does not undo shutdown.
26. As a headless SLS user, I want existing server and CLI operations to work without initializing a desktop UI, so that GUI availability is not a prerequisite.
27. As an SLS user, I want a tray initialization failure to leave the server usable, so that a presentation problem does not interrupt computation.
28. As an SLS maintainer, I want tray launch failures to retain a useful diagnostic, so that a missing icon can be investigated.
29. As an SLS maintainer, I want server status to reuse existing discovery and HTTP contracts, so that different clients do not invent conflicting definitions of readiness.
30. As an SLS maintainer, I want native UI concerns isolated from the numerical engine, so that desktop integration cannot change scientific behavior.
31. As an SLS maintainer, I want the implementation to preserve the project's Rust safety and object-design rules, so that native integration does not introduce an implicit exemption.
32. As an SLS maintainer, I want native menu behavior verified on macOS, so that passing headless checks is not mistaken for visual acceptance.

## Implementation Decisions

### Confirmed product scope

- Target macOS first. Linux and Windows tray support is outside this increment; existing headless
  workflows remain usable on their supported platforms.
- Match the reference's custom layout: a large SLS image beside a two-line server/status header,
  followed by a visually separated version row. Use exactly the label "sls server".
- Include one SLS version row and the requested status information. Do not copy the reference's
  extra product version, disclosure arrow, submenus, or menu commands.
- Automatically show the icon for a local server in a desktop session and remove it when that
  server stops. The user is not required to launch a tray application manually.
- Scope the display to the shared local server rather than a Project or individual Job. Preserve
  the CLI and browser as existing clients under ADR-0006.
- Use the selected C3 array symbol and angular SLS wordmark as the logo direction. The status
  indicator remains separate from the logo.

### Existing architecture and contracts to preserve

- Reuse per-user server discovery, boot identity, readiness probing, and existing server information.
  A registration file alone does not establish that a server is ready.
- The existing health operation reports readiness and boot identity. The existing server-information
  operation reports server version and identity. No new HTTP route or simulation schema is required
  by the requested display.
- Keep server availability distinct from Job execution. Observing status must not create Projects,
  submit or cancel Jobs, access Results, or restart a deliberately stopped server.
- Preserve headless startup and shared-server operation independently of the desktop UI. Closing a
  menu or losing the desktop component must not terminate the server or its Jobs.
- Keep numerical behavior and the numerical engine independent of native menus, server transport,
  and client presentation.
- Follow the repository's EO and Angry Tests policies. Constructors bind collaborators without
  acquiring resources or starting processes. OS effects have explicit ownership and contracts;
  framework examples do not justify global state or mutable domain objects.
- Preserve the Rust unsafe-code prohibition. Selecting a native binding does not authorize a lint
  suppression, policy change, or unsafe first-party adapter.

### Native integration gate

- Establish the complete minimum native interaction on macOS before committing to a binding stack:
  status-item creation, click-to-open, the custom header and version row, delivery of observations
  to the UI, updates during menu tracking, and deterministic removal on server stop.
- The research found safe Rust APIs for composing native views, but has not demonstrated the complete
  callback and lifecycle path under the unsafe prohibition. Do not report that path as verified.
- Resolve the binding and desktop-launch mechanics using the recorded Wayfinder evidence. The
  recommendations below are inputs to that decision, not additional user-confirmed choices.

## Testing Decisions

### Confirmed testing boundaries

The user confirmed these boundaries during specification synthesis: "Yes, use those boundaries."
Use the existing process and HTTP interfaces for startup/status/shutdown behavior, supplemented by
focused native macOS checks for appearance and interaction.

1. **Existing process boundary with public HTTP observations.** Prefer the real executable and
   shared-service workflows to establish automatic tray launch, reuse rather than duplication,
   non-starting status observation, server stop/restart behavior, failure isolation, and preserved
   headless operation. Use existing discovery and public health/server-information contracts to
   establish which server and version the desktop component observes. A bounded local HTTP fixture
   may supply identity changes, slow replies, and failures that are difficult to produce reliably
   through a real server. Exercise those outcomes through the companion's external behavior rather
   than tests of private parsing or polling helpers.
2. **Focused native macOS acceptance boundary.** Use the actual menu bar item and menu to verify
   click-to-open, custom header arrangement, one version row, status text and color, normal menu
   dismissal, responsiveness, changes while open, and disappearance after server stop. Check light
   and dark appearance, keyboard interaction, and accessibility. An actual macOS desktop session
   is required for these observations; a Linux build or HTTP test cannot establish them.

### What makes a good test

- Assert public behavior and observable outcomes, not private type structure, native method-call
  sequences, poll counts, log wording, or the choice of binding library.
- Prefer the existing process seam to introducing a separate low-level suite. The native acceptance
  checks cover the presentation that process and HTTP observations cannot establish; they do not
  duplicate scientific or general server tests.
- Include adversarial cases that distinguish the intended display from plausible mistakes: stale
  registration, mismatched boot identity, server replacement between health and version checks,
  unavailable service, malformed responses, and a slow or failed check. Verify that errors cannot
  produce a fabricated healthy display or trigger service startup.
- Test lifecycle effects explicitly: concurrent client startup does not create multiple icons;
  normal server shutdown removes the icon; a desktop failure leaves the server usable; headless
  operations do not require a graphical session.
- Follow the established process/HTTP fixture discipline: owned local resources, isolated runtime
  storage, bounded execution, event-based synchronization, and specific assertion diagnostics.
  Keep tests independent of the Internet and apply EO rules to fixtures as well as product code.
- Prior art is the existing real-executable startup/reuse/shutdown coverage, discover-only CLI
  status behavior, and server HTTP tests. Native menu acceptance is the additional boundary this
  feature needs; browser component tests do not establish native menu behavior.
- After the final source, test, fixture, build, or tooling edit, run the complete local `mise run ci`.
  Report the actual result and any failed stage. Review EO/Angry Tests compliance separately and
  record native macOS evidence separately; an automated pass certifies neither by itself.

## Out of Scope

- Linux and Windows tray implementations in this increment.
- Settings, update checks, quit or shutdown commands, startup toggles, browser-opening actions,
  disclosure arrows, submenus, and copying version information.
- Project selection, Scenario browsing, Job controls, progress displays, charts, or Result access.
- A second product-version row or a tray-specific status API.
- Login auto-start, an always-resident application when the server is stopped, or changes to the
  server's existing per-boot lifecycle.
- A full desktop shell or moving the browser UI into a webview.
- Any change to scientific assumptions, the numerical engine, scheduling, persistence, or existing
  server shutdown semantics.
- Relaxing safety, design, or test policies to accommodate a native framework.
- Implementing the feature as part of publishing this specification.

## Further Notes

### Recommended approach and decisions still open

The investigation recommends an automatically launched companion process using a native AppKit
status item and a menu with a custom header view. Keep the companion's main thread for native UI
work, use bounded worker observations, pass immutable observations to the presentation boundary,
and own the native resources and a companion-specific singleton lease explicitly. The existing
server startup and service leases have different owners and do not provide tray singleton behavior.

Rust AppKit bindings are the first candidate for a disposable feasibility spike. If the full safe
interaction is blocked, evaluate a small Swift/AppKit companion before choosing the stack. A Swift
companion introduces another executable and build target; it is an alternative to evaluate, not an
approved change to the project's Rust runtime direction. Standard tray/menu wrappers do not supply
the requested custom header by themselves; a webview-based shell adds machinery beyond this surface.

Recommended status semantics are to show green only after verified readiness and to display the
running server's version, matching boot identity across both observations. On a transient error,
show an honest unavailable/unknown state rather than a healthy claim; do not equate every probe
error with a proven stop. These precise semantics, including error text and recovery, remain part
of the lifecycle decision rather than previously confirmed copy.

Before final implementation, settle desktop-session detection, automatic launch handoff and
singleton ownership, observation timing, stop-versus-restart handling, and diagnostics when native
initialization fails. Resolve minimum macOS support, production exports of the selected C3 artwork,
and the development packaging needed to launch the companion. Do not infer signing/notarization or
marketplace distribution requirements from the menu reference.

The `ready-for-agent` status authorizes work against this feature contract, starting with the native
feasibility gate and recorded decisions. Native feasibility and macOS UI behavior remain unverified;
the binding stack remains undecided. The testing boundaries above are user-confirmed. Retain the
Wayfinder tickets as decision history; do not mark unresolved choices resolved merely because a
spec exists.

### References

- [Wayfinder map](map.md).
- [Proposed architecture](recommendation.md).
- [Desktop approach research and primary sources](research/01-desktop-approaches.md).
- [Platform and presentation decision](issues/02-platform-and-presentation.md).
- [Lifecycle and status decision](issues/03-lifecycle-and-status.md).
- [Architecture and validation decision](issues/04-architecture-and-validation.md).
- [Native-boundary feasibility task](issues/05-native-boundary-feasibility.md).
- [Domain glossary](../../GLOSSARY.md).
- [Accepted CLI and shared-server architecture](../../docs/adr/0006-cli-first-class-frontend.md).
- [Original specification and numerical-engine boundary](../initial-sls/spec.md).
- [Development and verification policy](../../docs/development.md).

The visual reference is the Rex Server menu screenshot attached to the originating conversation.
The user's explicit choices add this desktop surface to the historical interface scope while
preserving the accepted shared-server architecture. No prototype was built during the investigation.
