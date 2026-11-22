# 01: Require complete node poses in every tick

**What to build:** Both existing one-UE scenarios launch from the browser and complete with the
same physical observations, using a uniform scenario representation in which every frame contains
the complete gNB and UE poses. Stationary nodes repeat their poses instead of using static fields.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

**Parent:** [Multi-UE specification](../spec.md).

## Read first

Read the parent specification, `CONTRIBUTING.md`, the EO and Angry Tests standards, the domain
glossary, ADRs 0001–0004, and `docs/development.md`. The current implementation was inspected while
writing this plan. Symbol names below are navigation aids; inspect the dependency's final code
before editing. Code sketches describe interfaces and algorithms, not pre-tested drop-in patches.

## Goal and non-goals

This is the preparatory vertical slice: scenario authoring, catalog loading, admitted configuration,
evaluation, persisted records, API description, and existing user workflows agree on explicit poses.
It must land green on its own.

Keep exactly `gnb` and `ue` in this ticket. Keep one row per tick and the existing result columns.
Do not add the two-UE catalog entry, UE counts, per-UE result identity, detailed scientific
diagnostics, or finer cancellation polling; tickets 02–04 own those additions. Do not broaden any
physical bound or change a scientific formula.

## Current behavior to replace

- `TimelineInput` owns a named map of `NodeConfig`; each configuration can contain static
  `position_m` and `orientation` or omit both.
- `TimelineWorkload::nodes()` copies static poses into resolved configuration. `state()` selects
  a static pose before consulting a frame.
- `FrameContract` computes only the dynamic names, and its constructor currently performs this
  work with a silent fallback to an empty list.
- The two committed scenario generators put the gNB pose in static configuration and only the UE
  in frames. Small tests and persisted snapshots repeat that representation.
- `Workload::resolved()` has a generic schema-1 guard before dispatching to the timeline. Updating
  only the timeline's own schema check would break record validation through this second path.

## Architecture

The parse remains in the workload module, where `TimelineInput` is visible. The catalog binds
embedded documents and parses them before readiness; it does not interpret poses. The numerical
engine continues receiving two ordinary positioned endpoints for each link calculation.

Use the existing seams: parsing a scenario document, validating a frame, evaluating a timeline,
writing a result, and validating a stored job. No new HTTP route, test-only public parser, or
separate crate is needed.

The relevant wire records become:

```rust
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeConfig {
    panel: Option<PanelInput>,
    element_parameters: Option<ElementParameters>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TickState {
    position_m: [f64; 3],
    orientation: Orientation,
}
```

`NodeConfig` and `TickState` are serialization records, not publicly mutable domain objects.
Keep their fields private. Do not remove `deny_unknown_fields`: it makes old static poses an
explicit error instead of silently ignoring them.

Replace constructor work and receiver-less parsing in the touched scenario path with explicit
behavior. These proposed names can be adapted to existing naming while preserving the contracts:

```rust
pub(crate) struct ScenarioText<'a> {
    text: &'a str,
}

pub(crate) trait ScenarioParsing {
    fn parsed(&self) -> Result<TimelineScenario, crate::Failure>;
}

pub(crate) struct FrameContract<'a> {
    nodes: &'a serde_json::Value,
}

pub(crate) trait FrameValidation {
    fn frame(&self, input: serde_json::Value)
        -> Result<serde_json::Value, crate::Failure>;
}
```

Both `new` constructors only bind their arguments. `ScenarioParsing::parsed` owns deserialization,
configuration resolution, frame validation, and checked tick counting. `FrameValidation::frame`
checks the configured node object and each input frame. A malformed configured node map is an
error, never an empty-roster default. Re-export only crate-private names needed by the catalog.
The existing `TimelineScenario` may remain a parsed boundary record; do not turn it into a new
bag of public domain state.

## Files and exact responsibilities

