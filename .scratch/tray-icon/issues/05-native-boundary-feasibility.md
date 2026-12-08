# Can the native menu preserve the project's unsafe-code prohibition?

Label: wayfinder:task
Type: task
Mode: AFK when a macOS development session is available
Status: open
Parent: ../map.md
Blocked by: 01

## Question

Use a disposable macOS feasibility spike to establish whether Rust AppKit bindings can provide the
complete minimum interaction under the existing `unsafe_code = "forbid"` rule: create the status
item on the main thread, open a custom-view menu on click, update status/version from a worker,
and remove the item and exit on verified server stop. Safe view-construction methods alone do not
prove that callbacks, event delivery, or lifecycle integration can meet this rule.

Keep the experiment outside product source. Record binding versions, compilation results, manual
UI observations, ownership and cleanup, and the precise APIs that require unsafe if the attempt
fails. Do not weaken workspace policy or assume a framework exemption. If the safe path is blocked,
compare a small native Swift companion boundary and bring that tradeoff back to the user before
settling the implementation stack. A Linux-only inspection cannot verify macOS UI behavior.
