# 10: Queue and cancel sweep jobs

**What to build:** Submit multiple sweeps, observe one executing job and queued work, and cancel queued or executing jobs from the API and monitor TUI.

**Blocked by:** [06: Run validated antenna angular sweeps](06-run-validated-antenna-angular-sweeps.md).

**Status:** complete; independently Kimi-accepted; parent-authorized commit; parent integration pending

- [x] Record queue ordering, terminal outcomes, cancellation/completion race semantics, and the policy for exposing partial sweep results before implementing those behaviors.
- [x] At most one job executes at a time; additional submissions remain observable and do not block unrelated status/result requests.
- [x] Queued cancellation prevents execution; executing cancellation is cooperative at documented boundaries and leads to a truthful terminal result without claiming a full completed sweep.
- [x] The TUI cancellation action uses the same public API available to external clients; disconnecting a client does not itself cancel work.
- [x] Controlled fixture objects reproduce races and long-running observations without arbitrary sleeps or production-only test hooks.
- [x] Core numerical results remain unchanged and the complete local pipeline passes.

Operational vertical slice; does not depend on completion of the propagation model.

- [x] **Unit tests:** exercise the public job-state/cancellation contract for queued, executing, completed, and cancellation-race outcomes using controlled collaborators.
- [x] **Integration tests:** drive multiple jobs through HTTP, demonstrate one executing worker, cancel queued/running work, and verify terminal/partial-result semantics and continued status responsiveness with event-based synchronization.

- [x] **Smoke tests:** cancel one controlled small workload through the public client/API and observe the promised terminal outcome within the readiness budget.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

## Implementation handoff

Ticket10 only is implemented in the separate Codex worktree against accepted
`e9c656aaef86181c5d34e943cf999e72eea1c103`. The complete plain local gate passed
18/18 stages and 816/816 instrumented tests after the final source/test edit.
The [operational decisions](../10-operational-contract.md) were recorded before
implementation; the [implementation report](../10-implementation-report.md)
contains exact contracts, files, race evidence, coverage and limitations.
Both confirmed Major review findings are corrected: fixture verification now lives in named tests, and the served error-code schema includes reachable worker_panicked with a real HTTP regression. Independent Kimi re-review accepted both corrections with zero new mandatory findings; the parent authorized the feature commit through the installed hook. Parent integration and a fresh main gate remain pending.
No later ticket or main checkout was modified.

## Independent acceptance

The [original review](../10-kimi-review.txt) and [accepted re-review with addendum](../10-kimi-accepted.txt)
are preserved verbatim. The final verdict used two direct passes because parallel reports were
unavailable at verdict time; the later Spec report corroborated it, while the Standards subagent
never reported. Kimi verified the actual 816-test gate and source/hash evidence without rerunning CI.
Only status prose/review artifacts follow the verified source state. Optional deferrals and
historical timing/lifetime limits remain in the implementation report.
