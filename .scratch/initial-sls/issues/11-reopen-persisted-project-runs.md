# 11: Reopen persisted project runs

**What to build:** Close clients, restart the server, and reopen the same project to inspect completed run records and results with their original resolved inputs.

**Blocked by:** [10: Queue and cancel sweep jobs](10-queue-and-cancel-sweep-jobs.md).

**Status:** completed and independently Kimi-accepted in the separate worktree; complete local pipeline passed; parent commit/integration pending

- [x] Before durable execution is implemented, record the chosen behavior for unfinished jobs after restart and reconcile it with the agreed cancellation/partial-result contract; automatic computation resumption remains out of scope.
- [x] Persist completed results, immutable resolved configuration, model/specification/reference identifiers, and relevant run metadata independently of later source-configuration edits.
- [x] The API and TUI distinguish persisted completed results from unfinished/interrupted/failed work according to the recorded contract; malformed records produce useful failures.
- [x] Project directories remain isolated even when multiple clients share one server, and reopening one project never substitutes another project's results.
- [x] Process/API checks exercise client closure, service restart, stale discovery recovery, and project isolation using owned temporary resources.
- [x] The complete local pipeline passes.

Durable-job policy is an explicit deliverable, not an assumed recovery strategy.

- [x] **Unit tests:** cover public run-record/snapshot validity and version/error behavior, including invalid or incomplete records, without testing private persistence helpers.
- [x] **Integration tests:** use real temporary project stores and service restarts to verify immutable resolved inputs, completed results, unfinished-job policy, and isolation between projects.

- [x] **Smoke tests:** reopen one completed result after an owned server restart in a temporary project; detailed recovery/isolation cases remain integration tests.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

Implementation and evidence: [report](../11-implementation-report.md), [chosen recovery contract](../11-operational-contract.md), [independent acceptance](../11-kimi-accepted.txt). Parent commit/integration remain pending.
