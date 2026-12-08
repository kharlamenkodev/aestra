# How should SLS provide a tray icon and server status menu?

Label: wayfinder:map

## Destination

Reach an implementation-ready architecture recommendation for an SLS tray icon that opens a menu
containing an SLS icon, the label "sls server", server status with a green indicator when running,
and the SLS version. Use the supplied macOS reference to investigate the presentation options.

## Notes

This effort plans the feature; it does not implement it. Use Wayfinder, grilling, and domain-modeling
for decisions and research for external evidence. Product choices belong to the user; recommendations
and unanswered questions are not accepted decisions.

The [feature specification](spec.md) synthesizes the conversation for implementation planning. It
preserves the native feasibility gate and identifies the recommendations that remain unconfirmed;
its publication does not resolve this map's open tickets.

Follow the [local Markdown tracker](../../docs/agents/issue-tracker.md). Research findings live here,
linked from their ticket; no external tracker, remote branch, or PR is required for these local
planning artifacts. The screenshot is attached to the originating BB conversation.

Read [CONTRIBUTING.md](../../CONTRIBUTING.md), the
[EO policy](../../docs/standards/elegant-objects.md), the
[testing policy](../../docs/standards/angry-tests.md),
[development guide](../../docs/development.md),
[specification](../initial-sls/spec.md), and [glossary](../../GLOSSARY.md).
[ADR-0006](../../docs/adr/0006-cli-first-class-frontend.md) supersedes ADR-0003: the CLI and browser
are co-equal clients of a shared, automatically started, loopback server. A tray introduces a new
desktop surface; preserve engine independence and explicitly discuss any lifecycle change.

The user confirmed macOS first and a custom layout matching the reference's large icon, two-line
server/status header, and version row. The user also confirmed automatic appearance on a desktop
session, with the icon following the server's lifetime and headless use preserved. These inputs are
recorded in the corresponding tickets; technology and lifecycle mechanics remain open.

## Decisions so far

- [Which desktop approach can provide the requested tray menu?](issues/01-desktop-approaches.md): native AppKit fits the custom macOS header; safe Rust integration needs proof, with a Swift companion as the preferred fallback.

## Not yet specified

Packaging and desktop-session launch details depend on the lifecycle mechanics. The minimum menu's
exact dimensions, icon artwork, accessibility behavior, and final macOS verification path depend
on the native-boundary feasibility result. Promote these into tickets when their questions become
precise. Native callback feasibility is already a concrete question and has its own task ticket.

## Out of scope

Implementing the tray in this planning effort; update checks, settings, quit commands, submenus, job
controls, charts, new radio behavior, and changes to the numerical engine. The reference's extra
menu actions and second product version are not requested SLS features.
