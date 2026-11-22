# 04: Cancel between UE evaluations without advancing partial ticks

**What to build:** Cancelling a running multi-UE job stops before its next UE evaluation. Progress
continues to describe fully completed ticks, and a cancelled job exposes no partial result even
when some observations from the current tick were already written.

**Blocked by:** 02 — Run independent multi-UE scenarios end to end.

**Status:** ready-for-agent

**Parent:** [Multi-UE specification](../spec.md).

## Goal and non-goals

Add cooperative cancellation between UE observations through the existing browser/API action,
worker progress interface, and terminal publication path. Prove the exact inter-UE behavior with
deterministic synchronization rather than hoping to cancel a fast job at the right time.

Do not introduce parallel evaluation, preemption inside a core calculation, per-UE jobs, partial
successful artifacts, a scheduler, new progress units, or performance budgets. Do not change
scientific equations or the deterministic result order. Ticket 03's richer validation/error
representation is independent; this ticket can start immediately after ticket 02.

Read the parent, ticket 02's final implementation, `CONTRIBUTING.md`, both standards documents,
the development guide, and the existing cancellation/completion race tests before editing.

## Current behavior and relevant seams

- `TimelineWorkload::table` currently checks before ticks and after the final tick. Ticket 02
  adds a UE loop inside a tick but intentionally leaves the existing cancellation behavior working.
- `EvaluationProgress::checkpoint(completed)` is the real cancellation/progress seam. Its argument
  is the count of completed timeline ticks, even when called repeatedly inside one tick.
- `JobState::checkpoint` already accepts equal completed counts, rejects decreasing/over-total
  counts, writes the progress sidecar only when the count changes, and reads cancellation each time.
- `executor::JobBoundary` combines stored cancellation with server-stop observation. Both must
  remain observable between UEs.
- `JobState::finish` arbitrates the final cancellation/completion race and discards unsuccessful
  results after committing terminal state. That responsibility stays outside the numerical loop.
- The existing test `ControlledBoundary` delegates to progress before waiting at its gate. If
  cancellation arrives during that wait, the returned permission is stale. Reusing it unchanged
  would not establish the required behavior.

## Architecture

Use the existing interfaces without changing their method signatures:

```rust
pub trait EvaluationProgress {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure>;
}
```

Update the contract documentation:

- Timeline `completed` counts fully evaluated ticks, never rows or UEs.
- Repeated equal counts are valid cancellation polls within a tick.
- `false` prevents the next UE evaluation. A UE evaluation already permitted may finish.
- A collaborator failure propagates as an operational failure; it is not a cancellation success.
- The final checkpoint and terminal commit arbitration are both required.

The server still has one worker and one job-owned output session. Node/antenna objects remain
immutable. Intermediate rows may exist in a private file, but only a succeeded terminal record
publishes a Result under the existing domain contract.

## Files to change

| File                                                                                                                       | Required work                                                                                                                 |
| -------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-server/src/workload/timeline.rs`                                                                               | Move cancellation polling immediately before each UE evaluation; preserve complete-tick counters and final check              |
| `crates/sls-server/src/evaluation.rs`                                                                                      | Document repeated tick counts and per-UE permission in the public progress/evaluator interfaces                               |
| `crates/sls-server/src/jobs.rs`                                                                                            | Preserve equal-count polling, terminal race policy, and discard handling; change only if tests reveal an incorrect assumption |
| `crates/sls-server/src/executor.rs`                                                                                        | Verify `JobBoundary` still observes cancellation/stop on every call; no new queue or worker is required                       |
| `crates/sls-server/src/workload/timeline_tests.rs`                                                                         | Add deterministic inter-UE cancellation, progress, and checkpoint-error cases through existing collaborators                  |
| `crates/sls-server/src/jobs/tests.rs`                                                                                      | Preserve terminal/cancel-race and no-result invariants with multi-UE row counts                                               |
| `crates/sls-server/tests/fixtures/controlled.rs`                                                                           | Add/adapt a gate that waits before delegating progress; support repeated counts without mutable production counters           |
| `crates/sls-server/tests/http/scenarios.rs` or a new `tests/http/multi_ue_cancellation.rs` registered from `tests/http.rs` | Real HTTP cancellation and post-cancellation queue/artifact observations                                                      |
| `crates/sls-server/tests/e2e/persistence.rs`                                                                               | Reuse failed/cancelled reopen checks where they need new-format expectations                                                  |
| `docs/api/server-api.md`                                                                                                   | Document cancellation granularity and progress semantics                                                                      |
| `docs/api/openapi.yaml`, `implemented-openapi.json`                                                                        | Update progress/cancellation descriptions, retaining the response shape                                                       |
| `crates/sls-ui/web/src/components/Dashboard.test.tsx` and existing cancellation browser tests                              | Adapt only if new repeated-count observations expose stale assumptions; no new UI controls                                    |

No core production change should be necessary. Do not add a test-only HTTP endpoint, expose the
private parser, or change production event payloads just to tell a test which UE is next.

## Code to write

### 1. Put permission immediately before each UE

The timeline loop after ticket 02 should follow this order:

```text
completed_ticks = 0
for each valid frame:
    resolve the frame's gNB pose
    for each UE in canonical order:
        if checkpoint(completed_ticks) refuses:
            return Cancelled
        resolve and evaluate this UE
        append its observation
    completed_ticks += 1
