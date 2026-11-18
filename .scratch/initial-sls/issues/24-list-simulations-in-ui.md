# 24: List simulations with filters and live progress

**What to build:** the sidebar simulation list from `18-web-ui-design/main.html`: every job of
the open project rendered with its state, a progress bar for active jobs, filter chips with
counts, and a one-second polling refresh. Names are derived (preset label from a local map, or a
workload fallback, plus the local start time).

**Blocked by:** [23: Open projects from the UI](23-open-projects-from-ui.md).

**Status:** ready-for-agent

> Read first: the design page [`../18-web-ui-design/main.html`](../18-web-ui-design/main.html),
> the Jobs schema in `docs/api/openapi.yaml` (exact snapshot field names — the source of truth
> for `job_id`, `state`, `admission_sequence`, progress counts, `created_at`/`started_at`/
> `finished_at`), `docs/api/server-api.md` ("Queue, cancellation and owned execution" for states
> and pagination), and `crates/sls-ui/web/src/api.ts`.

## Goal & non-goals

**Goal.** With a project open, the sidebar lists jobs in admission order (traversing all
pages), each row showing the derived name, state dot + label, relative time, and — for
`queued`/`running` — a progress bar from the snapshot's progress counts. Chips filter by state
with live counts. The list refreshes every second while mounted. Jobs submitted from the CLI
appear automatically (shared server, same list).

**Non-goals.** No dashboard pane (ticket 29), no cancellation button wiring (ticket 28 — the
button may render but must be disabled), no New Simulation modal.

## Architecture

- `api.ts` gains `listJobs(projectId, cursor?): Promise<JobPage>` where `JobPage` is
  `{ items: JobSummary[]; next_cursor: string | null }`; a `listAllJobs(projectId)` helper loops
  pages (guard against a repeated cursor, like the monitor does).
- `names.ts` — pure derivation, fully testable: `deriveName(job, presetByJobId: Map<string,string>)`
  returns `<preset label> — YYYY-MM-DD HH:MM` (local time from `created_at`) when a label is
  known, otherwise `Timeline — <same timestamp>`. The preset map is written at submission time
  (ticket 26) and read here; it lives under the `sls-ui.presets` `localStorage` key.
- `SimulationList` component: state `{jobs, filter, error}`, `setInterval(1000)` refresh while
  mounted (clear on unmount — test with fake timers), chips row, and rows per the mockup.
- States and colors are exactly the mockup's: queued `#d4a72c`, running `#60a5fa`, succeeded
  `#4ade80`, failed `#f87171`, cancelled `#989aa2`.

## Files

- `crates/sls-ui/web/src/api.ts` — `listJobs`/`listAllJobs`, `JobSummary` type per the OpenAPI
  Jobs schema.
- `crates/sls-ui/web/src/names.ts` — new.
- `crates/sls-ui/web/src/components/SimulationList.tsx` — new.
- `crates/sls-ui/web/src/App.tsx` — render the list in the sidebar when a project is open.
- `crates/sls-ui/web/src/styles.css` — chips, rows, status dots, progress bars.

## Code to write

```ts
export type JobState = "queued" | "running" | "succeeded" | "failed" | "cancelled";
export type JobSummary = {
  job_id: string;
  state: JobState;
  admission_sequence: number;
  created_at: string;
  started_at?: string;
  finished_at?: string;
  // progress counts: use the exact names from the Jobs schema (completed_points/total_points
  // and any timeline aliases it declares)
};

export function deriveName(job: JobSummary, presetByJobId: Map<string, string>): string;
```

The progress percentage is `completed / total * 100` clamped to `0..100`; a job whose schema
declares no totals renders no bar. The filter chips are `All | Queued | Running | Succeeded |
Failed | Cancelled` with per-state counts over the **unfiltered** list.

## Test suite

Vitest, mocked `fetch`, fake timers for polling (use cases C11 parts, C12, C14 plus names):

- `renders_jobs_in_admission_order_with_state_labels`
- `shows_a_progress_bar_with_the_completed_percentage_for_active_jobs`
- `filters_the_list_by_state_chip_and_keeps_counts_over_the_whole_list`
- `traverses_all_pagination_pages_without_losing_rows`
- `refreshes_once_per_second_and_stops_after_unmount`
- `shows_jobs_submitted_outside_the_ui` (a job with no preset label renders the fallback name)
- `derives_the_preset_name_with_the_local_start_time`
- `derives_the_workload_fallback_name_without_a_preset_label`

## Acceptance criteria & definition of done

- [ ] The sidebar matches `main.html` for rows, chips, dots, and progress bars.
- [ ] CLI-submitted jobs appear within one polling interval; pagination loses nothing.
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] No test sleeps on real time — fake timers only.
