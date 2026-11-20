# 01: Scenario catalog and scenario listing

**Blocked by:** None (can start immediately).

**Status:** completed

> Read first: `crates/sls-server/src/service.rs` (`Routes`, the `/v1/server` capability reply, the
> `_` fallback dispatch), `crates/sls-server/src/workload/timeline.rs` (`TimelineInput`,
> `TimelineWorkload::resolved`, `FrameContract`, `NodeLimits`), `crates/sls-server/src/workload.rs`
> (the `Configuration` enum), `crates/sls-server/tests/http/presets.rs` and
> `tests/http/support/{resources,space}.rs` (the HTTP test harness),
> `crates/sls-ui/src/assets_generated.rs` (the `include_bytes!` embedding precedent), and
> `docs/science/reference/scenario/evaluation.toml` + `docs/examples/boresight-crossing/boresight-crossing.toml`
> (the two canonical TOMLs).

## Goal & non-goals

**Goal.** The server embeds the two canonical scenario TOMLs, parses each once at startup into a
static configuration and ordered tick frames (validating finiteness and the dynamic-node contract),
and serves a metadata-only catalog through `GET /v1/scenarios`. A client lists scenarios and sees
`id`, `label`, `description`, `tags`, `trajectory`, and `tick_count` — never configuration or tick
content.

**Non-goals.** No launch route (ticket 03). No evaluation change (ticket 02). No UI/CLI change
(later items). The legacy config-admission + `/ticks` path stays untouched. Removing the seven
non-timeline kinds, `/ticks`, and the preset assets is item 3 of the plan, not here.

## Architecture

Two new pieces, split to respect module ownership:

- **`workload` owns the parse** (it owns `TimelineInput` and its `pub(in crate::workload)` `ticks`
  field). A new `TimelineScenario` value holds the outcome of parsing one TOML: the resolved
  `configuration`, the ordered `frames`, and the `tick_count`. Parsing reuses the existing
  `TimelineWorkload::resolved()` (so the resolved configuration is byte-identical to what the legacy
  path produces) and `FrameContract` (so frames are validated the same way streamed frames are).
- **A new `scenario` module owns the catalog**: it declares the two scenarios (id + label +
  description + tags + trajectory + the embedded TOML text), parses each once into a
  `TimelineScenario`, and exposes `list()` (metadata) and `definition(id)` (the parsed scenario).

The catalog is constructed once at startup and shared: `Routes` needs `list()` for the listing route
and `definition(id)` for the launch route (ticket 03); `NumericalEvaluation` needs `definition(id)`
to evaluate from in-memory frames (ticket 03). Use `Arc<ScenarioCatalog>`.

The scenario document carries a `kind = "link.uma-los.timeline"` key that `TimelineInput` does not
have, and `resolved()` rejects non-empty inline `ticks`. The parser therefore: validates `kind`,
strips it, deserializes the rest into `TimelineInput` (which captures `[[ticks]]`), takes the ticks
out, resolves the configuration, and validates each frame.

## Files

- `crates/sls-server/src/workload/timeline.rs` — add `TimelineScenario { configuration, frames,
  tick_count }` and its `parse(text)` (or a sibling `workload/scenario.rs`; keep the types in
  `workload`).
- `crates/sls-server/src/scenario.rs` — **new**: `ScenarioMetadata`, `Scenario`, `ScenarioCatalog`
  with `bundled()` / `list()` / `definition(id)`.
- `crates/sls-server/src/lib.rs` — `mod scenario;`.
- `crates/sls-server/src/service.rs` — construct `Arc<ScenarioCatalog>` in `serve`, add it to
  `Routes`, and add the `GET /v1/scenarios` route.
- `crates/sls-server/tests/http/scenarios.rs` — **new**: the HTTP listing contract.
- (Schema/docs: the `GET /v1/scenarios` contract belongs in `docs/api/*`; the full docs rewrite is a
  later item, but add the endpoint to the OpenAPI document in the same ticket so the API docs stay
  truthful.)

## Code to write

Scenario definition, in `workload`:

```rust
pub(crate) struct TimelineScenario {
    pub(in crate) configuration: Value, // resolved static configuration (no tick_count yet)
    pub(in crate) frames: Vec<Value>,   // one Value per tick frame, in order
    pub(in crate) tick_count: u64,
    pub(in crate) provenance: Value,    // the timeline workload's provenance
}

impl TimelineScenario {
    /// Parse a TOML scenario document into its resolved configuration and tick frames.
    pub(crate) fn parse(text: &str) -> Result<Self, Failure> {
        // 1. toml::from_str::<toml::Value>
        // 2. require kind == "link.uma-los.timeline"
        // 3. remove `kind`, convert toml::Value -> serde_json::Value -> TimelineInput
        // 4. take input.ticks (Vec<BTreeMap<String, TickState>>); error if absent/empty
        // 5. let workload = TimelineWorkload::new(&input)
        //    configuration = workload.resolved()?; provenance = workload.provenance()
        // 6. frames = each tick -> serde_json::to_value -> FrameContract::new(&configuration["nodes"]).frame(...)
        // 7. tick_count = frames.len() as u64
    }
}
```

