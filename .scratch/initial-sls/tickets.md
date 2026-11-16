# Initial SLS tickets

## Current delivery plan (2026-11-16)

- Tickets 01–12: completed, independently reviewed, committed and verified on main.
- Tickets 13–16: **future-discussion**, removed from the active implementation queue.
  Their original notes and dependency edges are retained for discussion only.

Automatic ticket implementation has stopped after ticket 12. The next focus is discussion of
radio-channel metrics and how scenarios are created and applied. No new scenario-management or
PDSCH implementation is authorized by this planning note. The Release 19 baseline and implemented
antenna/LOS numerical contracts remain in effect.

## Current ticket12 handoff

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
implementation is proceeding through ticket 12 only.

The Rust workspace, pinned development tools, contributor rules, Conventional Commits hook, CI
pipeline, and thresholds already exist. Ticket 01 addresses the remaining pre-policy scaffold/test
style mismatch; it is not a new infrastructure build. Runtime slices connect core behavior to the
existing service/client workflow as it develops, rather than creating separate engine/server/UI
backlogs. Ticket 13 retains a possible future scientific reference/decision gate and is deferred.

Each implementation ticket must preserve the one-UE/one-gNodeB, LOS, static, DL-only scope and use
the public core/API/process testing boundaries. Public testing boundaries were confirmed in ticket 01 and are recorded in the development guide.

| Ticket | Status            | Title                                                                                                    | Blocked by     | What it delivers                                                                                                                                                                 |
| ------ | ----------------- | -------------------------------------------------------------------------------------------------------- | -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 01     | completed         | [Align the CLI scaffold with contributor rules](issues/01-align-cli-scaffold-with-contributor-policy.md) | None           | Keep existing help/version/error behavior while making the current CLI tests and supporting objects conform to the project rules, so future work starts from compliant examples. |
| 02     | completed         | [Open a project through the shared local server](issues/02-open-project-through-shared-local-server.md)  | 01             | Run sls in a directory and see that project's initially empty job table in the TUI, backed by an automatically started or discovered local server and a documented external API. |
| 03     | completed         | [Evaluate a single antenna element as a job](issues/03-evaluate-single-element-antenna-response.md)      | 02             | Submit a configured 3GPP antenna-element observation from the CLI or an external client, obtain its gain, and inspect the completed job/result in the TUI.                       |
| 04     | completed         | [Evaluate antennas in endpoint coordinates](issues/04-evaluate-oriented-endpoint-antennas.md)            | 03             | Configure gNodeB and UE orientations and inspect the element response for a specified link direction in global coordinates through the existing job workflow.                    |
| 05     | completed         | [Evaluate normalized array beamforming](issues/05-evaluate-normalized-array-beamforming.md)              | 04             | Configure rectangular arrays and known endpoint positions, then inspect the directional array response and direct-path phase for an ideally steered one-layer link.              |
| 06     | completed         | [Run validated antenna angular sweeps](issues/06-run-validated-antenna-angular-sweeps.md)                | 05             | Submit an angular sweep and inspect its deterministic per-point antenna results in the TUI or API, with a reproducible reference case for milestone 1.                           |
| 07     | completed         | [Evaluate UMa LOS path loss](issues/07-evaluate-uma-los-path-loss.md)                                    | 03             | Submit one outdoor UMa LOS link geometry and inspect distance-dependent path loss through the core, API, CLI, and TUI job workflow.                                              |
| 08     | completed         | [Evaluate received power, noise, and SNR](issues/08-evaluate-received-power-noise-and-snr.md)            | 05, 07         | Submit a one-gNodeB/one-UE LOS scenario and inspect a complete audited link budget, including the effects of array configuration and beam steering.                              |
| 09     | completed         | [Reproduce the LOS reference distance sweep](issues/09-reproduce-los-reference-distance-sweep.md)        | 06, 08         | Run the configured 35 m to 1 km reference sweep and compare its link-budget table against independently reproducible scientific references.                                      |
| 10     | completed         | [Queue and cancel sweep jobs](issues/10-queue-and-cancel-sweep-jobs.md)                                  | 06             | Submit multiple sweeps, observe one executing job and queued work, and cancel queued or executing jobs from the API and monitor TUI.                                             |
| 11     | completed         | [Reopen persisted project runs](issues/11-reopen-persisted-project-runs.md)                              | 10             | Close clients, restart the server, and reopen the same project to inspect completed run records and results with their original resolved inputs.                                 |
| 12     | completed         | [Export job results as JSON and CSV](issues/12-export-job-results-as-json-and-csv.md)                    | 06             | Export a completed observation or sweep through the TUI/public API and use its JSON or CSV values in external analysis without losing interpretation.                            |
| 13     | future-discussion | [Pin a PDSCH operating-point and reference contract](issues/13-pin-pdsch-reference-contract.md)          | None           | Produce the bounded, reviewable receiver/allocation/curve contract and independent reference evidence required before implementing PHY abstraction.                              |
| 14     | future-discussion | [Report PDSCH allocation and transport-block size](issues/14-report-pdsch-allocation-and-block-size.md)  | 03, 13         | Submit a supported configured MCS/allocation and inspect the resolved PDSCH resource accounting and transport-block size as a job result.                                        |
| 15     | future-discussion | [Predict PDSCH BLER and expected goodput](issues/15-predict-pdsch-bler-and-goodput.md)                   | 08, 14         | Evaluate one supported PDSCH link using the LOS link quality and configured allocation, and inspect transport-block BLER and expected goodput.                                   |
| 16     | future-discussion | [Reproduce and export a PDSCH reference sweep](issues/16-reproduce-pdsch-reference-sweep.md)             | 09, 11, 12, 15 | Run the supported PDSCH reference sweep, inspect it in the TUI, reopen its saved result, and export it for comparison with the independent reference.                            |

## Completion boundaries and parallel work

- Antenna milestone: ticket 06, supported by tickets 03–05 and their own reference acceptance.
- LOS/link-budget milestone: ticket 09, supported by path loss and link-budget slices 07–08.
- Persistence and export finish the current delivery plan: tickets 11–12.
- PDSCH milestone: tickets 13–16 are future discussion topics only.
- Historical dependency edges remain useful context; they do not schedule deferred tickets.
  The active sequence finishes ticket 11, then ticket 12, each with independent Kimi review and a commit.

If PDSCH work is reconsidered, ticket 13 would first settle the deferred PHY assumptions. Queue/persistence
contracts also record cancellation races, partial-result behavior, and restart outcomes before durable
implementation. These are not silently chosen by this breakdown.

Ticket09 acceptance closes the documented deterministic LOS/link-budget slice,
including independent scientific reference acceptance and the passing plain local
gate. Host-level timing uncertainty and optional observations remain recorded in
the [handoff](09-implementation-report.md). The parent integrates and runs plain
CI on main before further tickets; no later ticket was implemented here.
