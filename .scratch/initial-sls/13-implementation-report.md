# 13: Introduce the scenario file format and validation — implementation report

## Baseline and scope

- Baseline: `main` at `28fbeb49552149386013f4bec1a32724c1bc8390` (implementation worktree
  off the parent-coordinated `main` checkout).
- Scope delivered: admission/validation only for `link.uma-los.timeline`
  (ticket 13). Tick execution (14), streaming (15), incremental results (16)
  and the evaluation scenario (17) are NOT implemented.
- The worktree is intentionally UNCOMMITTED for independent review; `git status`
  shows only the files listed below as modified/untracked. No other tickets,
  reviews, threads, or main modifications were touched.

## Pre-chosen contract

The contract was `.scratch/initial-sls/issues/13-introduce-scenario-file-format.md`,
followed literally: exact wire records with `deny_unknown_fields`, the eight
validation rules in the stated order, the deterministic frozen snapshot,
`BudgetReference`-based provenance plus `time_convention:
"slot-aligned-ticks-v1"`, and the temporary `controlled()` stub that ticket 14
replaces.

## Review HOLD fixes (finding-to-fix mapping)

Re-review findings from the parent review, all addressed:

1. **Untested validation branches.** Added one-assertion tests for the carrier
   range (`rejects_an_out_of_range_carrier`), tick-frame exact-dynamic-nodes
   guard (`rejects_an_extra_node_in_a_tick`), tick position range
   (`rejects_an_out_of_range_tick_position`), tick orientation range
   (`rejects_an_out_of_range_tick_orientation`), plus a public HTTP case
   `rejects_an_out_of_range_tick_position_with_422` (422
   `invalid_configuration`). Unit suite grows 13 → 18; HTTP suite 2 → 3.
2. **Static-node bounds.** `resolved()` now applies the same finite/range
   checks to a static node's `position_m` ([-10000,10000] m) and `orientation`
   angles ([-180,180] deg) as to tick state (in the rule-6 static branch,
   before the static-in-tick check). New test
   `rejects_an_out_of_range_static_node_position`. Messages unified to
   field-named forms ("position_m must be finite within [-10000,10000]",
   "orientation must be finite within [-180,180]") so static and dynamic
   violations read identically; `server-api.md` prose updated to state that
   static node declarations are bounded at admission the same way as tick
   state. Correction recorded: this extends the brief's rule 7 (which names
   only `TickState`) to static node declarations, per the review; the intent
   of the bounds contract is that no position/orientation enters the frozen
   snapshot outside the documented envelope.
3. **"seven" leftovers.** `openapi.yaml` submitJob summary and the identical
   `implemented-openapi.json` now say "eight supported workloads";
   YAML → JSON regeneration re-verified (`json.load` round-trip equality and
   targeted asserts on the new keys).
4. **Request schema tightened.** `TimelineConfiguration.nodes` gains
   `required: [gnb, ue]` and request `ticks` gains `minItems: 1` in both
   OpenAPI artifacts (the resolved schema already had `minItems: 1`). The
   static/dynamic pairing remains documented in the schema description and
   `server-api.md` prose (JSON Schema cannot express it cleanly).
5. **Fixture no longer asserts; substring pins.** `rejection()` (which called
   `expect_err` inside the fixture) is removed; every test asserts directly on
   `resolved()` (or the workload for the NaN injection). Rejection tests now
   assert a stable rule-specific substring (field name or range token, e.g.
   `"gnb"`, `"subcarrier_spacing_hz"`, `"[-10000,10000]"`,
   `"exactly the dynamic nodes"`) via `map_err(|message| message.contains(..))`
   compared against `Err(true)`, so message wording may evolve without
   breaking the contract tests; see the second re-review section below for the
   corrected substring-uniqueness statement. The two positive tests and the
   replay test keep exact `Ok` equality
   against fixed reference literals.
6. **En-dash normalization (nit, accepted).** `implemented-openapi.json`
   carries literal UTF-8 en-dashes (`–`, e.g. in the TR 38.901 clause ranges)
   instead of `\u2013` escapes; this is dprint's JSON normalization and
   `mise run fmt` re-applies it, so it is kept and not hand-reverted.

