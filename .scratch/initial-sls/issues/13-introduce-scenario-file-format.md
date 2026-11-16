# 13: Introduce the scenario file format and validation

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

> Read first: `AGENTS.md`, `CONTRIBUTING.md`, `docs/standards/elegant-objects.md`,
> `docs/standards/angry-tests.md`, `.scratch/initial-sls/spec.md` (the
> "Time-evolving scenarios" section), and `docs/api/server-api.md`. Follow the existing
> patterns in `crates/sls-server/src/workload/`; do not invent new architecture.

## Goal & non-goals

**Goal.** Add the `link.uma-los.timeline` workload to _admission only_: parse and validate a
scenario (static identity + `ticks`), resolve it into an immutable frozen snapshot, and admit a job
whose snapshot carries that frozen scenario. Invalid scenarios are rejected **before queueing** with
clear diagnostics.

**Non-goals (do NOT touch).** No tick _execution_ (ticket 14), no streaming (15), no incremental
result (16). No changes to the seven existing workloads, `sls-core`, persistence/recovery, or any
scientific fixture. No interference/SINR/scheduling/multi-node.

## Architecture

Data flow: TOML (CLI) → JSON `{configuration}` (HTTP) → `Configuration::Timeline(TimelineInput)`
(serde) → `TimelineWorkload::resolved()` (validate + freeze) → job `configuration` snapshot →
persisted record.

Objects (EO): `TimelineInput`, `NodeConfig`, `TickState` are wire records
(`#[serde(deny_unknown_fields)]`, no behavior). `TimelineWorkload<'a>` binds `&'a TimelineInput`; its
behavior is on the existing `Evaluation` trait (`resolved()`, `provenance()`). No new statics,
getters, or mutable state. Reuse `Model`, `Orientation`, `ElementParameters` (from `workload.rs`),
`PanelInput` (from `workload/array.rs`), and `RadioInput`/`Radio`/`BudgetReference` (from
`workload/array/budget.rs`).

## Files

- `crates/sls-server/src/workload.rs` — add `Timeline(TimelineInput)` to `Configuration`; add
  `mod timeline; pub(crate) use timeline::{TimelineInput, TimelineWorkload};`; add the Timeline arm
  in `selection()`, `resolved()`, `provenance()`, and a temporary error stub in `controlled()`.
- `crates/sls-server/src/workload/timeline.rs` — **new**: `TimelineInput`, `NodeConfig`,
  `TickState`, `TimelineWorkload`, plus `#[cfg(test)] mod tests;`.
- `docs/api/openapi.yaml` and `docs/api/implemented-openapi.json` — advertise
  `link.uma-los.timeline` (keep both identical).
- `docs/api/server-api.md` — document the timeline admission (schema + validation).
- `crates/sls-server/tests/http/timeline.rs` — **new** integration test.

## Implementation order

1. Write `timeline.rs`: the three wire records, then `TimelineWorkload::resolved()` (validation +
   frozen snapshot) and `provenance()`.
2. Wire `Timeline` into `Configuration`, `selection()`, `resolved()`, `provenance()`, and the
   `controlled()` stub. Compile.
3. Add unit tests (inline `mod tests`). Run `cargo test -p sls-server --lib timeline`.
4. Advertise in OpenAPI + `server-api.md`.
5. Add the HTTP integration test.
6. `mise run fmt`, then full `mise run ci`. Then an explicit EO/Angry audit.

## Code & config

The scenario wire shape (JSON the server receives):

```json
{
  "configuration": {
    "schema_version": 1,
    "kind": "link.uma-los.timeline",
    "carrier_hz": 3500000000,
    "polarization": "matched-single",
    "model": { "id": "uma-los-link-budget", "revision": "uma-los-timeline-v1" },
    "radio": {
      "subcarrier_spacing_hz": 30000,
      "channel_bandwidth_hz": 20000000,
      "total_conducted_power_dbm": 46,
      "source_temperature_k": 290,
      "ue_noise_figure_db": 7
    },
    "nodes": {
      "gnb": {
        "position_m": [0, 0, 25],
        "orientation": { "bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0 },
        "panel": {
          "rows": 4,
          "columns": 4,
          "horizontal_spacing_wavelengths": 0.5,
          "vertical_spacing_wavelengths": 0.5
        }
      },
      "ue": {
        "panel": {
          "rows": 1,
          "columns": 1,
          "horizontal_spacing_wavelengths": 0.5,
          "vertical_spacing_wavelengths": 0.5
        }
      }
    },
    "ticks": [
      {
        "ue": {
          "position_m": [100, 0, 1.5],
          "orientation": { "bearing_deg": 180, "downtilt_deg": 0, "slant_deg": 0 }
        }
      },
      {
        "ue": {
          "position_m": [100.005, 0, 1.5],
          "orientation": { "bearing_deg": 180, "downtilt_deg": 0, "slant_deg": 0 }
        }
      }
    ]
  }
}
```

