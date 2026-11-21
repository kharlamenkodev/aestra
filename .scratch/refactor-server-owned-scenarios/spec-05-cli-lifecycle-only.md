# Spec 05: CLI lifecycle only

**Status:** ready-for-agent

**Scope:** Item 5 of `.scratch/refactor-server-owned-scenarios/plan.md`. Terms follow
`GLOSSARY.md`; decisions follow `docs/adr/0003-browser-sole-surface-cli-lifecycle.md`.

## Problem Statement

The CLI still offers `sls run` (config submission), `sls export`, the TUI monitor, and tick
streaming, in addition to `sls ui` and `sls server shutdown`. With server-owned scenarios and
server-side CSV results, the headless submission/export paths are no longer needed and the browser
is the sole user surface.

## Solution

Reduce the CLI to `sls ui` (discover or start the server and open the browser) and
`sls server shutdown` (lifecycle). Remove `sls run`, `sls export`, the TUI monitor, and client-side
tick streaming.

## User Stories

1. As a user, I want `sls ui` to discover or start the server and open the browser, so that the
   browser is my entry point.
2. As a user, I want `sls server shutdown` to stop the shared server, so that I can manage its
   lifecycle.
3. As a user, I want `sls run`, `sls export`, and the TUI monitor to be gone, so that there is one
   surface.
4. As a user, I want the server to still auto-start or be discovered by `sls ui`, so that opening the
   UI needs no manual setup.

## Implementation Decisions

- **Lifecycle only.** Keep `sls ui` and `sls server shutdown`; remove `sls run`, `sls export`, the TUI
  monitor, and client-side tick streaming.
- **Discovery retained.** The server discovery/startup used by `sls ui` stays; only the submission,
  export, and streaming surfaces are removed.

## Testing Decisions

- **Primary seam — the CLI executable.** Assert `sls ui` opens the browser and `sls server shutdown`
  stops the server, and that the removed commands are absent or error cleanly.
- **What makes a good test.** Assert user-visible behavior — the retained commands work and the
  removed commands are gone — never internal CLI plumbing.
- **Prior art.** The existing CLI smoke and e2e tests and their fixtures.

## Out of Scope

- Server-side CSV results (plan item 2).
- Removing the legacy input path (plan item 3).
- The UI catalog fetch and submit-by-id (plan item 4).
- The milestone E2E rewrite and docs rewrite (plan item 6).

## Further Notes

- The CLI's only remaining purpose is to launch the browser and manage the server; all simulation
  work happens through the browser and the server.
