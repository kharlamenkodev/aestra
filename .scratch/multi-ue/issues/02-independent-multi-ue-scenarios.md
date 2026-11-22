# 02: Run independent multi-UE scenarios end to end

**What to build:** A user selects the new Two UEs scenario in the browser, sees its two-UE topology,
and gets one successful job containing 40,000 identifiable observations over 20,000 ticks. Each UE
has the same physical result it would have in an equivalent one-UE scenario.

**Blocked by:** 01 — Require complete node poses in every tick.

**Status:** ready-for-agent

**Parent:** [Multi-UE specification](../spec.md).

## Goal and non-goals

Deliver the complete successful multi-UE path: authored roster, catalog, launch, evaluation,
CSV, persisted-result validation/reopen, API metadata, browser display, and independent evidence.
Keep the existing whole-job failure and cancellation behavior working. Ticket 03 adds full
contextual diagnostics and the validation audit; ticket 04 adds cancellation between UEs.

The implementation supports any nonempty fixed UE roster within machine representation and
available resources. The two-UE catalog example is not a maximum. There is no scheduler, power
division, interference, new radio setting, input-upload API, or performance budget.

Read the parent, ticket 01's completed implementation, project standards, ADRs, and development
guide first. Proposed interfaces below are design sketches; keep implementation-specific details
private and verify signatures against the landed code.

## Architecture and data flow

1. Workload parsing validates `gnb` plus all remaining node IDs as UEs, and complete poses for every
   frame. The catalog retains those frames and their fixed identities.
2. The catalog and atomic admission use a count derived from the validated roster. The admitted
   configuration freezes that count; the browser never derives it from a current catalog entry.
3. The existing timeline evaluator traverses ticks, then UE IDs in lexicographic order. It creates
   an ordinary single-link `LinkBudget` for each UE using full configured power and a separately
   steered gNB endpoint.
4. The existing `BudgetReport` adapter adds tick, time, UE identity, and both endpoint poses to
   each observation. The existing result writer streams flattened rows to one job-owned CSV.
5. Completion reports observation count. Progress still reports completed ticks. Persisted-result
   validation checks both dimensions and the complete ordered `(tick, ue_id)` identity sequence.

`sls-core` formulas remain unchanged in this ticket. Keep per-UE composition in the existing
server timeline module; do not introduce a generic network engine or one worker/job per UE.

### Contract decisions to implement consistently

| Concern                 | Decision                                                                                                   |
| ----------------------- | ---------------------------------------------------------------------------------------------------------- |
| Scenario schema         | Keep the explicit-pose schema 2 introduced by ticket 01                                                    |
| Timeline model revision | Use `uma-los-timeline-v3` for the multi-UE observation contract; update current bundled scenarios together |
| Roster                  | Reserved ID `gnb`; every other nonempty unique ID is a UE; no hardcoded `ue_1`/`ue_2` assumption           |
| Catalog count           | Required integer `ue_count`, computed from the validated roster                                            |
| Frozen job count        | `configuration.ue_count`, server-owned like `configuration.tick_count`; reject authored values             |
| Progress                | `completed_points` and `total_points` remain ticks                                                         |
| Result summary          | Existing `result.rows` becomes the number of link observations, N times M                                  |
| CSV prefix              | `tick [1]`, `t_s [s]`, `ue_id`, followed by the existing geometry and budget columns                       |
| Provenance              | Add an explicit convention such as `independent-full-power-links-v1`; preserve all ingredient references   |
| Compatibility           | No old-record reader or migration; no automatic deletion of old files                                      |

The count field belongs inside the resolved configuration, not redundantly at the top level of
the job record. This keeps it in CSV configuration metadata and avoids a second count source.
Authored input and admitted input share a decoder today, so add the optional reserved field to
that decoder but reject its presence in authored resolution. On record validation, remove both
reserved counts before re-resolving, then check them separately against the immutable snapshot.

## Files to change

