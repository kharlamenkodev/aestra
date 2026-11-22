# 03: Report precise scenario violations and fail the whole job

**What to build:** An invalid scenario identifies the violated rule and its location. Malformed
catalog definitions stop startup; numerical violations fail the admitted job, appear in browser/API
job details with scenario/tick/UE context, and never publish a partial successful result.

**Blocked by:** 02 — Run independent multi-UE scenarios end to end.

**Status:** ready-for-agent

**Parent:** [Multi-UE specification](../spec.md), especially its validation matrix.

## Goal and non-goals

Implement the complete validation and diagnostic contract, reusing existing physical checks and
adding context where it is currently lost. Audit every matrix row and attach a test or an existing
test reference. This ticket is not permission to change the physical equations, support bounds,
noise convention, or tolerances.

Keep deterministic first-failure behavior, not exhaustive aggregation. Do not add scenario upload,
an invalid demonstration entry in the production catalog, recovery/resume, partial UE results, or
automatic input correction. Ticket 04 independently changes cancellation checkpoints; this ticket
must work with ticket 02's tick-level cancellation as well.

Read the parent, landed tickets 01–02, contributor standards, scientific contracts, and development
guide. The proposed error/report names are implementation guidance rather than existing APIs.

## Current failure path and its gaps

- `ScenarioCatalog::parse` aborts before readiness, but errors currently lose catalog identity.
  Parsing frames also loses the frame index when forwarding a generic failure.
- `NodeLimits` returns a generic string instead of an offending component, value, and bounds.
- Radio validation is inside `BudgetRadio::noise_w`; panel validation is inside `Panel::offsets`;
  element parameter validation is inside `Element::gain_dbi`. These numerical paths validate the
  current link, but do not preflight the configuration of every UE before output starts.
- Timeline catalog validation accepts carrier endpoints that the propagation model rejects.
- `EvaluationFailure::Budget` retains the core cause but not scenario, tick, or selected UE.
- `JobState::finish` matches the raw budget variant to select a code; wrapping errors carelessly
  would change that classification to an unrelated generic failure.
- The browser's `ErrorCard` displays only code and message. The persisted schema rejects unknown
  error properties, and the custom schema interpreter supports only a subset of JSON Schema.
- Terminal handling currently ignores CSV cleanup failures. A terminal record should remain
  terminal, but cleanup failure must reach the existing operational-failure reporting path.

## Architecture

Keep three responsibilities separate:

1. **Core support validation:** scientific values are accepted/rejected using the same rules the
   numerical evaluation uses. No HTTP, scenario ID, node ID, or JSON enters `sls-core`.
2. **Scenario context:** the server knows the document, configured node, frame index, and current
   link. It adds this context to the original typed cause without parsing human error messages.
3. **Error representation:** the job boundary produces the documented JSON error, and the browser
   renders it. Constructors bind data; validation and representation occur through trait behavior.

The existing public core evaluation seam remains the scientific acceptance seam. A narrow reusable
configuration-validity contract is justified here because both the core evaluator and the server's
preflight need the same checks; it must replace duplicated checks rather than create another list.

## Files to change