if checkpoint(completed_ticks) refuses:
    return Cancelled
finish the output session
return Complete(observation_count)
```

Keep checked arithmetic from ticket 02. Remove a redundant tick-start poll if it would immediately
duplicate the first UE poll; one pre-UE permission check plus the final check is enough. Do not
advance completed ticks after only the first row, after resolving a pose, or after a failed write.
At the next checkpoint, progress reflects all fully completed prior ticks.

Return through the existing `EvaluationOutcome::Cancelled` route without calling successful writer
finish or manufacturing a row-count summary. Dropping the output session closes its resource;
the lifecycle layer owns discard. Keep any already-permitted calculation bounded by its existing
core behavior; cooperative cancellation does not claim mid-calculation interruption.

Preserve the final checkpoint even after adding per-UE polls. Cancellation may arrive after the
last UE, during writer finish, or immediately before terminal publication. `JobState::finish`
must remain the final arbiter, and a late cancellation can still win according to existing policy.

### 2. Preserve repeated-progress semantics

Do not change `JobState::checkpoint` from nondecreasing to strictly increasing progress.
Equal-count calls must still read cancellation and server-stop state. Preserve the existing
optimization that does not rewrite the progress sidecar when its count is unchanged.

Two UEs over two ticks can produce checkpoint counts `0, 0, 1, 1, 2` in the minimal loop. This
illustrates the contract, but do not make a test assert unrelated private helper call counts.
Assert that observations within the first tick see zero complete ticks, and that completion
eventually reports two ticks while the result contains four observations.

### 3. Build a gate-before-delegate test collaborator

The controlled progress adapter binds a real progress collaborator plus event channels. Its
behavior sends an arrival event, waits for release, then checks actual progress/cancellation:

```text
checkpoint(completed):
    create an owned release channel for this visit
    send an arrival carrying completed and the release sender
    wait for the test controller's release
    return real_progress.checkpoint(completed)