| File                                                                                                                                             | Required change                                                                                                     |
| ------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-server/src/workload/timeline.rs`                                                                                                     | Generic UE roster, derived count, per-UE evaluation, report identity, columns, checked counters/time representation |
| `crates/sls-server/src/workload.rs`                                                                                                              | Current timeline revision and crate-private reporting exports; preserve ingredient dispatch                         |
| `crates/sls-server/src/scenario.rs`                                                                                                              | Add catalog entry and `ScenarioMetadata.ue_count`; carry count through admission                                    |
| `crates/sls-server/src/jobs.rs`                                                                                                                  | Add server-derived `configuration.ue_count` during scenario admission; keep tick progress                           |
| `crates/sls-server/src/evaluation.rs`                                                                                                            | Keep catalog selection and update row/tick documentation; no per-UE worker creation                                 |
| `crates/sls-server/src/run_record.rs`                                                                                                            | Validate reserved count against roster; distinguish rows from ticks; validate ordered pair identities               |
| `crates/sls-server/src/result_writer.rs` and `src/result_writer/tests.rs`                                                                        | Text identity round-trip, including quoted delimiters/newlines; correct comments describing row dimensions          |
| `crates/sls-server/src/scenario_tests.rs`, `src/workload/timeline_tests.rs`, `src/evaluation_tests.rs`, `src/jobs/tests.rs`                      | Tiny multi-UE fixtures, count/reporting and composition coverage                                                    |
| `crates/sls-server/tests/http/scenarios.rs`, `tests/support/scenario.rs`, `tests/run_records.rs`, `tests/records.rs`, `tests/e2e/persistence.rs` | Catalog launch, artifact, corruption, and restart checks                                                            |
| `crates/sls-server/tests/fixtures/persisted-timeline.json`                                                                                       | New current-format count, provenance, and result expectations                                                       |
| `crates/sls-cli/tests/e2e/scenario.rs`, `tests/support/scenario.rs`                                                                              | Parameterize scenario selection and row identity; retain one-UE regressions and add two-UE acceptance               |
| `docs/science/reference/two-ue/generate.py`, `evaluation.toml`, `independent.json`, `README.md`                                                  | New committed scenario and independent reference evidence                                                           |
| Existing two scenario generators and TOMLs                                                                                                       | Update current model revision without changing their samples                                                        |
| `docs/api/openapi.yaml`, `implemented-openapi.json`, `persisted-observations-v1.json`, `server-api.md`                                           | UE count, arbitrary node-map keys, row identity, summary/provenance descriptions                                    |
| `crates/sls-ui/web/src/api.ts`                                                                                                                   | Add catalog UE count and frozen resolved-configuration count types                                                  |
| `crates/sls-ui/web/src/components/NewSimulationModal.tsx`, `MetaGrid.tsx`                                                                        | Display catalog count before launch and frozen count in job details                                                 |
| `crates/sls-ui/web/src/components/NewSimulationModal.test.tsx`, `Dashboard.test.tsx`, `src/api.test.ts` and affected app fixtures                | Verify display and update catalog/job fixtures                                                                      |
| `crates/sls-ui/web/tests/e2e/d20-two-ue-succeeds.spec.ts`                                                                                        | New real-browser two-UE launch/completion workflow; filename is proposed, avoid collision if it exists by then      |
| `crates/sls-ui/dist/` and `crates/sls-ui/src/assets_generated.rs` if regenerated                                                                 | Produce with `mise run ui:build`, never by manual edits                                                             |

Search for other consumers of `result.rows`, `tick_count`, exact catalog counts, the CSV header,
`uma-los-timeline-v2`, and hardcoded `nodes.ue`. Do not change unrelated ingredient fixtures or
historical planning documents merely because they contain those words.

## Code to write

### 1. Extend the roster and reserved-count round trip

In timeline resolution, keep the required `gnb`, replace the literal `ue` requirement with at least
one other named entry, and reject empty IDs. Duplicate TOML table/key declarations are syntax
errors; do not silently overwrite them. `BTreeMap<String, NodeConfig>` already provides stable
string ordering. Iterate all keys except `gnb`; never sort the result by insertion order or number.

Derive `ue_count` using checked conversion from roster length. Add it to `TimelineScenario`'s
parsed boundary representation and `ScenarioAdmission`. `ScenarioDefinition::metadata` and
`ParsedScenarios::list` must both carry it. Do not hardcode counts in the catalog definitions.

`Jobs::submit_scenario` writes both counts into the admitted configuration. Add
`ue_count: Option<u64>` to the shared `TimelineInput` decoder only to read admitted snapshots;
`TimelineWorkload::resolved` rejects authored `ue_count`, just as it rejects authored `tick_count`.
The parser removes authored ticks before resolving, but must not discard authored count fields to
make them appear valid.

In `StoredRun::decode`, strip the reserved count fields from the temporary configuration used for
normal resolution, require valid positive counts for timeline jobs, and compare `ue_count` with
the node-map cardinality excluding `gnb`. Keep the original fields in the stored representation.
Test this path directly: otherwise a newly completed job may execute correctly and then fail when
the browser asks for its detail.

### 2. Evaluate every link without sharing steering state

Keep the existing frame-source, result-writer, and progress seams. The algorithm is:

```text
validate roster/count arithmetic
open one result session
completed_ticks = 0; written_rows = 0
for each frame in authored order:
    checkpoint(completed_ticks)             # ticket 04 refines this placement
    resolve the current gNB pose
    for each UE ID in lexicographic order:
        resolve that UE's current pose and antenna configuration
        construct a fresh ArrayLink with gNB geometric and UE local-boresight steering
        evaluate LinkBudget with the unchanged shared radio settings
        emit the observation with tick, time, UE ID, and both poses
        increment written_rows with checked arithmetic
    increment completed_ticks with checked arithmetic