## Second re-review fixes (finding-to-fix mapping)

Second re-review findings, all addressed:

1. **Static-node orientation bounds test.** Added
   `rejects_an_out_of_range_static_node_orientation` (static
   `gnb.orientation.bearing_deg = 300`, asserting the stable `[-180,180]`
   substring); the previously zero-hit orientation branch
   (timeline.rs static-branch angle check) is now exercised.
2. **Accurate coverage wording** (see the corrected statements in the gate
   section below; the earlier "all previously uncovered branches are
   exercised" claim was wrong and is removed).
3. **Optional, done:** `rejects_an_unsupported_schema_version` and
   `rejects_an_unsupported_model_or_revision` now cover the schema/model
   branches (timeline.rs rule 1), so the reviewer's "acknowledged-optional"
   category is closed rather than left uncovered.
4. **Optional, done — substring claim corrected and tightened.** The report
   no longer claims pairwise-distinct substrings. Overlaps were real:
   `[-10000,10000]` is intentionally shared by the static-position and
   tick-position tests (same rule family), and the loose `exactly` /
   `ue node` substrings could match neighbouring rules' messages. Tightened to
   unambiguous rule-specific tokens (`exactly the gnb and ue`,
   `contain a ue node`); the accurate statement is now: rejection tests pin
   rule-specific substrings, and tests exercising the same rule family may
   share a range token by design.

**Recorded, unchanged:** the temporary `controlled()` Runtime stub means an
admitted timeline job that reaches the worker terminates the worker/boot
before `jobs.finish` (existing `EvaluationFailure::Runtime` semantics,
`executor.rs` intercepts it before terminal publication). This is the
brief-mandated temporary behavior; ticket 14 replaces the stub with real tick
execution. No persisted terminal record is written by the stub path, so
persisted-record validation is unaffected, and admission stays fully
functional (response delivery completes before the serve loop observes the
worker fault).

## Files changed

New:

- `crates/sls-server/src/workload/timeline.rs` — `TimelineInput`, `NodeConfig`,
  `TickState` wire records; `TimelineWorkload::resolved()` (validation + frozen
  snapshot) and `provenance()`; private `nodes()`/`ticks()` snapshot builders.
- `crates/sls-server/src/workload/timeline_tests.rs` — 18 unit tests.
- `crates/sls-server/tests/http/timeline.rs` — 3 HTTP integration tests.

Modified:

- `crates/sls-server/src/workload.rs` — `Configuration::Timeline`, module
  declaration + `pub(crate) use`, `selection()`/`resolved()`/`provenance()`
  arms, temporary `controlled()` stub (exactly the brief's snippet).
- `crates/sls-server/src/workload/array.rs` — `PanelInput` and
  `BudgetReference`/`Radio`/`RadioInput` re-export widened to
  `pub(in crate::workload)` (visibility only).
- `crates/sls-server/src/workload/array/budget.rs` — `RadioInput`, `Radio`,
  `ResolvedRadio` (and its `subcarrier_spacing_hz` field), `BudgetReference`
  widened to `pub(in crate::workload)` (visibility only; no behavior change).
- `crates/sls-server/src/service.rs` — `GET /v1/server` advertises the eighth
  workload kind and the `uma-los-timeline-v1` model revision.
- `crates/sls-server/tests/http.rs` — the three pinned capability tests retain
  the prior seven workloads/revisions and advertise the timeline kind and
  revision.
- `docs/api/openapi.yaml`, `docs/api/implemented-openapi.json` — identical;
  new `TimelineConfiguration` (with `nodes.required` and request
  `ticks.minItems`), `TimelineModelSelection`, `TimelineNode`,
  `TimelineTickState`, `TimelineResolvedConfiguration`, `TimelineResolvedNode`,
  `TimelineProvenance` schemas; `Configuration`/`ResolvedConfiguration`/
  `Provenance` oneOf entries; Server workload/revision enums, submitJob
  summary and descriptions.
- `docs/api/server-api.md` — timeline admission section (schema, validation
  including static-node bounds, frozen snapshot, provenance, explicit
  "execution not implemented yet").

The seven existing workloads, `sls-core`, persistence/recovery and scientific
fixtures are byte-identical (only visibility modifiers and advertisement
strings changed; no behavior).

## Corrections recorded (brief vs codebase)

1. **Visibility of `TimelineInput`/`TimelineWorkload`.** The brief's wire
   records say `pub(in crate::workload)`, but the brief's own wiring line
   `pub(crate) use timeline::{TimelineInput, TimelineWorkload};` cannot compile
   with that visibility (private-in-public re-export). Implemented the brief's
   intent with `pub(crate)`, matching the existing `ArrayInput`/`BudgetInput`
   pattern.
2. **`super::array::budget::RadioInput` path.** The `budget` module is private
   to `workload::array`; the records are reused through a
   `pub(in crate::workload)` re-export in `array.rs` (same types, same fields).
3. **Static-node finiteness.** The brief's rule 7 validates finiteness/bounds
   only for `TickState`; the review directed the same checks for static node
   declarations, which is now implemented and documented above.
4. **Added unit tests beyond the listed twelve:**
   `reresolves_the_frozen_snapshot_identically` (deterministic replay),
   `rejects_an_out_of_range_carrier`, `rejects_an_out_of_range_tick_position`,
   `rejects_an_out_of_range_tick_orientation`, `rejects_an_extra_node_in_a_tick`,
   `rejects_an_out_of_range_static_node_position`,
   `rejects_an_out_of_range_static_node_orientation`,
   `rejects_an_unsupported_schema_version`,
   `rejects_an_unsupported_model_or_revision` — mandated by the reviews to
   close validation-branch coverage gaps.

## Acceptance evidence

- 21 unit tests, all verb-led, one `assert_eq!`, expected AND observed with
  diagnostic messages, each <12 nonblank body lines:
  `resolves_a_valid_scenario_with_a_static_gnb_and_dynamic_ue`,
  `rejects_a_scenario_missing_the_gnb_node`, `rejects_a_scenario_missing_the_ue_node`,
  `rejects_an_unknown_node`, `rejects_an_out_of_range_carrier`,
  `rejects_an_unsupported_schema_version`, `rejects_an_unsupported_model_or_revision`,
  `rejects_a_dynamic_node_missing_from_a_tick`,
  `rejects_a_static_node_present_in_a_tick`, `rejects_an_extra_node_in_a_tick`,
  `rejects_a_half_static_node`, `rejects_an_out_of_range_static_node_position`,
  `rejects_an_out_of_range_static_node_orientation`,
  `rejects_a_nonfinite_tick_position`, `rejects_an_out_of_range_tick_position`,
  `rejects_an_out_of_range_tick_orientation`,
  `rejects_an_unsupported_subcarrier_spacing`, `rejects_an_empty_tick_sequence`,
  `pins_the_resolved_snapshot_defaults`, `reresolves_the_frozen_snapshot_identically`,
  `rejects_an_unsupported_polarization`.
- 3 HTTP integration tests with owned temp runtime/project and ephemeral port
  (existing `EndpointCase` harness): `admits_a_valid_timeline_scenario_with_the_frozen_snapshot`
  (202 + resolved snapshot equality), `rejects_an_invalid_timeline_scenario_with_422`
  (unknown node → 422 `invalid_configuration`),
  `rejects_an_out_of_range_tick_position_with_422` (tick validation error → 422
  `invalid_configuration`).
- Validation order implemented as rules 1–8 with the review-mandated static-node
  bounds inside rule 6's static branch; every rejection happens before
  queueing with a rule-specific diagnostic.

## Final gate result

`mise run fmt` applied; complete plain `mise run ci` run after the final edit:

- All 18 stages PASS (stages.tsv: preflight, fmt:check, check, test:smoke,
  clippy, docs, lint:workflows, lint:shell, lint:spelling, machete, deny,
  lint:commits, test:unit, test:integration, test:e2e, test:doc, coverage,
  ci:artifacts). No retries, no overlapping collectors, unchanged
  workers/deadlines/thresholds.
- Final instrumented run: **991 tests, 991 passed, 0 failed, 0 skipped** (982
  pre-review + 6 from the first re-review + 3 from the second re-review).
- Coverage totals: lines 96.52%, functions 96.39%, regions 93.12% (thresholds
  ≥95/≥95/≥90). `workload/timeline.rs`: 99.45% lines, 98.29% regions, 100%
  functions (per-file line threshold ≥90).
- Accurate coverage statement (correcting the earlier overclaim): the
  review-flagged branches are now exercised — carrier range, tick-frame
  exact-dynamic-nodes guard, tick position/orientation bounds, static-node
  position/orientation bounds (timeline.rs rule-6 static branch), and the
  schema/model branches (rule 1) via the two added tests. The single remaining
  zero-hit line in `timeline.rs` is the error arm of the panel serialization
  (`serde_json::to_value(panel).map_err(..)`), which is unreachable in practice
  because the derived `Serialize` implementation for `PanelInput` cannot fail;
  it is kept as a defensive cause-preserving arm and recorded here as
  acknowledged-optional. No other zero-hit branches remain in the new code.

## Manual EO/Angry audit

EO: wire records carry no behavior and use `deny_unknown_fields`;
`TimelineWorkload` binds `&TimelineInput`, exposes behavior only through the
existing 2-method `Evaluation` trait, and keeps private helpers (`nodes()`,
`ticks()`) acting on its own state; no getters, statics, mutable caches or
interior mutability; construction binds only; existing objects (`Pattern`,
`EndpointPattern`, `Radio`, `BudgetReference`, `PanelInput`, `RadioInput`,
`Model`, `Orientation`, `ElementParameters`) are reused instead of duplicating
defaults; errors keep causes (`AdmissionError::Configuration` preserves the
serde error; no `unwrap`/`expect`/downcasting in production). Known temporary
behavior mandated by the brief: the `controlled()` stub returns a `Runtime`
failure until ticket 14 — see "Recorded, unchanged" above.

Angry: every test is verb-led, single-assertion, under twelve nonblank lines,
with expected and observed values and a failure explanation; each test owns its
fixture; fixtures never assert (the review finding 5 fix); HTTP tests reuse the
owned-server harness (ephemeral port, bounded readiness and timeouts, no
network). Fixtures bind raw wire documents and fixed reference literals; they
never compute the expected answer. Rejection tests pin stable rule-specific
substrings rather than internal message wording. One limitation: JSON cannot
transport nonfinite doubles, so `rejects_a_nonfinite_tick_position` injects
`f64::NAN` into the decoded wire record directly; production JSON/TOML paths
reject nonfinite numbers earlier.

## Failure history

- Two test cycles during initial development: visibility errors on the new
  module paths and a `ResolvedRadio` private-field error — caught by
  `cargo check`/`cargo test` before CI.
- A first full CI run was started, then deliberately stopped before completion
  after the audit found the cause-dropping `map_err(|_| ...)` and the
  fixture-constructor parsing; both were fixed, a replay test was added, and
  the complete plain `mise run ci` passed (982 tests).
- After the review HOLD, findings 1–6 were fixed; the first re-run failed at
  `lint:spelling` because the report contained a bare bb thread identifier
  (typos flags that three-letter token); reworded, and the complete plain
  `mise run ci` was rerun from scratch with the result above (988 tests). No
  other stage ever failed in a final run.
- After the second HOLD: the mandatory static-node-orientation test was added,
  the two optional schema/model tests were added, two rejection substrings were
  tightened, and the coverage wording was corrected; the complete plain
  `mise run ci` then passed on the first attempt (991 tests). The final report
  edits are prose-only; `fmt:check` (rustfmt/taplo/dprint/shfmt) and
  `lint:spelling` (typos) were rerun and pass.

## Re-review readiness

All first-round findings (four required, two preferable, one nit accepted) and
all second-round findings (one required, two optional done) are addressed with
accurate coverage wording; the tree remains UNCOMMITTED; the full 18-stage
gate is green on the final code edit. Ready for re-review.
