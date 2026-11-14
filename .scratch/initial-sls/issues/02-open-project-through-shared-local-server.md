# 02: Open a project through the shared local server

**What to build:** Run sls in a directory and see that project's initially empty job table in the TUI, backed by an automatically started or discovered local server and a documented external API.

**Blocked by:** [01: Align the CLI scaffold with contributor rules](01-align-cli-scaffold-with-contributor-policy.md).

**Status:** completed; all acceptance criteria verified and independent Kimi re-review accepted. Parent integration is pending.

- [x] A plain invocation opens the minimal monitor TUI for the current project; no separate server launch or TUI parameter editor is required.
- [x] The server listens on loopback, exposes versioned health/project/job-list behavior and an OpenAPI contract, and keeps the engine free of HTTP and terminal dependencies.
- [x] Subsequent and concurrent invocations discover one shared server for the user, with clear behavior for stale discovery records and startup failure.
- [x] Closing the TUI leaves the server alive; an explicit shutdown operation terminates it. Tests own their server lifecycle and isolate discovery from the real user environment.
- [x] Different selected directories retain distinct project identities, and an external HTTP client observes the same project/job-list contract as the TUI.
- [x] Process/API tests demonstrate startup, reuse, concurrent launch, project selection, and shutdown; the complete local pipeline passes.

First service/client tracer bullet; no invented numerical workload or fake simulation result.

- [x] **Unit tests:** cover public project-identity and discovery-record behavior, including invalid/stale records, with isolated inputs.
- [x] **Integration tests:** use real local HTTP/process resources to verify health, project selection, an empty job collection, startup/reuse, and shutdown without sharing the real user server.

- [x] **Smoke tests:** evolve the current launch check into bounded shared-server/TUI readiness in an isolated project, verifying health and owned shutdown without leaving an interactive process blocked.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

## Implementation evidence

See [the implementation report](../02-implementation-report.md) for the exact changed files, full
pipeline output, metrics, acceptance evidence and standards review. The final local pipeline passed
all 18 stages with 131 tests after independent-review corrections; no acceptance is claimed for later numerical/job tickets.

## Independent review completion

The coordinating parent confirmed Kimi re-review completion in @thread:thr_34yrwnyxgi: all original
hard findings and all eight correction requests are resolved, with no new hard violations or acceptance
blockers. Re-review used two direct passes; no parallel-review claim is made. The implementation
report records the remaining nonblocking limitations. Commit and integration follow the parent's
sequence; this worktree does not modify main or start ticket 03.
