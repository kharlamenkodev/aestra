# Initial SLS tickets

## Current delivery plan (2026-11-19)

- Tickets 01–17: **all complete**, independently reviewed, committed and verified on main. The
  time-evolving scenarios milestone is done: the committed 20 000-tick evaluation scenario runs
  through `sls` and passes every acceptance check.
- Tickets 18–33: the **SLS UI** milestone — a browser interface served by the shared loopback
  server with a static configurable port, a server-side project picker, two frozen preset
  scenarios, a simulation dashboard, and a Playwright browser test layer — is **complete**:
  all sixteen tickets implemented by Kimi (kimi-for-coding) in subthreads, reviewed by DeepSeek
  V4.1 Flash read-only, accepted, and committed on main. The specification is
  [18-web-ui.md](18-web-ui.md).
- The former PDSCH tickets are retained as unnumbered **drafts** for future discussion only.

The time-evolving scenarios milestone is complete; see the
[specification](spec.md#time-evolving-scenarios) for the design and the
[evaluation scenario](spec.md#evaluation-scenario) for the acceptance gate. No scheduler,
MAC/RLC/PDCP stack, traffic model, multi-node interference or stochastic channel was introduced;
those remain future work. The Release 19 baseline and implemented antenna/LOS numerical contracts
remain in effect.

## Current SLS UI handoff

The web UI milestone is **complete**: specified in [18-web-ui.md](18-web-ui.md) and delivered by
tickets 18–33, every ticket independently reviewed (DeepSeek V4.1 Flash, read-only rounds) and
committed on main with green gates. The final commit is `f3cec66` (flow record) over the ticket-33
merge `4d28018`. No open tickets remain in the milestone.

## Current ticket33 handoff

Ticket33 is **complete, independently accepted, integrated and committed on main at `4d28018`** —
the final ticket of the SLS UI milestone. Implemented by Kimi (kimi-for-coding, low reasoning) in a
subthread of the orchestrator, reviewed by DeepSeek V4.1 Flash across five read-only rounds; ACCEPT
after round 5. The final gate passed 23/23 stages (1123 instrumented tests). See the
[ticket33 file](issues/33-drive-ui-with-playwright-smoke.md) for the handoff details, the three
browser-proven product fixes, and the recorded residual limits.

## Current ticket31 handoff

Ticket31 is **complete, independently accepted, integrated and committed on main at `5c335e5`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2. The final gate passed
21/21 stages (1122 instrumented tests, 73 web tests). See the
[ticket31 file](issues/31-manage-server-lifecycle-from-ui.md) for the handoff details and the
three recorded LOW observations.

## Current ticket30 handoff

Ticket30 is **complete, independently accepted, integrated and committed on main at `323b728`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2. The final gate passed
21/21 stages with 1122/1122 instrumented tests. See the
[ticket30 file](issues/30-open-ui-from-cli.md) for the handoff details and the recorded
non-blocking note.

## Current ticket29 handoff

Ticket29 is **complete, independently accepted, integrated and committed on main at `6c6dc5a`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT after round 3. The final gate passed
21/21 stages (1118 instrumented tests, 66 web tests). See the
[ticket29 file](issues/29-show-simulation-dashboard.md) for the handoff details and the recorded
reviewer residual limits.

## Current ticket28 handoff

Ticket28 is **complete, independently accepted, integrated and committed on main at `38a5024`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT after round 3. The final gate passed
21/21 stages (1118 instrumented tests, 57 web tests). See the
[ticket28 file](issues/28-cancel-simulations-from-ui.md) for the handoff details and the recorded
non-blocking notes.

## Current ticket27 handoff

Ticket27 is **complete, independently accepted, integrated and committed on main at `ce87b29`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash in one read-only round; ACCEPT with zero blocking findings. The final gate
passed 21/21 stages with 1118/1118 instrumented tests. See the
[ticket27 file](issues/27-start-perpendicular-crossing-preset.md) for the handoff details and the
recorded non-blocking findings (F1/F2/F3).

## Current ticket26 handoff

Ticket26 is **complete, independently accepted, integrated and committed on main at `dde139d`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2. The final gate passed
21/21 stages (1117 instrumented tests, 52 web tests). See the
[ticket26 file](issues/26-start-move-away-preset.md) for the handoff details and the recorded
reviewer residual limits.

## Current ticket25 handoff

Ticket25 is **complete, independently accepted, integrated and committed on main at `b3bcb4b`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT after round 2. The final gate passed
21/21 stages with 1117/1117 instrumented tests. See the
[ticket25 file](issues/25-generate-preset-assets.md) for the handoff details, the recorded S3
observation, and the reviewer residual limits.

## Current ticket24 handoff

Ticket24 is **complete, independently accepted, integrated and committed on main at `ea3cbf8`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT with zero findings after round 3. The
final gate passed 21/21 stages (45 web tests). See the
[ticket24 file](issues/24-list-simulations-in-ui.md) for the handoff details and the recorded
reviewer residual limits.

## Current ticket23 handoff

Ticket23 is **complete, independently accepted, integrated and committed on main at `a498758`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; ACCEPT with zero findings after round 3. The
final gate passed 21/21 stages (web 22/22, e2e 165/165). See the
[ticket23 file](issues/23-open-projects-from-ui.md) for the handoff details.

## Current ticket22 handoff

Ticket22 is **complete, independently accepted, integrated and committed on main at `759a649`**
(plus `f8fb522` carrying the ticket-21 verify-ui-dist fix). Implemented by Kimi (kimi-for-coding,
low reasoning) in a subthread of the orchestrator, reviewed by DeepSeek V4.1 Flash across two
read-only rounds; ACCEPT with zero findings after round 2. The final gate passed 21/21 stages with
1112/1112 instrumented tests. See the
[ticket22 file](issues/22-list-directories-for-project-picker.md) for the handoff details.

## Current ticket21 handoff

Ticket21 is **complete, independently accepted, integrated and committed on main at `fb4a49d`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT with zero findings after round 2. The
final gate passed 21/21 stages with 1102/1102 instrumented tests. See the
[ticket21 file](issues/21-serve-embedded-ui-at-web-root.md) for the handoff details.

## Current ticket20 handoff

Ticket20 is **complete, independently accepted, integrated and committed on main at `c41b810`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across two read-only rounds; ACCEPT with zero findings after round 2. The
final gate passed 21/21 stages from a node_modules-free state. See the
[ticket20 file](issues/20-scaffold-sls-ui-frontend.md) for the handoff details.

## Current ticket19 handoff

Ticket19 is **complete, independently accepted, integrated and committed on main at `3f6a3e2`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash in one read-only round; ACCEPT with zero findings. The final gate passed
21/21 stages with 1093/1093 instrumented tests. See the
[ticket19 file](issues/19-extract-scenario-translation.md) for the accepted deviations.

## Current ticket18 handoff

Ticket18 is **complete, independently accepted, integrated and committed on main at `624221e`**.
Implemented by Kimi (kimi-for-coding, low reasoning) in a subthread of the orchestrator, reviewed
by DeepSeek V4.1 Flash across three read-only rounds; the review converged to ACCEPT with zero
remaining findings. The final gate passed 21/21 stages with 1088/1088 instrumented tests (smoke
19). See the [ticket18 file](issues/18-configure-shared-server-port.md) for the handoff details
and the `HttpService::with_port` implementation note.

## Current ticket32 handoff

Ticket32 is **implemented, verified locally, and committed on main at `56375d3`**; independent
review is pending (the project review flow applies). Implemented by DeepSeek V4 Pro in the parent
worktree. Plain `mise run ci` passed all 21 stages after the final edit with 1082/1082 instrumented
tests (smoke 19, unit 129, integration 770, E2E 164) — the same suite membership as before the
change — with coverage and artifacts green; the gate log is `/tmp/opencode/ticket32-ci2.log` with
SHA-256 `97b748bebc668b277ed60da9fee81dffb1a2f31c540fb7c4f82cf6b0f0c4f53d`. See the
[ticket32 file](issues/32-relax-pipeline-time-gates.md) for the implementation notes: the
per-crate loops enumerate only crates carrying tests of the matching kind, and the three frontend
stages are guarded tasks until the scaffold ticket (20) makes them unconditional.

## Current ticket17 handoff

Ticket17 is **complete, independently accepted, integrated and verified on main** — the final
ticket. Implemented by Kimi, reviewed by DeepSeek V4.1 Flash across three read-only rounds. The
committed evaluation scenario (20 000 ticks, UE `[100,0,1.5]→[200,0,1.5]` over 10 s @ 30 kHz) runs
through the real `sls` executable with a 20 000-tick streamed pipeline and a ≤64 MiB (Linux) peak-RSS
observation; start/end SNR and path loss agree with the 70-digit mpmath reference. Both the final
worktree gate and the fresh main gate passed 18/18 stages and 1082/1082 instrumented tests (smoke 19,
unit 129, integration 770, E2E 164). The main merge is `8326d3e`; the main gate log is
`/tmp/sls17-main-ci.log` with SHA-256
`2932f14711675481bccf33eb481627e2a3f36873458a30f1e0cb6fc7dd6466a7`. See the
[ticket17 report](17-implementation-report.md) and the
[scenario reference](https://raw.githubusercontent.com) under `docs/science/reference/scenario/`.
Tracked follow-up: the first-party `sls run` wait and `sls export` client budgets are not verified at
20 000 ticks (the acceptance uses `--detach` + polling + public-API export); extending them is a
separate future ticket.

## Current ticket16 handoff

Ticket16 is **complete, independently accepted, integrated and verified on main**. Implemented by
Kimi, reviewed by DeepSeek V4.1 Flash across three read-only rounds; the review surfaced two
availability defects (a non-flattenable stored row could kill the server; a cleanup failure could
strand a job), a persisted-row schema-validation regression, and a latent `worker_evaluation_failed`
enum omission, all resolved. Both the final worktree gate and the fresh main gate passed 18/18
stages and 1077/1077 instrumented tests (smoke 19, unit 129, integration 770, E2E 159). The main
merge is `729f08c`; the main gate log is `/tmp/sls16-main-ci.log` with SHA-256
`04f24217b18458adc101a4301800344fa536e395dd3e05316c30f376436987eb`. See the
[ticket16 report](16-implementation-report.md).

## Current ticket15 handoff

Ticket15 is **complete, independently accepted, integrated and verified on main**. Implemented by
Kimi, reviewed by DeepSeek V4.1 Flash across four read-only rounds; the review surfaced a HIGH
truncated-stream data-integrity defect (a mid-stream abort was silently accepted as a completed
run) plus error-classification and test-discipline gaps, all resolved via the `X-Tick-Count` header,
three-way 422/500/409 classification, and a narrow `TimelineEvaluation` contract. Both the final
worktree gate and the fresh main gate passed 18/18 stages and 1055/1055 instrumented tests (smoke 19,
unit 120, integration 757, E2E 159). The main merge is `dda74e1`; the main gate log is
`/tmp/sls15-main-ci2.log` with SHA-256
`9041a228837803c62c19f8b2f66dbf9fe2a2292482659f03b22f7932af98ebc5`. See the
[ticket15 report](15-implementation-report.md). Also, the fast-test timeout was relaxed from 100 ms
to 1 s (`918ed61`); one streaming test (`streams_many_ticks_without_a_request_size_cap`, 620 ticks)
is borderline at ~1.004 s under coverage instrumentation and timed out once on main — flagged for a
follow-up deep-suite classification.

## Current ticket14 handoff

Ticket14 is **complete, independently accepted, integrated and verified on main**. Implemented by
Kimi, reviewed by DeepSeek V4.1 Flash; the first review found one Major error-classification defect
(timeline budget failures mislabeled `invalid_element_input`) plus test-coverage and EO gaps, all
resolved on re-review. Both the final worktree gate and the fresh main gate passed 18/18 stages and
1027/1027 instrumented tests (smoke 19, unit 107, integration 742, E2E 159). The main merge is
`64ce08e`; the main gate log is `/tmp/sls14-main-ci.log` with SHA-256
`c39906420d704e0f7dc94b963c552646ea490d9947b9de49c9e04e11e2493ee6`. See the
[ticket14 report](14-implementation-report.md). Non-blocking notes carried forward: (1) the report's
acceptance-evidence counts are slightly stale (prose only); (2) stub-era timeline records admitted
under ticket 13 would fail recovery's progress-total check — pre-release, worth a conscious decision
only if such stores matter.

## Current ticket13 handoff

Ticket13 is **complete, independently accepted, integrated and verified on main**. Implemented by
Kimi, reviewed by DeepSeek V4.1 Flash across three read-only rounds; the review converged to ACCEPT
after the mandatory test-coverage gaps (four untested validation branches) and the static-node bound
asymmetry were fixed. Both the final worktree gate and the fresh main gate passed 18/18 stages and
991/991 instrumented tests (smoke 18, unit 91, integration 723, E2E 159). The main merge is
`33b2938`; the main gate log is `/tmp/sls13-main-ci2.log` with SHA-256
`54f48b68ec22f84f8bfdfe893f79f6e6fa1c581923b22311d211f883e99263fb`. See the
[ticket13 report](13-implementation-report.md). A non-blocking nit is tracked: three first-round
tests are exactly 12 nonblank body lines versus the strict `<12` wording; the reviewer accepted this
under the repo's `≤12` convention.

## Historical ticket12 handoff

Ticket12 is **complete, independently accepted, integrated and verified on main**. Five read-only
review rounds (DeepSeek V4.1 Flash; Kimi was quota-limited at review time) converged to ACCEPT: the
first review's High ticket10 fixture-boolean regression and the Spec test-evidence gaps were
resolved, and the deferred backlog was recorded verbatim. Both the final worktree gate and fresh
main gate passed 18/18 stages and 967/967 instrumented tests (smoke 18, unit 70, integration 720,
E2E 159). The main merges are `a9bee8e` (feature) and `c5e892c` (typos allowlist); the main gate log
is `/tmp/sls12-main-ci2.log` with SHA-256
`f6fa87cae029fd51ff475d3b22f99084109410963715b1b74ebaa9d2d35195ed`. See the
[ticket12 report](12-implementation-report.md), [accepted review](12-accepted.txt),
[code design](12-design.md) and [operational contract](12-operational-contract.md).

## Historical handoff notes

The notes below record the state at each earlier handoff. The current delivery plan above
supersedes their pending-integration and future-scheduling statements.

Ticket11 handoff: **complete, independently Kimi-accepted, integrated and verified on main**. The
first review's Low schema validation finding was corrected; re-review found no remaining Standards or
Spec findings. Both the final worktree gate and fresh main gate passed 18/18 stages and 902/902
instrumented tests. The main merge is `6e72fef`; its gate log is
`/tmp/opencode/sls11-main-ci.log` with SHA-256
`d02f11900c3d0cebedb4d9fd086a56e485961834db45ad3c01ad3c0738b7c8e1`. See the
[ticket11 report](11-implementation-report.md), [accepted re-review](11-kimi-accepted.txt) and
[pre-implementation recovery contract](11-operational-contract.md).

Latest ticket10 handoff: **complete and independently Kimi-accepted** at supplied baseline
`e9c656aaef86181c5d34e943cf999e72eea1c103`. Both mandatory review findings are resolved,
with zero new mandatory findings. The parent authorized the reviewed feature commit through
the installed hook. Plain local CI passed 18/18 stages and 816/816 instrumented tests after
the final source/test/schema edit. Finalization is prose-only; parent integration and a fresh
main gate remain pending before ticket11. See the [implementation report](10-implementation-report.md),
[accepted re-review](10-kimi-accepted.txt) and [operational decisions](10-operational-contract.md).
The final review used two direct passes because parallel reports were unavailable at verdict time;
a late Spec report corroborated acceptance. Optional deferrals and historical timing uncertainty
are retained. No main or later-ticket work was performed here.

## Historical ticket09 handoff records

Latest integration status: the second main gate failed after `495f1d2`. The new
owned-storage/HTTP correction passed its plain 18-stage gate with 750 tests.
Independent Kimi third follow-up accepted it (Standards 0 hard / Spec 0). The
parent authorized its corrective commit and retains fresh main verification.
Ticket10 remains held; see [timing evidence](09-timing-followup.md).

Historical pooling follow-up: scientific acceptance of `d87a387` is retained, but the
parent's first plain main gate failed at coverage. The scoped profiler correction
passed its 18-stage plain gate and independent Kimi review (Standards 0 / Spec 0);
the parent authorized its corrective commit and retains main verification; see the
[timing handoff](09-timing-followup.md). No later ticket starts here.

Status: tickets 01–08 are integrated and accepted on main at the supplied baseline
`5388741ee4de171c548069201e91ea740187b504`, with full main CI confirmed before
ticket09 launched. Ticket09 is completed and accepted by independent Kimi
re-review in its separate Codex worktree; the parent authorized its feature commit.
See the [implementation/handoff](09-implementation-report.md) and
[accepted re-review](09-kimi-accepted.txt). The bounded deterministic LOS/link-budget
milestone is accepted with the documented host timing uncertainty retained.
Main integration and plain main CI remain the parent's responsibility; tickets
10–16 were not started or changed here. No full-channel calibration, conformance,
or reliable-default-timing claim follows from this acceptance.

## Ticket scope

The user approved this breakdown and selected local Markdown tracking. Each ticket is published as
an individual issue with acceptance criteria and blocking edges. Implementation tickets explicitly
state their unit and integration test requirements. The specification records the current scope and deferred discussion topics;
implementation now proceeds through the time-evolving scenarios milestone (tickets 13–17, complete)
and the SLS UI milestone (tickets 18–33, specified, not started).

The Rust workspace, pinned development tools, contributor rules, Conventional Commits hook, CI
pipeline, and thresholds already exist. Ticket 01 addresses the remaining pre-policy scaffold/test
style mismatch; it is not a new infrastructure build. Runtime slices connect core behavior to the
existing service/client workflow as it develops, rather than creating separate engine/server/UI
backlogs. The unnumbered PDSCH drafts retain the possible future PHY reference/decision gate.

Each implementation ticket must preserve the one-UE/one-gNodeB, LOS, static, DL-only scope and use
the public core/API/process testing boundaries. Public testing boundaries were confirmed in ticket 01 and are recorded in the development guide.

| Ticket | Status    | Title                                                                                                                  | Blocked by             | What it delivers                                                                                                                                                                 |
| ------ | --------- | ---------------------------------------------------------------------------------------------------------------------- | ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 01     | completed | [Align the CLI scaffold with contributor rules](issues/01-align-cli-scaffold-with-contributor-policy.md)               | None                   | Keep existing help/version/error behavior while making the current CLI tests and supporting objects conform to the project rules, so future work starts from compliant examples. |
| 02     | completed | [Open a project through the shared local server](issues/02-open-project-through-shared-local-server.md)                | 01                     | Run sls in a directory and see that project's initially empty job table in the TUI, backed by an automatically started or discovered local server and a documented external API. |
| 03     | completed | [Evaluate a single antenna element as a job](issues/03-evaluate-single-element-antenna-response.md)                    | 02                     | Submit a configured 3GPP antenna-element observation from the CLI or an external client, obtain its gain, and inspect the completed job/result in the TUI.                       |
| 04     | completed | [Evaluate antennas in endpoint coordinates](issues/04-evaluate-oriented-endpoint-antennas.md)                          | 03                     | Configure gNodeB and UE orientations and inspect the element response for a specified link direction in global coordinates through the existing job workflow.                    |
| 05     | completed | [Evaluate normalized array beamforming](issues/05-evaluate-normalized-array-beamforming.md)                            | 04                     | Configure rectangular arrays and known endpoint positions, then inspect the directional array response and direct-path phase for an ideally steered one-layer link.              |
| 06     | completed | [Run validated antenna angular sweeps](issues/06-run-validated-antenna-angular-sweeps.md)                              | 05                     | Submit an angular sweep and inspect its deterministic per-point antenna results in the TUI or API, with a reproducible reference case for milestone 1.                           |
| 07     | completed | [Evaluate UMa LOS path loss](issues/07-evaluate-uma-los-path-loss.md)                                                  | 03                     | Submit one outdoor UMa LOS link geometry and inspect distance-dependent path loss through the core, API, CLI, and TUI job workflow.                                              |
| 08     | completed | [Evaluate received power, noise, and SNR](issues/08-evaluate-received-power-noise-and-snr.md)                          | 05, 07                 | Submit a one-gNodeB/one-UE LOS scenario and inspect a complete audited link budget, including the effects of array configuration and beam steering.                              |
| 09     | completed | [Reproduce the LOS reference distance sweep](issues/09-reproduce-los-reference-distance-sweep.md)                      | 06, 08                 | Run the configured 35 m to 1 km reference sweep and compare its link-budget table against independently reproducible scientific references.                                      |
| 10     | completed | [Queue and cancel sweep jobs](issues/10-queue-and-cancel-sweep-jobs.md)                                                | 06                     | Submit multiple sweeps, observe one executing job and queued work, and cancel queued or executing jobs from the API and monitor TUI.                                             |
| 11     | completed | [Reopen persisted project runs](issues/11-reopen-persisted-project-runs.md)                                            | 10                     | Close clients, restart the server, and reopen the same project to inspect completed run records and results with their original resolved inputs.                                 |
| 12     | completed | [Export job results as JSON and CSV](issues/12-export-job-results-as-json-and-csv.md)                                  | 06                     | Export a completed observation or sweep through the TUI/public API and use its JSON or CSV values in external analysis without losing interpretation.                            |
| 13     | completed | [Introduce the scenario file format and validation](issues/13-introduce-scenario-file-format.md)                       | None                   | Parse, validate and freeze a TOML scenario (static identity + slot-aligned ticks) into an immutable resolved snapshot, rejecting invalid scenarios with clear diagnostics.       |
| 14     | completed | [Run the per-tick simulation loop](issues/14-run-per-tick-simulation-loop.md)                                          | 13                     | Evaluate a scenario tick-by-tick with the accepted link-budget model and auto-track steering, producing, persisting and exposing the per-tick time series.                       |
| 15     | completed | [Stream large scenarios into job storage](issues/15-stream-large-scenarios-into-job-storage.md)                        | 14                     | Stream tick entries from client to server into job-owned storage with bounded memory, removing the request-size cap and the tick-count limit.                                    |
| 16     | completed | [Stream results out incrementally](issues/16-stream-results-out-incrementally.md)                                      | 14                     | Write the time-series result incrementally per tick and read it back incrementally on /result and export, so large outputs stay memory-bounded.                                  |
| 17     | completed | [Create, run, and verify the evaluation scenario](issues/17-evaluation-scenario.md)                                    | 15, 16                 | Run the committed 20 000-tick evaluation scenario through sls and pass every acceptance check, including the SNR-versus-distance PNG.                                            |
| 18     | completed | [Configure the shared server's port](issues/18-configure-shared-server-port.md)                                        | None                   | Bind a static configurable port (default 8935, config file + env, 0 = ephemeral) with a readable bind-conflict failure; pin test fixtures to ephemeral ports.                    |
| 19     | completed | [Extract the scenario translation](issues/19-extract-scenario-translation.md)                                          | None                   | Move the TOML → wire-shape translation into a reusable sls-scenario crate; CLI behavior byte-identical.                                                                          |
| 20     | completed | [Scaffold the SLS UI frontend](issues/20-scaffold-sls-ui-frontend.md)                                                  | None                   | A Vite + React + TS app with the approved dark shell, Node pinned in mise, dprint/ESLint/Vitest, and a committed reproducible dist.                                              |
| 21     | completed | [Serve the embedded UI at the web root](issues/21-serve-embedded-ui-at-web-root.md)                                    | 20                     | The shared server serves the committed UI at / with correct content types; /v1/* untouched.                                                                                      |
| 22     | completed | [List directories for the project picker](issues/22-list-directories-for-project-picker.md)                            | None                   | GET /v1/fs returns sorted directory entries with canonicalization and traversal/symlink rejection, documented in OpenAPI.                                                        |
| 23     | completed | [Open projects from the UI](issues/23-open-projects-from-ui.md)                                                        | 21, 22                 | The bb-style picker: browse directories, open projects, localStorage recents with cap 10, auto-reopen with graceful fallback.                                                    |
| 24     | completed | [List simulations with filters and progress](issues/24-list-simulations-in-ui.md)                                      | 23                     | The sidebar job list: derived names, state chips with counts, progress bars, one-second polling, full pagination traversal.                                                      |
| 25     | completed | [Generate the wire-format preset assets](issues/25-generate-preset-assets.md)                                          | 19                     | Committed configuration.json + ticks.jsonl for both presets, generated from the committed TOMLs, with a byte-reproducibility test.                                               |
| 26     | completed | [Start the Move Away preset from the UI](issues/26-start-move-away-preset.md)                                          | 24, 25                 | The New Simulation modal with the Move Away card submits the preset assets through the public API and reaches succeeded with a derived name.                                     |
| 27     | completed | [Start the Perpendicular Crossing preset with numerical spot-checks](issues/27-start-perpendicular-crossing-preset.md) | 26                     | The second preset card end-to-end plus a deep test proving the SNR parabola (peak at the crossing, symmetric ends).                                                              |
| 28     | completed | [Cancel simulations from the UI](issues/28-cancel-simulations-from-ui.md)                                              | 24                     | Cancel queued/running jobs from the list with the documented 200/202/409/404 semantics rendered honestly.                                                                        |
| 29     | completed | [Show the simulation dashboard and copy the job ID](issues/29-show-simulation-dashboard.md)                            | 24                     | The read-only audit dashboard: identity, timestamps, frozen configuration, provenance, error card, and a working Copy Job ID.                                                    |
| 30     | completed | [Open the UI from the command line](issues/30-open-ui-from-cli.md)                                                     | 18                     | sls ui discovers-or-starts the server, prints the stable address, and opens the default browser at it.                                                                           |
| 31     | completed | [Manage server lifecycle from the UI](issues/31-manage-server-lifecycle-from-ui.md)                                    | 21                     | Footer server identity, shutdown with the 409 busy refusal, and a connection-error banner with Retry.                                                                            |
| 32     | completed | [Relax the pipeline time gates](issues/32-relax-pipeline-time-gates.md)                                                | None                   | Per-crate nextest runs with own global budgets, all per-test deadlines removed, 5-minute smoke budget, and the frontend check stages wired into the pipeline and CI.             |
| 33     | completed | [Drive the UI with a Playwright smoke suite](issues/33-drive-ui-with-playwright-smoke.md)                              | 26, 28, 29, 30, 31, 32 | A headless-Chromium harness against the real binary: the six smoke cases (A1, A4, C11, D16, D18, C13) under 5 minutes and the remaining browser catalog cases under 15.          |

## Completion boundaries and parallel work

- Antenna milestone: ticket 06, supported by tickets 03–05 and their own reference acceptance.
- LOS/link-budget milestone: ticket 09, supported by path loss and link-budget slices 07–08.
- Persistence and export finish the first delivery plan: tickets 11–12.
- Time-evolving scenarios milestone: tickets 13–17; the evaluation scenario (17) is the acceptance gate.
- SLS UI milestone: tickets 18–33 per the [web UI specification](18-web-ui.md). Frontier (no open
  blockers): 18, 19, 20, 22, 32. The UI is demoable after 23 + 26, complete after 33.
- Historical dependency edges remain useful context; they do not schedule deferred tickets.
  The active sequence proceeds 13 → 14 → {15, 16} → 17, each with independent review and a commit.

If PDSCH work is reconsidered, the unnumbered PDSCH drafts would first settle the deferred PHY assumptions. Queue/persistence
contracts also record cancellation races, partial-result behavior, and restart outcomes before durable
implementation. These are not silently chosen by this breakdown.

Ticket09 acceptance closes the documented deterministic LOS/link-budget slice,
including independent scientific reference acceptance and the passing plain local
gate. Host-level timing uncertainty and optional observations remain recorded in
the [handoff](09-implementation-report.md). The parent integrates and runs plain
CI on main before further tickets; no later ticket was implemented here.
