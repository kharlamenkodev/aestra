# 28: Cancel simulations from the UI

**What to build:** a working Cancel action on queued and running rows (and the running-state
progress card): `POST /v1/projects/{id}/jobs/{job}/cancel` with the documented responses
rendered correctly — `200`/`202` reflected by the next poll, terminal states untouched, busy or
unknown jobs shown as readable errors.

**Blocked by:** [24: List simulations with filters and progress](24-list-simulations-in-ui.md).

**Status:** completed

> Read first: `docs/api/server-api.md` ("Queue, cancellation and owned execution" — the exact
> cancel semantics: queued → `200` cancelled, running → `202` with `cancellation_requested`,
> repeated/terminal → `200` unchanged, unknown → `404`), the OpenAPI cancel route, and
> `crates/sls-ui/web/src/api.ts`.

## Goal & non-goals

**Goal.** From the list, a queued or running row shows the mockup's `■ Cancel` button; clicking
it requests cancellation, the button disables while in flight, the next poll renders the
terminal `cancelled` state with its gray dot, and a failed request (404, server down) shows the
structured error inline without corrupting the list.

**Non-goals.** No dashboard (ticket 29 — the dashboard's cancel button reuses this same
function), no confirmation dialog (the approved design cancels immediately), no cancellation
progress detail beyond the state transition.

## Architecture

- `api.ts` gains `cancelJob(projectId, jobId): Promise<JobSummary>` (returns the snapshot the
  server answers with; `200` and `202` are both success).
- `SimulationList` row: the button appears for `queued`/`running` only; `cancelling: Set<string>`
  state disables the button per job; the row's error line renders `ApiError.detail`.
- The list's existing one-second poll is the only refresh mechanism — no optimistic state is
  invented; a cancelled job simply shows its next polled snapshot (semantics per the API).

## Files

- `crates/sls-ui/web/src/api.ts` — `cancelJob`.
- `crates/sls-ui/web/src/components/SimulationList.tsx` — button, disabling state, error line.
- `crates/sls-ui/web/src/components/SimulationList.test.tsx` — new cases.

## Code to write

```ts
export async function cancelJob(projectId: string, jobId: string): Promise<JobSummary>;
// POST /v1/projects/{projectId}/jobs/{jobId}/cancel with body {}
// 200 and 202 both resolve with the returned snapshot; other statuses throw ApiError
```

In the row: `state === "queued" || state === "running"` renders the `■ Cancel` button; the
click handler catches `ApiError` into a per-row error string; the button shows a disabled state
while `cancelling.has(jobId)`.

## Test suite

Vitest, mocked `fetch` (use case D19 parts; live cancel flows are browser e2e in ticket 33):

- `renders_cancel_only_for_queued_and_running_rows`
- `requests_cancellation_for_a_queued_job_and_disables_the_button_in_flight`
- `accepts_the_running_cancellation_accepted_response_without_error`
- `shows_the_structured_error_when_cancellation_is_refused`
- `keeps_terminal_rows_without_a_cancel_button`

## Acceptance criteria & definition of done

- [ ] Cancel behaves per the API contract for queued, running, repeated, and unknown jobs.
- [ ] The next poll renders the cancelled state with the gray dot and no fabricated result.
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] No confirmation dialog, no optimistic state — the server's snapshot is the only truth.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT after round 3 with zero blocking
findings. The merge is `38a5024`; the final gate passed 21/21 stages (1118 instrumented tests, 57
web tests). Rounds: (1) HOLD — the running-row cancel test passed on the old disabled-button code
and the queued test never asserted the request; (2) HOLD — the 202 acceptance was sampled before
the promise settled (a 202-rejecting mutant passed); (3) ACCEPT. Recorded non-blocking notes
(never silently dropped): no post-settlement re-enable assertion (the `finally` re-enable is
untested — optional hardening), and the disabled-button mutant fails with a TypeError before the
intended field diff (diagnostic-only). Reviewer residual limits: no full pipeline rerun (focused
Vitest + web suite run instead); no live browser/server cancel flow (ticket 33).
