# 02: Open a project through the shared local server

**What to build:** Run sls in a directory and see that project's initially empty job table in the TUI, backed by an automatically started or discovered local server and a documented external API.

**Blocked by:** [01: Align the CLI scaffold with contributor rules](01-align-cli-scaffold-with-contributor-policy.md).

**Status:** ready-for-agent

- [ ] A plain invocation opens the minimal monitor TUI for the current project; no separate server launch or TUI parameter editor is required.
- [ ] The server listens on loopback, exposes versioned health/project/job-list behavior and an OpenAPI contract, and keeps the engine free of HTTP and terminal dependencies.
- [ ] Subsequent and concurrent invocations discover one shared server for the user, with clear behavior for stale discovery records and startup failure.
- [ ] Closing the TUI leaves the server alive; an explicit shutdown operation terminates it. Tests own their server lifecycle and isolate discovery from the real user environment.
- [ ] Different selected directories retain distinct project identities, and an external HTTP client observes the same project/job-list contract as the TUI.
- [ ] Process/API tests demonstrate startup, reuse, concurrent launch, project selection, and shutdown; the complete local pipeline passes.

First service/client tracer bullet; no invented numerical workload or fake simulation result.

- [ ] **Unit tests:** cover public project-identity and discovery-record behavior, including invalid/stale records, with isolated inputs.
- [ ] **Integration tests:** use real local HTTP/process resources to verify health, project selection, an empty job collection, startup/reuse, and shutdown without sharing the real user server.

- [ ] **Smoke tests:** evolve the current launch check into bounded shared-server/TUI readiness in an isolated project, verifying health and owned shutdown without leaving an interactive process blocked.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