checkpoint(completed_ticks)
finish the writer
return Complete({ rows: written_rows })
```

This is an algorithm sketch, not a new procedural utility API. Keep behavior in the existing
timeline object's trait implementation and private methods, composing immutable per-link objects.
Do not cache a positioned/steered gNB link across UEs: steering is derived from the selected peer.
Do not divide power by the roster length or share mutable per-UE state.

Extend `TimelineReport` with a borrowed UE ID bound by its constructor. Its `BudgetReport`
implementation writes `ue_id` alongside existing fields. Preserve the generic `ue_*` column names;
the ID identifies which UE those values describe. If extracting a per-link object improves locality,
bind the input, frame, tick/time, and UE ID and give it one observation trait, rather than adding
public getters or a stateless evaluator namespace.

Use checked multiplication for expected row count before writing. Replace the existing unchecked
counter increments/conversions in the touched path. The current `u32` narrowing for timestamp
conversion is too restrictive: use a documented integer-to-binary64 representation check instead
of retaining an accidental 32-bit tick limit. A small `SlotTime` object can bind index and slot
duration and implement a `seconds()` trait behavior. Integers through `2^53` are exact in binary64;
larger indices may fail explicitly as representation errors, not as a physical UE-count limit.
Convert through checked upper/lower 32-bit words and `f64::from` if necessary to avoid unchecked
casts. Test this arithmetic directly without allocating billions of frames.

### 3. Extend row layout and validate it on read

Add `Column::string("ue_id")` after tick/time and read it with the existing text-reading behavior
when flattening. Preserve the remaining column order and units. Keep the column description and
row flattening in agreement through a behavioral contract, not two independently maintained lists.
If replacing the current receiver-less `timeline_columns`, use a small column decorator bound to
the budget-column description, with its public behavior on a trait; do not add another static
utility or an empty namespace object.

`StoredResult::validate` currently compares rows with ticks and row index with tick. Replace that
logic. Given ordered UE IDs and count M, expected row ordinal r describes tick `r / M` and UE
`ids[r % M]`. Validate:

- Summary equals checked `tick_count * ue_count` and CSV row count matches the summary.
- Header contains exactly the expected current layout, including text `ue_id`.
- Each row has the correct width, integer tick and exact UE identity at its ordinal.
- Existing metadata equality checks still hold.

Keep the fast listing check and thorough artifact check distinct. Byte-only `RunRecord` validation
cannot prove an artifact exists; do not claim it does. Reopen tests must use the directory-aware
server path. Do not require a new streaming-reader architecture or memory benchmark in this ticket.

UE IDs are strings, so round-trip IDs containing commas and quotes. The current reader splits
records on CRLF before parsing CSV fields; quoted newline IDs expose that defect. Make record
framing quote-aware before splitting, treating doubled quotes correctly, and recognize metadata
only in the initial metadata section. Reuse/extend the existing CSV parser rather than introducing
a second incompatible decoder in tests. Do not narrow the allowed ID syntax merely to bypass
proper CSV handling. Test ordinary IDs and quoted/newline cases separately.

### 4. Add the scenario and independent evidence

Use the exact agreed defaults. In `two-ue`, `gnb` stays at `[0,0,25]`, `ue_1` follows
`[100 + 10t,0,1.5]`, and `ue_2` stays at `[150,100,1.5]`. All orientations remain identity, written
explicitly each tick. There are 20,000 ticks at 30 kHz SCS; `t = i * 0.0005`.

The moving UE's last x value is 199.995 m at 9.9995 s. Do not copy the old Move Away generator's
endpoint-inclusive interpolation, which intentionally remains different. Add all three node poses
to every generated frame and use the current timeline revision.

Follow the existing independent high-precision budget generator's object/Protocol approach. Produce
reference observations for both UEs at indices 0, 10000, and 19999, with inputs, tool versions,
precision, units, and provenance. Expected values come from the independent reference formulas,
not Rust production evaluation. Keep generators offline and normal Rust tests fixture-only.
Validate the artifact's positions/times against the explicit trajectory expectations as well as
its numerical values against the references, so a shared input-generation mistake cannot hide.

### 5. Carry counts to API and browser

Add required `ue_count: number` to the browser's `Scenario` type and the catalog response schemas.
Add `ue_count` to `ResolvedConfiguration` and display the frozen job value in `MetaGrid`; support
existing non-timeline test objects without fabricating a count. Use singular/plural text such as
"1 UE" / "2 UEs". Keep the launch request unchanged and keep frame content out of the catalog.

`ProgressCard` must continue using completed/total points in ticks. Do not feed `result.rows` into
progress. Update both OpenAPI artifacts, the persisted observation description, current examples,
and all affected fixtures. `implemented-openapi.json` is the artifact actually served by the server.
The persisted schema validator supports a subset of JSON Schema: do not add unsupported schema
keywords there while updating the richer OpenAPI documents.

## Test plan

### Fast/tiny behavioral cases

Use two or three ticks, distinct UE geometry, and dedicated different-panel/orientation cases.
New fixture constructors only bind inputs; observation methods create temporary storage and invoke
the real timeline. Keep one assertion expression and one behavior per test.

| Proposed test                                      | Seam                                           | Incorrect implementation caught                           |
| -------------------------------------------------- | ---------------------------------------------- | --------------------------------------------------------- |
| `evaluates_each_ue_like_its_standalone_scenario`   | Timeline with real core                        | Wrong pose, panel, or beam reused across UEs              |
| `preserves_a_ue_when_another_ue_is_added`          | Timeline                                       | Power divided by UE count or shared state                 |
| `preserves_a_ue_when_another_ue_is_removed`        | Timeline                                       | Membership affects retained observations                  |
| `orders_rows_by_tick_then_ue_identity`             | CSV observation                                | Declaration-order/numeric sorting or UE-major output      |
| `keeps_stationary_link_observations_constant`      | Timeline                                       | Moving UE state leaks into the stationary UE              |
| `supports_a_roster_larger_than_the_example`        | Tiny three-UE fixture                          | Roster implementation hardcodes the example size          |
| `reports_ticks_independently_of_observation_count` | Progress and result summary                    | 40,000 rows incorrectly become 40,000 ticks               |
| `round_trips_quoted_ue_identity`                   | Writer/read interface                          | Commas, quotes, or embedded line endings corrupt identity |
| `rejects_a_duplicate_ue_observation`               | Directory-aware record validation              | Pair coverage only checked by row count                   |
| `rejects_a_missing_or_unknown_ue_observation`      | Separate record-validity tests                 | Unknown IDs or incomplete coverage accepted               |
| `rejects_reordered_observations`                   | Record validation                              | Correct set but noncanonical order accepted               |
| `rejects_a_forged_server_owned_count`              | Parser and snapshot validation, separate tests | Authored/frozen count disagrees with roster               |
| `represents_tick_indices_beyond_u32`               | Time representation behavior                   | Accidental old narrowing limit survives                   |

Use lexicographically interesting IDs in ordering fixtures, such as `ue_10` and `ue_2`. The
three-UE test is a tiny genericity check, not a capacity benchmark. Independence comparisons are
metamorphic tests, not independent proof of formula correctness.

### HTTP, persistence, process, and browser acceptance

- Extend the catalog tests from two to three entries with counts 1, 1, and 2; verify counts are
  derived/frozen and scenario contents are still withheld.
- Launch `two-ue` over HTTP and verify success, complete tick progress, 40,000 ordered rows,
  metadata, and independent sample agreement. Separate numerical agreement from identity/count
  checks so failures explain the violated contract.
- Reuse persistence E2E support to restart the server and read the same new-format completed job
  and byte-identical CSV. Add damaged-artifact cases at the existing record seam.
- Parameterize the existing CLI process scenario fixture instead of duplicating server startup,
  polling, and artifact decoding. Correct its current assumption that `result.rows` means ticks.
  Preserve both original one-UE scenarios' expected numerical values.
- Vitest verifies catalog/job count display; Playwright selects Two UEs and observes completed
  progress of 20,000 ticks. Browser tests do not inspect physics or add a result UI.
- Retain whole-job failure and existing tick-level cancellation regressions. Rich errors and
  intra-tick cancellation are completed in tickets 03 and 04, respectively.

## Implementation order and junior pitfalls

1. Extend roster/count parsing and snapshot re-resolution; prove tiny fixtures and record round trips.
2. Extend evaluation/reporting and canonical CSV layout together; prove independence and row order.
3. Update stored-result validation and CSV text framing before enabling the catalog entry.
4. Generate the scenario and independent evidence; add catalog metadata and API documentation.
5. Update browser types/display and process/browser fixtures; rebuild embedded UI.
6. Run focused suites, then formatting and the complete local pipeline; review standards separately.

Do not leave the old `summary == ticks` validator behind: a simulation can finish and immediately
become unreadable. Do not add `ue_count` to admitted JSON without teaching re-resolution to handle
it. Do not count gNB as a UE. Do not use the current catalog to reconstruct a stored job's topology.
Do not maintain two result files, serialize every row into a giant output array, expose CSV over
HTTP, or alter the user's old files. Keep current catalog input memory behavior explicit without
promising thousand-UE capacity.

## Acceptance criteria

- [ ] The three catalog scenarios advertise UE counts 1, 1, and 2; browser selection and job details display them.
- [ ] Existing one-UE scenarios retain their physical observations and sampled trajectories.
- [ ] Two UEs completes 20,000 ticks and publishes exactly 40,000 canonically ordered identifiable rows.
- [ ] Per-UE independence, stationary behavior, distinct antenna configurations, and a tiny roster larger than two are verified.
- [ ] All six committed reference samples agree within the established scientific tolerances.
- [ ] New-format jobs remain valid after detail reads and restart; corrupt pair sequences are rejected.
- [ ] UE identity round-trips through the actual CSV writer and reader, including quoted text.
- [ ] Tick/row counts use checked arithmetic and are not conflated; no arbitrary UE-count or performance budget is added.
- [ ] Old records need no compatibility support and are never automatically migrated or deleted.
- [ ] Existing failure/cancellation behavior remains operational and withholds partial results.
- [ ] API documentation, frontend source/embedded assets, examples, and fixtures agree.
- [ ] `mise run fmt` and full `mise run ci` pass after the final implementation edit; EO/Angry Tests review is recorded.

## Handoff

Tickets 03 and 04 both start here and have no semantic dependency on each other. They may touch
the same timeline/lifecycle files, so integrate their changes deliberately and rerun full CI after
combining them. Neither ticket may weaken the complete successful path established here.
