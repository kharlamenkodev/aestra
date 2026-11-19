# 26: Start the Move Away preset from the UI

**What to build:** the New Simulation modal with the first preset card ("Move Away"), and the
complete submission pipeline in the browser: fetch the bundled preset assets, admit the
configuration, stream the tick lines with the `X-Tick-Count` header, and watch the job move
from queued through running to succeeded in the list. A failed tick stream cancels the admitted
job, mirroring the CLI.

**Blocked by:** [24: List simulations with filters and progress](24-list-simulations-in-ui.md),
[25: Generate the wire-format preset assets](25-generate-preset-assets.md).

**Status:** completed

> Read first: the design page [`../18-web-ui-design/new-simulation.html`](../18-web-ui-design/new-simulation.html)
> (Move Away card), `docs/api/server-api.md` ("TOML submission" and "Timeline scenario
> admission" — the two-phase flow and `X-Tick-Count`), `crates/sls-cli/src/submission.rs`
> (`stream_ticks`: cancel the admitted job when streaming fails), and the OpenAPI Jobs/Ticks
> routes.

## Goal & non-goals

**Goal.** Clicking "Start simulation" on the Move Away card submits
`/move-away/configuration.json` + `/move-away/ticks.jsonl` through the public
API, records the preset label for the new job id (`sls-ui.presets` local map), closes the modal,
and the list shows the job running to success with the derived name `Move Away — <time>`.

**Non-goals.** No second preset (ticket 27), no custom scenarios, no parameter editing, no
cancel button wiring (ticket 28).

## Architecture

- `api.ts` gains `admitJob(projectId, configuration)` → `POST /v1/projects/{id}/jobs` (expects
  `202` + snapshot), `streamTicks(projectId, jobId, lines: string, count: number)` →
  `POST /v1/projects/{id}/jobs/{jobId}/ticks` with headers `X-Tick-Count: count` and
  `Content-Type: application/x-ndjson` (the server's documented contract), and
  `cancelJob(projectId, jobId)` (used only for the stream-failure cleanup).
- `presets.ts` — the preset catalog: `{ id: "move-away", label: "Move Away", description, tags }`
  and asset URL helpers. `rememberPresetLabel(jobId, label)` writes the local map read by ticket 24.
- `submitPreset(project, preset)` — the sequence: fetch `configuration.json` → `admitJob` →
  fetch `ticks.jsonl` as text → count lines → `streamTicks`; on any failure **after admission**
  call `cancelJob` before rethrowing (CLI parity); on success store the label.
- `NewSimulationModal` component: one card for Move Away (exact mockup content), `Start
  simulation` button, disabled while submitting, submission errors rendered inline.

## Files

- `crates/sls-ui/web/src/api.ts` — `admitJob`, `streamTicks`, `cancelJob`.
- `crates/sls-ui/web/src/presets.ts` — new.
- `crates/sls-ui/web/src/components/NewSimulationModal.tsx` — new.
- `crates/sls-ui/web/src/App.tsx` — the "+ New Simulation" button opens the modal; on success
  the list refresh shows the job.
- `crates/sls-ui/web/src/styles.css` — modal and preset card styles per the design page.

## Code to write

```ts
export type Preset = {
  id: "move-away";
  label: string;
  description: string;
  tags: string[]; // "link.uma-los.timeline", "20 000 ticks", "10 s"
  configUrl: string; // "/move-away/configuration.json"
  ticksUrl: string; // "/move-away/ticks.jsonl"
};

export async function submitPreset(projectId: string, preset: Preset): Promise<string>;
// returns the admitted job id; guarantees: a failure after admission cancels the job first
```

`streamTicks` counts the lines of the fetched text (`text.trimEnd().split("\n").length`) and
sends the **entire** body as one request (the server's tick route has no size cap and reads a
line at a time — this keeps the browser code deterministic and simple; do not implement
chunked upload streaming).

## Test suite

Vitest, mocked `fetch` (use cases D15 + submission flow; the live success path is browser e2e in
ticket 33):

- `renders_the_move_away_card_with_its_fixed_metadata`
- `submits_configuration_then_ticks_in_order`
- `sends_the_declared_tick_count_header_matching_the_asset_lines`
- `cancels_the_admitted_job_when_the_tick_stream_fails`
- `stores_the_preset_label_for_the_admitted_job_id`
- `disables_start_while_a_submission_is_in_flight`

## Acceptance criteria & definition of done

- [ ] The modal matches `new-simulation.html` for the Move Away card.
- [ ] Submission order, `X-Tick-Count`, and cancel-on-failure match the documented contract and CLI behavior.
- [ ] `mise run ui:check` and `mise run test:web` pass; `mise run fmt` and the full `mise run ci` are green locally after the last edit.
- [ ] No TOML parsing anywhere in the browser runtime.

## Handoff

Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2 with zero open findings.
The merge is `dde139d`; the final gate passed 21/21 stages (1117 instrumented tests, 52 web
tests). Round 1 found one HIGH defect — `cancelJob` sent a bare POST with no JSON content type or
body, so the server would answer 415 and failed-stream jobs would stay queued forever — plus two
test-intent gaps (card metadata, label merge/success-only); all fixed and verified. Reviewer
residual limits: pipeline inspected rather than rerun; no live browser/server; no real
20 000-tick run (ticket 33); visual fidelity static only.