Catalog, in the new `scenario` module:

```rust
#[derive(serde::Serialize)]
pub(crate) struct ScenarioMetadata {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    trajectory: &'static str,
    tick_count: u64,
}

pub(crate) struct Scenario { metadata: ScenarioMetadata, definition: TimelineScenario }

pub(crate) struct ScenarioCatalog { scenarios: Vec<Scenario> }

impl ScenarioCatalog {
    /// The two committed scenarios, parsed once at startup. Panics on a malformed
    /// committed TOML (a build-time invariant the unit tests enforce).
    pub(crate) fn bundled() -> Arc<Self> {
        // move-away        -> include_str!("../../../docs/science/reference/scenario/evaluation.toml")
        // perpendicular-crossing -> include_str!("../../../docs/examples/boresight-crossing/boresight-crossing.toml")
    }
    pub(crate) fn list(&self) -> Vec<ScenarioMetadata> { /* metadata for each scenario */ }
    pub(crate) fn definition(&self, id: &str) -> Option<&Scenario> { /* find by id */ }
}
```

Route, in `Routes::reply` (add to the fixed `match` alongside `/v1/health`, `/v1/server`, `/v1/fs`):

```rust
("GET", "/v1/scenarios") => {
    let items: Vec<ScenarioMetadata> = self.scenarios.list();
    match serde_json::to_value(items) {
        Ok(body) => Reply::new(200, body, false),
        Err(error) => Problem::new(500, "internal_error", &error.to_string()).reply(),
    }
}
```

`Routes` gains a `scenarios: &'a ScenarioCatalog` field; `serve` builds
`let scenarios = ScenarioCatalog::bundled();` and passes `&scenarios` to `Routes::new` (it also
passes a clone to `NumericalEvaluation` in ticket 03).

## Implementation order

1. Add `TimelineScenario::parse` in `workload` + unit tests.
2. Add the `scenario` module (`ScenarioCatalog::bundled` over the two embedded TOMLs) + unit tests.
3. Wire the catalog into `service.rs` and add the `GET /v1/scenarios` route.
4. HTTP test for the listing contract.
5. `mise run fmt`, full `mise run ci`, explicit EO/Angry audit.

## Test suite

**Unit** (`scenario` / `workload`): `parses_the_move_away_scenario`,
`parses_the_perpendicular_crossing_scenario`, `resolves_an_identical_configuration_to_admission`,
`rejects_a_scenario_without_ticks`, `rejects_a_nonfinite_tick_frame`, `rejects_a_wrong_kind`,
`reports_the_tick_count`.

**Integration** (`tests/http/scenarios.rs`, reusing the `RuntimeSpace` / `OwnedServer` /
`HttpService::new` harness from `tests/http/presets.rs`): `lists_the_two_scenarios_with_metadata_only`
— asserts both ids present, every required metadata field present, and **no** `configuration` or
`ticks` key in the response.

## Acceptance criteria & definition of done

- [ ] `GET /v1/scenarios` returns both scenarios with `id`, `label`, `description`, `tags`,
      `trajectory`, and `tick_count`; no configuration or tick content.
- [ ] Each TOML is parsed once at startup; malformed ticks or non-finite frames fail loudly at
      startup.
- [ ] The resolved configuration matches the legacy admission output byte-for-byte.
- [ ] Unit + HTTP tests cover the above; `mise run fmt` + full `mise run ci` green.

## Review & handoff

Independent review (DeepSeek V4.1 Flash, three rounds) ended **ACCEPT** — resolved 8, open 0, new 4
(worst severity LOW). Committed.

Documented non-blocking limitations carried forward:

- **NEW-1 (LOW/EO)** — `ScenarioText` is a pass-through object and the parse remains a
  receiver-less associated function; `list()`/`definition()` live on `ParsedScenarios` rather than
  the glossary `Catalog`. Fold into ticket 03 when the catalog gains a real consumer.
- **NEW-2 (LOW/Angry Tests)** — the resolved-config parity rationale sits as a comment inside a
  test module; move it to a doc comment on the production type.
- **NEW-3 (LOW/Spec-tests)** — no test at the parse boundary for non-finite frames, and the
  `tick_count` assertion is not bound to its scenario id. Behavior is correct by construction.
- **NEW-4 (MINOR/EO)** — the parse failure path flattens `AdmissionError` via `.to_string()`;
  preserve the cause chain with `map_err(Into::into)`.