The wire records (exact):

```rust
// crates/sls-server/src/workload/timeline.rs
use super::{AdmissionError, ElementParameters, Evaluation, Model, Orientation};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct TimelineInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    polarization: Option<String>,
    radio: Option<super::array::budget::RadioInput>,
    nodes: BTreeMap<String, NodeConfig>,
    ticks: Vec<BTreeMap<String, TickState>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeConfig {
    position_m: Option<[f64; 3]>,
    orientation: Option<Orientation>,
    panel: Option<super::array::PanelInput>,
    element_parameters: Option<ElementParameters>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TickState {
    position_m: [f64; 3],
    orientation: Orientation,
}
```

`resolved()` must enforce, in this order, and return a **deterministic** frozen snapshot (identical
bytes on re-resolve, so persistence replay matches):

1. `schema_version == 1`; `model.id == "uma-los-link-budget"`; `model.revision` absent or
   `"uma-los-timeline-v1"` (pin it).
2. `carrier_hz` finite and in `[0.5e9, 100e9]`.
3. `polarization` absent or `"matched-single"` (pin `"matched-single"`).
4. `radio.subcarrier_spacing_hz` in `{15000, 30000, 60000, 120000, 240000}`; resolve the five radio
   defaults exactly as `Radio::resolved()` does.
5. `nodes` keys are exactly `{"gnb", "ue"}` (no more, no less).
6. **Node-level static/dynamic** — for each node: _either_ it has **both** `position_m` and
   `orientation` (static: it must then appear in **no** tick), _or_ it has **neither** (dynamic: it
   must appear in **every** tick). Any half-state is an error.
7. Each tick frame has exactly the dynamic nodes as keys; each `TickState` is finite and within the
   existing position/orientation bounds (positions `[-10000,10000]`, orientation angles
   `[-180,180]`).
8. `ticks` is non-empty.

The frozen snapshot is the validated input with defaults filled in (element parameters, radio, pinned
model revision and polarization), `nodes`/`ticks` preserved verbatim. `provenance()` reuses
`BudgetReference::new("uma-los-timeline-v1").provenance()` and adds
`"time_convention": "slot-aligned-ticks-v1"`.

`controlled()` stub (replaced by ticket 14):

```rust
Configuration::Timeline(_) => {
    return Err(crate::workload::EvaluationFailure::Runtime(
        "timeline execution lands in ticket 14".into(),
    ))
}
```

## Test suite

**Unit** (`timeline.rs` `mod tests`; each verb-led, one `assert_eq!`, <12 lines, expected AND
observed): `resolves_a_valid_scenario_with_a_static_gnb_and_dynamic_ue`,
`rejects_a_scenario_missing_the_gnb_node`, `rejects_a_scenario_missing_the_ue_node`,
`rejects_an_unknown_node`, `rejects_a_dynamic_node_missing_from_a_tick`,
`rejects_a_static_node_present_in_a_tick`, `rejects_a_half_static_node`,
`rejects_a_nonfinite_tick_position`, `rejects_an_unsupported_subcarrier_spacing`,
`rejects_an_empty_tick_sequence`, `pins_the_resolved_snapshot_defaults`,
`rejects_an_unsupported_polarization`.

**Integration** (`tests/http/timeline.rs`, owned temp project + ephemeral port):
`admits_a_valid_timeline_scenario_with_the_frozen_snapshot` (POST → 202, snapshot carries resolved
scenario) and `rejects_an_invalid_timeline_scenario_with_422` (bad node/ticks → 422
`invalid_configuration`).

No smoke/e2e this ticket (execution isn't implemented yet).

## Acceptance criteria & definition of done

- [ ] `link.uma-los.timeline` parses/validates and rejects invalid scenarios with clear diagnostics.
- [ ] Node-level static/dynamic and slot-aligned time are enforced.
- [ ] Submitting a scenario admits a job whose snapshot carries the frozen resolved scenario.
- [ ] OpenAPI YAML == served JSON; `server-api.md` updated.
- [ ] Unit + integration tests pass; `mise run fmt` + full `mise run ci` green; explicit EO/Angry
      audit documented in the report.