| File                                                                                                      | Work                                                                                                                               |
| --------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-core/src/lib.rs`                                                                              | Introduce/export shared configuration-validity and structured invalid-input reporting contracts; move parameter checks behind them |
| `crates/sls-core/src/array.rs`                                                                            | Implement panel validity and reuse it from array calculation without exposing fields                                               |
| `crates/sls-core/src/array/budget.rs`                                                                     | Implement shared-radio validity and reuse it in noise evaluation; preserve original errors/equations                               |
| `crates/sls-core/src/propagation.rs`                                                                      | Inspect existing typed `LosError` and strict bounds; change only if needed to share carrier validity without duplicating policy    |
| `crates/sls-server/src/workload/array.rs`, `src/workload/array/budget.rs`, `src/workload.rs`              | Adapt configured/default values to core validity; add contextual evaluation-failure variant and representation contract            |
| `crates/sls-server/src/workload/timeline.rs`                                                              | Preflight all immutable configurations; contextualize per-frame/per-link failures in canonical order                               |
| `crates/sls-server/src/workload/timeline/diagnostics.rs`                                                  | Proposed new private module for context, diagnostic adapters, and typed scenario causes if extracting them keeps timeline readable |
| `crates/sls-server/src/scenario.rs`                                                                       | Add scenario ID and source location to startup failures without swallowing the cause                                               |
| `crates/sls-server/src/evaluation.rs`                                                                     | Bind admitted scenario identity to timeline execution/error context                                                                |
| `crates/sls-server/src/jobs.rs`                                                                           | Render typed failure details, preserve stable code classification, propagate cleanup faults after terminal publication             |
| `crates/sls-server/src/lib.rs`                                                                            | Re-export any public error payload type required by public `EvaluationFailure`; no parser visibility changes                       |
| `crates/sls-server/src/run_record.rs`, `src/record_schema.rs`                                             | Validate supported error representation; preserve nonfailed-record invariants                                                      |
| `docs/api/persisted-observations-v1.json`, `implemented-openapi.json`, `openapi.yaml`, `server-api.md`    | Document/validate the new error context and validation phases                                                                      |
| `crates/sls-ui/web/src/api.ts`, `src/components/ErrorCard.tsx`, `src/components/Dashboard.test.tsx`       | Type and display useful contextual errors and original causes                                                                      |
| `crates/sls-ui/web/src/components/ErrorCard.test.tsx`                                                     | Proposed focused renderer tests for context, optional fields, and safe text                                                        |
| Existing core integration, server scenario/timeline/jobs, HTTP, record, and controlled-fixture test files | Add rule, context, serialization, and lifecycle coverage described below                                                           |
| `crates/sls-ui/dist/` and generated embedding if changed                                                  | Regenerate with the existing UI build task                                                                                         |

No parent-spec edit is required. Record implementation choices and test coverage in the ticket's
completion report or the relevant current product documentation, not by weakening the specification.

## Code to write

### 1. Consolidate immutable configuration validation

Introduce a core trait with one behavior, for example:

```rust
pub trait InputValidity {
    type Error;
    fn validity(&self) -> Result<(), Self::Error>;
}
```

Implement it for `Parameters`, `Panel`, and `BudgetRadio`, returning their existing error types.
Move existing parameter checks into these implementations; call them from `Element::gain_dbi`,
`Panel::offsets`, and `BudgetRadio::noise_w`. Keep angle checks in the element evaluation and keep
all equations unchanged. Preserve current error priority inside each existing single-link path.
No validation goes into `new`, `From`, `Default`, or a renamed factory.

The server preflight uses the actual resolved/default radio and node antenna inputs. Within the
existing array/configuration adapters, compose core values and invoke their validity contract;
do not make `PanelInput` or core domain fields public or create getters to work around privacy.
No fictitious pose or dummy link may be introduced just to trigger configuration validation.

Preflight order is shared radio, gNB antenna configuration, then UE antenna configurations in
lexicographic ID order. For each antenna validate panel then element parameters. Complete this
phase before opening/writing the result session. This ensures an invalid later UE's static panel
cannot be discovered only after another UE has already emitted observations.

Carrier and SCS already have catalog checks. Align the carrier check with the strict open interval
in the existing core contract. Prefer a reusable core carrier-validity behavior if sharing that
check requires a change; do not loosen the core to match the server's old closed interval.

### 2. Preserve typed causes while producing contextual diagnostics

Add an owned scenario-evaluation error that binds typed context and the original scientific cause.
Extend `EvaluationFailure` with a dedicated scenario variant. Do not put a scientific rejection
inside `Runtime`, which has different worker-lifetime semantics.

Use explicit context variants for configuration and link evaluation, rather than fake tick zero,
empty node IDs, or null collaborators. A configuration error identifies its configured field/node;
a link error includes tick/time and UE ID. For errors involving the whole link, do not invent an
offending endpoint. A schematic structure is:

```rust
enum ScenarioLocation {
    Configuration { scenario_id: String, scope: ConfigurationScope },
    Link { scenario_id: String, tick: u64, t_s: f64, ue_id: String },
}