| File                                                                                                                               | Work                                                                                                                                   |
| ---------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/sls-server/src/workload/timeline.rs`                                                                                       | Remove static pose fields/branches; implement all-node frame validation and explicit parsing behavior; change timeline format identity |
| `crates/sls-server/src/workload.rs`                                                                                                | Delegate timeline resolution before the ingredient schema-1 guard; update timeline revision selection and crate-private re-exports     |
| `crates/sls-server/src/scenario.rs`                                                                                                | Use the workload-owned parser; remove the redundant local parsing wrapper; preserve parse-before-readiness behavior                    |
| `crates/sls-server/src/evaluation.rs`                                                                                              | Audit deserialization and comments against the new configuration; keep existing numerical call path                                    |
| `crates/sls-server/src/run_record.rs`                                                                                              | Ensure new timeline configurations round-trip through resolution/provenance validation; retain server-owned tick-count handling        |
| `docs/science/reference/scenario/generate.py` and `evaluation.toml`                                                                | Emit the gNB pose in every tick; remove static poses; preserve existing UE sample arithmetic                                           |
| `docs/examples/boresight-crossing/generate.py` and `boresight-crossing.toml`                                                       | Perform the same representation change without changing lateral samples                                                                |
| `docs/science/reference/scenario/independent.json`                                                                                 | Normally unchanged; if format/provenance metadata must change, keep all expected numerical values and physical inputs intact           |
| `crates/sls-server/src/scenario_tests.rs`, `src/workload/timeline_tests.rs`, `src/evaluation_tests.rs`, `src/jobs/tests.rs`        | Convert small fixtures; add the behavior checks listed below                                                                           |
| `crates/sls-server/tests/fixtures/persisted-timeline.json`, `tests/run_records.rs`, `tests/records.rs`, `tests/e2e/persistence.rs` | Update current-format snapshots and exercise reopen; old-format support is not required                                                |
| `crates/sls-server/tests/http/scenarios.rs` and `tests/support/scenario.rs`                                                        | Retain both catalog workflows and physical reference assertions                                                                        |
| `crates/sls-cli/tests/e2e/scenario.rs` and `tests/support/scenario.rs`                                                             | Keep real-executable geometry, time, numerical, and CSV regressions valid                                                              |
| `docs/api/openapi.yaml`, `docs/api/implemented-openapi.json`, `docs/api/persisted-observations-v1.json`                            | Update timeline node/format documentation and relevant constraints; preserve ingredient shapes                                         |
| `docs/api/server-api.md`, both scenario READMEs, `docs/specs/initial-sls.md` where it describes current behavior                   | Explain complete all-node frames and current time sampling                                                                             |
| `crates/sls-ui/web` test fixtures mentioning timeline revision or resolved static poses                                            | Update those expectations; no new UI controls or layout changes                                                                        |

Search for additional current consumers using:

```sh
rg -n 'uma-los-timeline-v1|dynamic nodes|static node|FrameContract|TimelineScenario::parse' crates docs
rg -n 'position_m|schema_version' crates/sls-server/tests/fixtures/persisted-timeline.json
```

Do not mass-rewrite historical `.scratch` plans or all schema-1 ingredient fixtures.

## Code to write, in order

### 1. Make the format break explicit

Use timeline `schema_version = 2` and model revision `uma-los-timeline-v2` for this ticket.
Keep the model ID and workload kind unchanged. Ingredient workload schemas and model revisions
remain unchanged. The persisted outer record envelope can remain version 1: its timeline
configuration/provenance already identify the incompatible format.

Handle `Configuration::Timeline` before the generic schema-1 validation in
`Workload::resolved()`. Both direct catalog parsing and `RunRecord` validation must reach the same
timeline-specific resolver. Update timeline provenance and its current-format fixtures together.
Reject old static-pose inputs explicitly; never migrate or delete user job files.

### 2. Resolve identity without resolving a pose

`TimelineWorkload::nodes()` resolves each node's element parameters and retains/resolves antenna
configuration using the existing defaults. It must never produce `position_m` or `orientation`.
Remove the unused `Endpoint`/`EndpointPattern` imports if only the old static branch needed them.

Keep the existing shared radio defaults. Configuration validation still requires exactly `gnb`
and `ue` until ticket 02. Retain current physical rejection behavior; ticket 03 adds richer context.

### 3. Validate complete frames and resolve endpoints from them

For every frame:

1. Decode the frame into the typed named pose map, rejecting unknown/missing pose fields.
2. Require the frame's keys to equal all configured node keys. Compare both cardinality and names.
3. Validate each coordinate and angle with the existing accepted ranges.
4. Return the canonical frame representation or the original failure.

In `state(name, frame)`, look up the node's antenna configuration and the frame's complete pose.
Construct the existing `EndpointState` from those collaborators. Delete the static branch and
the wording that implies a missing frame entry is acceptable for stationary nodes. Never default
missing geometry to zero, identity orientation, or the previous frame.

Parsing owns `ticks.take()`, then resolves the static configuration without authored tick data,
validates all frames, and converts frame length using `u64::try_from`. The catalog still parses
once and shares immutable definitions with the worker.

### 4. Convert generators and fixtures together

Change generator frame output, not the movement equations. For Move Away, retain the existing
endpoint-inclusive `i / (N - 1)` sampling, including x = 200 at tick 19,999 and time 9.9995 s.
For Perpendicular Crossing, retain its 30,000 samples and existing endpoints/timestamps.

The Move Away reference generator currently derives the gNB pose from the static node. Update
`EndpointGeometry.configuration()` to compose both endpoint poses from the selected frame while
retaining panel/element configuration. Do not accidentally remove the gNB from the independent
budget input or regenerate expectations using production Rust.

Regenerate only the intended scenario documents. Use the existing offline reference environment
if regeneration requires it; do not add Python to Rust runtime or CI. If you touch a procedural
generator helper, refactor the touched behavior into the project's compliant object/Protocol
style rather than copying receiver-less utilities into new code.

### 5. Update contracts and prove existing workflows still work

Update both served JSON OpenAPI and source YAML. `TimelineResolvedNode` no longer documents pose
fields. Retain the existing CSV header and one-row-per-tick semantics for this ticket.
Update the browser's current-format fixtures when necessary; rebuild embedded assets only if
frontend source changes, using the repository task rather than editing generated bytes.

## Tests to write or adapt

Use the named examples as proposed test names; each test has one assertion and a fixture returning
an observation or `Result`. Fixtures acquire resources during explicit behavior and never assert
or panic to manufacture a verdict.

| Proposed test                                    | Location / seam                                                  | Defect it must detect                                         |
| ------------------------------------------------ | ---------------------------------------------------------------- | ------------------------------------------------------------- |
| `requires_every_declared_node_in_each_frame`     | Server scenario parser                                           | Omitting the stationary gNB still passes                      |
| `rejects_a_pose_in_static_node_configuration`    | Parser; separate coordinate and orientation cases                | Removed fields are ignored instead of rejected                |
| `rejects_an_incomplete_node_pose`                | Parser; separate missing position/orientation/component cases    | Identity/default pose is silently invented                    |
| `rejects_an_unexpected_frame_node`               | Parser                                                           | Extra frame state is ignored                                  |
| `preserves_repeated_stationary_poses`            | Small timeline with real core and CSV                            | Static behavior still depends on static configuration         |
| `uses_the_current_gnb_pose_for_each_observation` | Small moving-gNB timeline                                        | Evaluation reuses tick-zero gNB geometry                      |
| `uses_the_current_endpoint_orientation`          | Small timeline against existing independent orientation evidence | Orientation is cached or ignored                              |
| `reopens_a_job_with_the_explicit_pose_format`    | Existing record/restart seams                                    | Generic schema-1 guard rejects the new configuration          |
| Existing Move Away and Crossing reference tests  | HTTP and executable workflows                                    | Generator conversion changes physical inputs or time sampling |

Add an exact roster test before changing numerical evaluation. Move tests of private record
shape through parser/evaluation observations where possible. Do not test constructors or add
visibility just to inspect private fields. Preserve existing independent tolerances.

## Common mistakes and review checklist

- Removing static fields from the decoder without converting bundled TOML prevents server startup.
- Updating only the direct parser misses the generic `Workload` resolver used on stored records.
- A snapshot with a correct configuration but an old provenance revision is still invalid.
- Putting all-node frames into resolved static configuration changes the storage contract; keep
  them in the catalog's frame sequence.
- Changing old trajectory arithmetic to the new two-UE formula changes accepted samples; do not.
- Existing `FrameContract::new` does computation, and existing tests contain imperative fixture
  shortcuts. Changed code must satisfy current standards rather than preserve those patterns.

## Verification and acceptance criteria

During development use focused server library, HTTP, and scenario process tests. These are feedback
loops only. After the final source/test/fixture edit run `mise run fmt`, then `mise run ci` in full.
Report the actual failed stage if blocked. Review EO and Angry Tests separately.

- [ ] Both existing catalog scenarios still launch from the browser and complete successfully.
- [ ] Every authored frame includes complete gNB and UE poses; static poses are rejected.
- [ ] New-format configuration and provenance survive admission, evaluation, job-detail read, and restart.
- [ ] Original sample positions, times, link-budget reference agreement, and CSV column order remain unchanged.
- [ ] Moving gNB and changing-orientation tests exercise frame-driven behavior without broadening physics.
- [ ] Current schemas, examples, fixture data, and documentation agree on the format.
- [ ] No old job file is automatically rewritten or deleted; no new product surface is added.
- [ ] Full local `mise run ci` passes after final implementation edits; EO/Angry Tests review is recorded.

## Handoff to ticket 02

Ticket 02 starts from an all-node, schema-2 frame pipeline with exactly one UE. It can extend the
roster and result dimensions without retaining a static-node branch. Its additional result/model
revision must be applied consistently to the same catalog, dispatch, record, and documentation paths.