```

This is a sketch of resource behavior, not a mutable counter in a constructor. Use the existing
`Visit`/`BoundaryEvent` pattern and owned channels. A `Receiver::recv` in explicit behavior is a
resource interaction; do not replace it with `Cell`, `RefCell`, shared atomics, a global counter,
or a sleep-based simulation of cancellation.

Limit explicit gating to the small checkpoint prefix needed by the test and delegate the rest,
as the current fixture already does. For a real two-UE job:

1. Observe the first tick-zero gate and permit its first UE.
2. Observe the next gate with the same completed-tick count; the first UE has finished and the
   second UE has not been permitted.
3. Send the real HTTP cancellation request and wait for its response.
4. Release the gate; only now call the real progress delegate, which must refuse.
5. Observe terminal cancellation and the absence of a published result/CSV.

Pair this HTTP test with a tiny timeline test using a recording writer that reports row events
over a channel. That test establishes that only the first UE observation was emitted. The HTTP
test establishes the actual cancellation flag, lifecycle state, and cleanup. Do not assert merely
that a job eventually became cancelled; that would also pass if all UEs were evaluated first.

Update existing numerical-fixture controllers to understand repeated counts. They must not
assume that every gate increments the tick, or release the first repeated gate accidentally when
the test intends to cancel there. Keep separate configured moments for tick-start, inter-UE,
final-progress, and terminal-commit race tests.

Every fixture owns temporary project/runtime storage and its process/threads. Ensure all exit
paths release or drop gate channels and join/reap owned work, so an assertion failure cannot leave
a test hanging. Use existing event waits and teardown conventions; do not invent a performance
deadline for scenario execution.

### 4. Preserve terminal outcomes and artifact ownership

Use actual job-detail observations and the directory-aware result seam to verify no published
result summary and no CSV after ordinary cancellation. Test queued cancellation separately from
inter-UE cancellation; the former should never start evaluation.

Keep existing terminal error and cleanup behavior. If ticket 03 has already landed, retain its
cleanup-failure reporting after committing terminal state. If it has not, do not absorb that work
into this ticket or add a semantic dependency: ticket 03 owns the cleanup-fault reporting audit.
Both implementations must agree that no unsuccessful job publishes partial output.

The browser continues displaying whole-tick progress and the existing cancellation state/action.
It must tolerate repeated progress values without assuming an error or calculating row-based
percentages. The precisely timed cancellation proof belongs in controlled Rust tests, not a flaky
Playwright attempt to beat a fast real job.

## Tests to write or adapt

| Proposed test                                           | Seam and setup                                         | Required observation                                                         |
| ------------------------------------------------------- | ------------------------------------------------------ | ---------------------------------------------------------------------------- |
| `cancels_before_evaluating_the_next_ue`                 | Tiny two-UE timeline, row events, gate-before-delegate | Only first UE emits an observation before refusal                            |
| `keeps_partial_tick_progress_incomplete`                | Same behavior in a separate focused test               | Completed ticks remain zero after one of two UEs                             |
| `advances_progress_only_after_every_ue`                 | Two ticks, real evaluation and progress observation    | Complete progress is two ticks; four observations are independently verified |
| `accepts_repeated_completed_tick_counts`                | Real job progress resource                             | Equal counts remain valid and observe a newly requested cancellation         |
| `propagates_checkpoint_failure_before_the_next_ue`      | Controlled failing progress resource                   | No next observation; operational error is retained                           |
| `withholds_the_result_after_http_inter_ue_cancellation` | Real service, numerical delegate, HTTP cancellation    | Terminal cancelled state and absent result summary                           |
| `discards_output_after_http_inter_ue_cancellation`      | Same workflow, separate artifact observation           | Partial CSV removed after terminal handling                                  |
| `continues_with_the_next_job_after_cancellation`        | Controlled queue with a valid follower                 | Cancelled job releases the worker; follower succeeds                         |
| `honors_cancellation_at_the_final_checkpoint`           | Final-progress gate                                    | Complete calculations do not force successful publication                    |
| Existing terminal-commit race tests                     | Existing controlled commit gate                        | Late-cancel and already-completed outcomes retain their documented behavior  |

For the tiny fixture, use valid but clearly different UE geometries. A result with the wrong UE
must fail the assertion even if the row count is one. Add a case with a cancellation refusal before
a deliberately invalid per-tick geometry for the next UE to establish that its evaluation is not
reached. Keep its immutable configuration valid so configuration preflight cannot fail first. Do
not rely on that case alone instead of the positive row-event observation.

Public scientific references and the successful two-UE process/browser acceptance tests remain
unchanged. No numerical oracle, new core unit test, benchmark, or increased test retry is needed.

## Implementation sequence

1. Add the deterministic tiny inter-UE case and the gate-before-delegate collaborator.
2. Move timeline checkpoints and update progress contract documentation.
3. Adapt controlled HTTP fixtures to repeated counts; keep existing race cases meaningful.
4. Verify failed/cancelled result withholding and follower-job execution through real service behavior.
5. Update API documentation and relevant UI expectations without changing the wire shape.
6. Run focused timeline/lifecycle tests, then formatting, full `mise run ci`, and design review.

## Junior pitfalls

- Reading permission before waiting at the test gate permits the next UE despite a cancellation
  arriving during the wait. The order of those two operations is the central regression.
- Publishing one completed point per UE makes a two-UE job reach 100 percent halfway through.
- Removing the final checkpoint misses cancellation after the last observation.
- Calling successful writer finish on the early-cancel path can make a private partial file look
  complete; rely on the cancelled outcome and lifecycle cleanup instead.
- A unit test that only sees `Cancelled` does not establish that the worker deleted the artifact.
- Gating all 40,000 checkpoints or assuming strictly increasing gate counts makes fixtures slow
  or deadlock-prone without testing additional behavior.
- Do not add a `sleep` to force a race. Ownership, arrival events, release, and an observed HTTP
  cancellation response establish the required ordering.

## Acceptance criteria

- [ ] Cancellation is checked before each UE evaluation, with the final checkpoint retained.
- [ ] A refusal prevents the next UE observation; an already-permitted calculation may finish.
- [ ] Repeated equal tick counts remain valid and poll cancellation/stop state.
- [ ] Partial ticks never advance completed-tick progress; row counts remain independent.
- [ ] Deterministic tests establish the exact inter-UE ordering without sleeps or retry masking.
- [ ] HTTP cancellation commits the correct terminal state, withholds the result, and discards ordinary partial output.
- [ ] Queue continuation and existing completion/cancellation races retain their behavior.
- [ ] No new API, UI control, physics model, parallel worker, or performance budget is introduced.
- [ ] `mise run fmt` and full `mise run ci` pass after final edits; EO/Angry Tests review is recorded.

## Integration with ticket 03

The two tickets are independent after 02, although their diffs can overlap. Preserve ticket 03's
typed diagnostic mapping and preflight when moving checkpoints. Preserve this ticket's repeated
polling and gate ordering when integrating diagnostic changes. Run the complete local gate on the
combined code; separate earlier passes do not replace the final combined verification.