pub struct ScenarioEvaluationError {
    location: ScenarioLocation,
    cause: ScenarioCause,
}
```

`ConfigurationScope` distinguishes shared radio, a named panel, and named element parameters.
`ScenarioCause` retains appropriate `BudgetError`, `InvalidInput`, or frame/configuration causes.
Constructors bind supplied values only. Implement `Display`, `Error::source`, and a small reporting
trait used by the job representation. Export only what the existing public error enum requires.

`InvalidInput` currently has private fields. Do not parse its `Display` text or expose getters.
Add a reporter pattern consistent with `BudgetReport`:

```rust
pub trait InvalidInputReport {
    type Observation;
    fn observation(
        &self,
        field: &str,
        value: f64,
        minimum: f64,
        maximum: f64,
    ) -> Self::Observation;
}

pub trait InvalidInputReporting {
    fn report<R: InvalidInputReport>(&self, report: &R) -> R::Observation;
}
```

Implement `InvalidInputReporting` for the existing error. The server report adds the known scope
and formats the observation; the core remains serialization-independent. Existing typed
`LosError::Invalid/Unsupported(field, value, requirement)` can be matched directly. Use the
endpoint name carried by zero/unresolved-response errors; do not infer it from an English message.

### 3. Pin the error representation

Keep existing code categories where they already describe the cause: unsupported link budget,
invalid link budget, zero/unresolved array response, unrepresentable link budget, and operational
worker failures. Add new stable codes only for newly distinguished structural failures and update
all schema whitelists in the same change.

Extend the serialized `JobError` with an optional context object, omitting inapplicable fields:

```json
{
  "code": "unsupported_link_budget_input",
  "message": "Scenario two-ue, tick 37, link gnb -> ue_1: horizontal distance is 5 m; expected 10 <= distance <= 5000 m",
  "context": {
    "scenario_id": "two-ue",
    "tick": 37,
    "t_s": 0.0185,
    "ue_id": "ue_1",
    "parameter": "/links/ue_1/horizontal_distance_m",
    "observed": "5",
    "expected": "10 <= horizontal distance <= 5000 m"
  },
  "cause": { "message": "original typed scientific cause rendered for the user" }
}
```

This is a proposed implementation wire shape, not a claim that the fields already exist. Use
strings for `observed` and `expected` so NaN/infinity and nonnumeric missing-field descriptions
can be represented safely without invalid JSON. Tick stays an integer and finite time stays numeric.
Use JSON Pointer escaping for node IDs in paths (`~` and `/` must be escaped). Authored paths use
`/nodes/...` or `/ticks/<index>/...`; derived link quantities use a documented `/links/<ue>/...`
namespace. Include `node_id` when a particular endpoint is known to be responsible.

Catalog errors use the same contextual principles in the returned startup error: scenario ID,
source span/line/column where available, and original parse cause. Do not invent an HTTP job error
when no job exists. Refactor pose checks to return a typed component/value/bounds failure so the
parser can identify which coordinate/angle failed. Enumerate frames before validation to retain
their index. Typed-pose decode failures must retain the best available source/path location; avoid
conversion to a contextless string before the catalog has attached its identity.

The current document decoder parses all poses into `TickState` before this enumeration. Refactor
that portion of the parser so errors can actually carry context: parse TOML syntax first, separate
the raw tick array from static configuration, then traverse raw frame tables in order and decode
each named node's pose at its known tick/node location. Validate the raw pose's field presence,
shape, and numeric bounds before canonical JSON conversion. Do not convert a nonfinite TOML float
through `serde_json::Value` first: that can lose the original NaN/infinity value and turn the
diagnostic into an unrelated missing/null-field error. Keep raw `toml::Value` only at the parsing
boundary, produce the existing canonical JSON frames after validation, and preserve syntax error
spans from the initial TOML parse. This is a parser implementation change, not a new input format
or a second numerical validation engine.

### 4. Map the validation matrix to phases

| Phase                          | Rules and ordering                                                                                                                 | Outcome                                                        |
| ------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Catalog document               | TOML, supported schema/kind/model, reserved authored counts, complete antenna-only static records                                  | Startup fails before readiness; source and scenario retained   |
| Catalog topology and frames    | Nonempty valid roster, nonempty ticks, exact frame membership, full poses, finite coordinate/angle envelopes; authored frame order | Startup fails; frame/node context where available              |
| Catalog shared selectors       | Matched-single polarization, supported SCS, strict carrier interval                                                                | Startup fails; offending selector identified                   |
| Worker configuration preflight | Radio; gNB panel/element; each UE panel/element in lexical order                                                                   | Whole job fails before result output; no invented tick         |
| Worker per-link physics        | Existing radio/propagation/array/response evaluation order for each tick and UE                                                    | First failing observation fails job with tick/link context     |
| Terminal persistence/output    | Write, finish/sync, publication, cleanup                                                                                           | Operational failure retains cause; no false scientific success |

Preserve current deterministic parse traversal where structural checks precede selector checks;
document the actual fixed order rather than promising a different global ordering for simultaneous
independent input errors. Publicly required runtime ordering is chronological ticks, lexical UEs,
and the documented preflight order above.

All numerical rows of the parent matrix must be covered: radio, panel, element, coordinates,
orientation, carrier, gNB/UE heights, horizontal/far-field separation, derived angle support,
array null/resolution, and representability. Existing core tests may satisfy a row. New tests should
cover missing boundary cases and transport/context behavior, not duplicate the full formula suite.

### 5. Persist/render the cause without breaking lifecycle rules

Update `EvaluationFailure::Display` and `source`, the code selection in `JobState::finish`, and
the persisted error schema together. Match typed variants; no downcasting. Ensure the contextual
wrapper still chooses the original scientific category. `Record::representation` already carries
the error `Value`, but `ObservationSchemas` validates its shape, so add context there explicitly.
Do not add unsupported `oneOf`/`anyOf` constructs to the restricted persisted-schema interpreter
just to describe optional fields; use its supported optional properties and application validation.

Keep the failed state and error after restart. `ErrorCard` displays the main message, meaningful
context, and original cause as React text, safely escaping node IDs. UI errors without context
continue to render. Do not add field-editing controls or expose result values in the browser.

After committing a failed/cancelled terminal record, attempt to discard partial output. Replace
the ignored cleanup result with propagation/reporting through the existing operational-failure
path. Keep the already committed terminal outcome; do not put an `error` on a cancelled record,
because that violates the existing nonfailed-record contract. A cleanup fault may leave a private
orphaned partial file, but must never produce a result summary or become successful output.
Do not conceal this failure with a fake success; exercise the returned failure and durable state.

## Tests to write and reuse

### Scientific support and preflight

Use `sls-core/tests/budget.rs`, `array.rs`, `element.rs`, `orientation.rs`, and `propagation.rs` as
the existing public scientific seams. Add dedicated validity/report tests alongside these where
needed, exercising the same support behavior that evaluation calls. Test valid exact endpoints,
invalid just-outside values, and nonfinite values separately where their semantics differ.

- `rejects_both_carrier_endpoints_consistently`: separate lower/upper cases through catalog and core.
- `rejects_an_invalid_later_ue_configuration_before_output`: real preflight, recording writer;
  invalid UE panel/element is identified before any row is emitted.
- `retains_the_invalid_core_field_in_the_report`: private fields remain private but reporting
  preserves field/value/bounds without string parsing.
- Preserve existing formula/reference tests byte-for-byte in meaning. Do not relax tolerances.

### Parser and timeline contextual behavior

Add/extend tests in `src/scenario_tests.rs` and `src/workload/timeline_tests.rs`:

| Proposed test                                       | Specific threatened behavior                    |
| --------------------------------------------------- | ----------------------------------------------- |
| `names_the_scenario_in_a_catalog_parse_failure`     | Startup error loses identity                    |
| `identifies_the_missing_pose_at_its_tick`           | Shape error loses frame/node context            |
| `identifies_the_out_of_range_coordinate_component`  | Generic pose string hides offending value       |
| `reports_a_later_ue_geometry_failure`               | Only first UE is checked or wrong UE is blamed  |
| `reports_a_later_tick_geometry_failure`             | Only tick zero is validated                     |
| `selects_the_first_failure_in_canonical_link_order` | Nondeterministic map/declaration ordering       |
| `retains_the_original_scientific_failure_category`  | Context wrapper becomes generic runtime failure |
| `reports_configuration_failure_without_a_fake_tick` | Preflight context is fabricated                 |
| `formats_nonfinite_values_as_safe_diagnostic_text`  | Serialization fails while reporting bad input   |

For a late geometry failure, use initially valid small frames and then place one UE 5 m horizontally
from the gNB. This passes coordinate-envelope checks but violates the real propagation bound.
Keep an unrelated UE valid to prove the job fails instead of skipping only the bad link.

### Lifecycle, HTTP, record, and browser behavior

- Use existing `src/jobs/tests.rs` lifecycle support to verify failed jobs publish no CSV and
  cleanup faults are observable after terminal state is committed.
- Use the controlled `JobEvaluation` seam in HTTP test support to deliver a real core-generated
  failure with scenario context, then assert the response and reopened record. These tests prove
  serialization/lifecycle behavior; the timeline tests prove actual tick/UE attachment. Do not add
  an invalid bundled scenario or a production test-only input route.
- Extend `tests/run_records.rs` for supported contextual errors and rejection of malformed context.
  Keep runtime, panic, cancellation, and successful-record invariants intact.
- Add focused Vitest renderer cases: complete link context, shared-radio error without a tick,
  error without context, and safely escaped node text. A full browser physics failure suite is
  unnecessary; existing browser lifecycle tests remain part of the final gate.

Each test has one observable contract and specific diagnostics. Event-coordinated fixtures own
their resources; constructors only bind. No log-string assertions, private-field access, sleeps,
mock framework, or expected numerical result obtained from production formulas.

## Implementation sequence

1. Inventory parent matrix rows against existing tests; record gaps before coding.
2. Extract reusable core validity/report behavior and prove existing scientific tests unchanged.
3. Add server preflight and typed location/cause wrappers; test small real evaluations and parser errors.
4. Update failure classification, serialization, persisted schemas, and lifecycle cleanup propagation together.
5. Render context in the browser and update current API/validation documentation; rebuild UI artifacts.
6. Run focused tests, formatting, complete `mise run ci`, and explicit design review.

## Acceptance criteria

- [ ] Every rule in the parent validation matrix has identified executable coverage at the appropriate seam.
- [ ] Shared radio and every node's immutable antenna configuration are checked before any result row.
- [ ] Catalog definitions fail before readiness with source/scenario context; no job is invented.
- [ ] Runtime failures identify the correct tick/link/node/parameter where applicable and preserve the typed cause/category.
- [ ] First-failure behavior is deterministic; valid remaining UEs never turn a failed job into partial success.
- [ ] Carrier endpoints are consistently rejected without changing accepted physical bounds or equations.
- [ ] Error JSON, persisted record validation, restart behavior, OpenAPI, and browser rendering agree.
- [ ] Nonfinite offending values and arbitrary node text are safely representable in diagnostics.
- [ ] Failed/cancelled jobs publish no result; cleanup failure is reported without reverting terminal state or inventing success.
- [ ] Core references and existing one-/two-UE successful workflows remain unchanged.
- [ ] `mise run fmt` and full `mise run ci` pass after final edits; EO and Angry Tests compliance is reviewed separately.

## Coordination with ticket 04

Both tickets may edit the timeline and job lifecycle. Ticket 03 owns typed error mapping,
preflight, and cleanup-failure reporting. Ticket 04 owns the placement of repeated cancellation
checkpoints and its synchronization fixtures. Neither depends on the other's behavior; preserve
both changes when resolving textual conflicts and rerun the complete gate after integration.
