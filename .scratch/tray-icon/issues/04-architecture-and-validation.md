# What module boundaries and validation make the tray ready to implement?

Label: wayfinder:grilling
Type: grilling
Status: open
Parent: ../map.md
Blocked by: 02, 03, 05

## Question

Given the accepted presentation and lifecycle, agree on the minimum crate/process boundary,
contract-based objects, immutable status observations, UI-thread handoff, resource ownership, and
error reporting. Identify any conflict between the selected framework and the workspace's unsafe
or EO rules before implementation; do not create an implicit framework exemption.

Choose focused public-boundary checks for verified readiness, unavailable/error status, version
identity, duplicate startup, and shutdown behavior. Identify what needs actual macOS UI validation
and how to keep Linux CI and headless workflows usable. Record implementation acceptance criteria
without changing source or tooling. A later implementation must run the final local `mise run ci`.

## Comments

The [proposed architecture](../recommendation.md) captures the repository investigation and the
current recommendation as input to this decision. Its process, status, and object boundaries are
proposals until this ticket and its prerequisites are resolved.
