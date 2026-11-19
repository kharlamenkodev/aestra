# 29: Show the simulation dashboard and copy the job ID

**What to build:** selecting a list row opens the main-pane dashboard from
`18-web-ui-design/main.html`: derived name, state badge, preset label, workload, project,
created/started/finished timestamps, progress counts with a bar (active jobs), the frozen
resolved configuration and provenance in collapsible monospace sections, a structured error
card for failed/cancelled jobs, and a Copy Job ID button that puts the UUID on the clipboard.

**Blocked by:** [24: List simulations with filters and progress](24-list-simulations-in-ui.md).

**Status:** completed

> Read first: the design page [`../18-web-ui-design/main.html`](../18-web-ui-design/main.html)
> (every dashboard block), the Jobs schema in `docs/api/openapi.yaml` (exact field names for
> timestamps, progress, `configuration`, `provenance`, `error` — the source of truth),
> `crates/sls-ui/web/src/names.ts` and `api.ts`, and the specification story 16–19.

## Goal & non-goals

**Goal.** The dashboard is a read-only audit surface: it renders only what the snapshot carries
and never invents values (missing optional timestamps are simply absent). `Copy Job ID` places
the full UUID on the clipboard, including a textarea fallback when the Clipboard API is
unavailable (jsdom and non-secure contexts).

**Non-goals.** No export button (the CLI exports), no charts, no rename/delete/re-run, no
editing. Cancel on the dashboard reuses ticket 28's function.

## Architecture

- `api.ts` gains `jobDetail(projectId, jobId)` → `GET /v1/projects/{id}/jobs/{job}` returning
  the full snapshot; `Dashboard` refreshes it on the one-second poll alongside the list.
- `clipboard.ts` — a small wrapper: `copyText(text): Promise<void>` tries
  `navigator.clipboard.writeText`, falls back to a hidden textarea +
  `document.execCommand("copy")`, and rejects with a readable error when both fail. The button
  shows "Copied" for two seconds on success (a state change, not a toast library).
- `Dashboard` components: `MetaGrid` (Created/Started/Project cards per the mockup),
  `ProgressCard` (counts, bar, remaining-time hint only when both counts and the started
  timestamp exist), `ConfigurationSection`/`ProvenanceSection` (native `<details>` elements,
  monospace rendering of the snapshot's `configuration`/`provenance` values), `ErrorCard`
  (renders `error.code` + `error.message` when present).
- The failed-state rendering must work entirely from a mocked snapshot (a pinned preset cannot
  fail through the UI, so component tests are the honest layer for it).

## Files

- `crates/sls-ui/web/src/api.ts` — `jobDetail`, `JobDetail` type per the OpenAPI schema.
- `crates/sls-ui/web/src/clipboard.ts` — new.
- `crates/sls-ui/web/src/components/Dashboard.tsx`, `MetaGrid.tsx`, `ProgressCard.tsx`,
  `ConfigurationSection.tsx`, `ProvenanceSection.tsx`, `ErrorCard.tsx` — new.
- `crates/sls-ui/web/src/App.tsx` — row selection state; render the dashboard when selected.
- `crates/sls-ui/web/src/styles.css` — dashboard styles per the design page.

## Code to write

```ts
export async function copyText(text: string): Promise<void>;
// clipboard API first; hidden-textarea fallback second; rejects with a readable message
```

`Dashboard` renders (exact wording from the mockup): the title + `RUNNING`-style badge (color
by state), the subtitle line `Preset: <label> · workload <kind> · <SCS> SCS` (SCS from the
snapshot's configuration when present, otherwise omitted), the `⧉ Copy Job ID` button next to
the short UUID (`job_id.slice(0, 4) + "…" + job_id.slice(-4)`), and `■ Cancel` for active jobs.

## Test suite

Vitest, mocked `fetch` (use cases E20, E22 + clipboard):

- `renders_the_identity_timestamps_and_project_from_the_snapshot`
- `omits_optional_timestamps_that_the_snapshot_does_not_carry`
- `renders_the_frozen_configuration_and_provenance_sections`
- `renders_the_structured_error_card_for_a_failed_job` (mock `error.code`/`message`)
- `copies_the_full_job_id_to_the_clipboard` (inject a fake clipboard object)
- `falls_back_to_the_textarea_when_the_clipboard_api_is_missing`
- `shows_the_cancel_button_only_for_active_jobs`

## Acceptance criteria & definition of done

- [ ] The dashboard matches `main.html`; every displayed value traces to a snapshot field, nothing is invented.
- [ ] Copy Job ID yields the full UUID; the fallback works without the Clipboard API.
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] The browser e2e `E21` (copy → `sls export`) is left for ticket 33 and must not be simulated here.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT after round 3 with zero open
findings. The merge is `6c6dc5a`; the final gate passed 21/21 stages (1118 instrumented tests, 66
web tests). Rounds: (1) HOLD — five findings (tests observed less than their names claimed, CSS
regression on the row Cancel button, cross-component storage import, stale previous job on row
switch, terminal jobs rendering a live bar); (2) HOLD — the row-switch regression test was
ineffective (exact-match on the full copy-button text always null); (3) ACCEPT with a
mutation-verified discriminating test. Reviewer residual limits: no pipeline rerun; no real
browser clipboard exercise; visual parity code-inspected only; the FINISHED meta card is
code-inspected rather than test-covered.
