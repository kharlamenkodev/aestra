# 10: Queue and cancel sweep jobs

**What to build:** Submit multiple sweeps, observe one executing job and queued work, and cancel queued or executing jobs from the API and monitor TUI.

**Blocked by:** [06: Run validated antenna angular sweeps](06-run-validated-antenna-angular-sweeps.md).

**Status:** ready-for-agent

- [ ] Record queue ordering, terminal outcomes, cancellation/completion race semantics, and the policy for exposing partial sweep results before implementing those behaviors.
- [ ] At most one job executes at a time; additional submissions remain observable and do not block unrelated status/result requests.
- [ ] Queued cancellation prevents execution; executing cancellation is cooperative at documented boundaries and leads to a truthful terminal result without claiming a full completed sweep.
- [ ] The TUI cancellation action uses the same public API available to external clients; disconnecting a client does not itself cancel work.
- [ ] Controlled fixture objects reproduce races and long-running observations without arbitrary sleeps or production-only test hooks.
- [ ] Core numerical results remain unchanged and the complete local pipeline passes.

Operational vertical slice; does not depend on completion of the propagation model.

- [ ] **Unit tests:** exercise the public job-state/cancellation contract for queued, executing, completed, and cancellation-race outcomes using controlled collaborators.
- [ ] **Integration tests:** drive multiple jobs through HTTP, demonstrate one executing worker, cancel queued/running work, and verify terminal/partial-result semantics and continued status responsiveness with event-based synchronization.

- [ ] **Smoke tests:** cancel one controlled small workload through the public client/API and observe the promised terminal outcome within the readiness budget.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
