# 04: Server timeline integration for a single UE with traffic load

**Blocked by:** 02 (`PdschPhy`, `BlerCurveRepository`, `Channel`, `Prng`, `PhyMessage`) and 03 (`TrafficSource`, `Stack::with_traffic`/`emit_traffic`).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/phy.rs` — `BlerCurve`, `BlerCurveRepository` (`new`, `bler(channel, snr_db, mcs, tbs_bits)`), `Channel::Pdsch`, `Prng::uniform() -> (f64, Prng)`, `TrafficSource::new`/`blocks_per_tick`, `PdschPhy`, `PhyError`, `VerdictReport`.
> - `crates/sls-server/src/workload/timeline.rs` — `TimelineInput` (the `#[serde(deny_unknown_fields)]` TOML record), `TimelineWorkload::{resolved, provenance, table}`, `TimelineExecution`, `TimelineReport` (a `BudgetReport`), `TimelineLayout` + `ObservationLayout`, `BudgetColumns`.
> - `crates/sls-server/src/evaluation.rs` — `NumericalEvaluation::bundled` and `JobEvaluation::evaluate`, which dispatch a timeline job into `TimelineWorkload::controlled` and build the `TimelineExecution`.
> - `crates/sls-server/src/workload.rs` — `EvaluationFailure` enum (and its `From<sls_core::InvalidInput>` impl) and the `Evaluation` trait.
> - `crates/sls-server/src/scenario.rs` — `ScenarioCatalog::bundled` (embedded scenario TOML via `include_str!`) and `ParsedScenarios`.
> - `crates/sls-server/src/result_writer.rs` — `Column::{number,string}`, `Reading`, `ObservationLayout`.
> - `docs/science/reference/pdsch-bler/bler-curves.json` — the committed curves (ticket 01): `{ "curves": [{ "channel","mcs","qm","tbs_bits","snr_db":[],"bler":[] }], "provenance": {...} }`.
> - `docs/science/reference/scenario/evaluation.toml` — the committed `move-away` scenario shape (`[radio]`, `[nodes.*]`, `[[ticks]]`) you extend with `[phy]`.
> - `crates/sls-server/tests/` and `crates/sls-server/src/*_tests.rs` — the existing HTTP/E2E and unit test patterns.

## Goal & non-goals

**Goal:** Wire the PHY (tickets 02/03) into the server timeline. The server loads the committed
`bler-curves.json` into a `BlerCurveRepository`, resolves a new `[phy]` section (MCS, TBS, seed,
bitrate, per-slot capacity) into the job's resolved configuration and provenance, and — for each
tick and the single UE — after computing the link-budget SNR, emits the CBR traffic load, draws a
seeded per-block verdict, and writes per-tick PHY columns (offered/delivered/errored blocks, BLER,
goodput) into the CSV result. Observable end-to-end through the HTTP API and the real executable with
no Python at runtime; tests exercise several bitrates below, near, and above capacity.

**Non-goals:** No multi-UE per-node PRNG streams (ticket 05), no PUSCH/PDCCH/PUCCH channels, no
queueing/burst/packetized traffic, no adaptive MCS/scheduling/HARQ, no Python at runtime or in CI.
`[phy]` is optional and additive: a timeline scenario without it still runs exactly as before.

## Architecture

The change is server-side only; `sls-core` is unchanged (tickets 02/03 already supply the building
blocks). A new `[phy]` TOML section on `TimelineInput` is resolved into the configuration and
provenance. `NumericalEvaluation` embeds the committed curve JSON (via `include_str!`, like the
scenario TOMLs) and parses it into a `BlerCurveRepository`, which it passes into `TimelineExecution`.
Inside `TimelineWorkload::table`, the existing per-(tick, UE) budget loop gains a PHY step that reads
the SNR from the budget row, emits the CBR blocks, draws the seeded verdicts, and decorates the row
with PHY columns that `TimelineLayout` flattens.

Key signatures (exact):

```rust
// timeline.rs — new input record + TimelineInput field
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhyInput {
    mcs: u8,
    tbs_bits: u32,
    seed: u64,
    bitrate_bps: f64,
    max_blocks_per_slot: u32,
}
struct TimelineInput {
    // ... existing fields ...
    #[serde(default)]
    phy: Option<PhyInput>,
}

// timeline.rs — TimelineExecution gains the curve repository
pub(crate) struct TimelineExecution<'a> {
    scenario_id: &'a str,
    writer: &'a dyn ResultWriter,
    path: &'a Path,
    provenance: &'a Value,
    configuration: &'a Value,
    curves: &'a sls_core::BlerCurveRepository,
}

// evaluation.rs — NumericalEvaluation gains the curves
pub struct NumericalEvaluation<'a> {
    version: &'a str,
    scenarios: Arc<ParsedScenarios>,
    writer: Arc<dyn ResultWriter>,
    curves: Arc<sls_core::BlerCurveRepository>,
}

// new file curves.rs
pub(crate) fn bundled_curves() -> Result<sls_core::BlerCurveRepository, Failure>;

// workload.rs — EvaluationFailure gains a PHY cause
pub enum EvaluationFailure {
    // ... existing variants ...
    Phy(sls_core::PhyError),
}
```

## Files to change

- **new** `crates/sls-server/src/curves.rs` — parse `bler-curves.json` into a `BlerCurveRepository`.
- **modified** `crates/sls-server/src/workload/timeline.rs` — `PhyInput`, the `phy` field, `resolved`,
  `provenance`, the PHY step in `table`, `TimelineExecution.curves`, and `PhyColumns` on `TimelineLayout`.
- **modified** `crates/sls-server/src/evaluation.rs` — load curves in `bundled()`, store them, pass to `TimelineExecution`.
- **modified** `crates/sls-server/src/workload.rs` — `EvaluationFailure::Phy` + `From<sls_core::PhyError>` + `Display`/`source`.
- **modified** `crates/sls-server/src/lib.rs` — `mod curves;`.
- **modified** `docs/science/reference/scenario/evaluation.toml` — add a `[phy]` section (and the `generate.py` that regenerates it).
- **modified** `crates/sls-server/src/workload/timeline_tests.rs`, `src/evaluation_tests.rs`, and `crates/sls-server/tests/` — the new tests.

## Code to write

`crates/sls-server/src/curves.rs` (new):

```rust
//! Parse the committed BLER curve dataset into the typed core repository.
use crate::Failure;
use sls_core::{BlerCurve, BlerCurveRepository, Channel};

/// The committed PDSCH BLER curves (ticket 01), embedded at compile time like
/// the bundled scenario TOMLs; parsed into the immutable core repository.
pub(crate) fn bundled_curves() -> Result<BlerCurveRepository, Failure> {
    let value: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/science/reference/pdsch-bler/bler-curves.json"
    ))?;
    let entries = value["curves"]
        .as_array()
        .ok_or("curve dataset has no curves array")?;
    let mut curves = Vec::with_capacity(entries.len());
    for entry in entries {
        let channel = match entry["channel"].as_str() {
            Some("PDSCH") => Channel::Pdsch,
            other => return Err(format!("unsupported curve channel {other:?}").into()),
        };
        let mcs = entry["mcs"].as_u64().ok_or("curve entry has no mcs")? as u8;
        let tbs_bits = entry["tbs_bits"].as_u64().ok_or("curve entry has no tbs_bits")? as u32;
        let snr_db = entry["snr_db"]
            .as_array()
            .ok_or("curve entry has no snr_db")?
            .iter()
            .map(|v| v.as_f64().ok_or("snr_db cell is not a number").map_err(Failure::from))
            .collect::<Result<Vec<f64>, Failure>>()?;
        let bler = entry["bler"]
            .as_array()
            .ok_or("curve entry has no bler")?
            .iter()
            .map(|v| v.as_f64().ok_or("bler cell is not a number").map_err(Failure::from))
            .collect::<Result<Vec<f64>, Failure>>()?;
        curves.push(BlerCurve::new(channel, mcs, tbs_bits, snr_db, bler));
    }
    Ok(BlerCurveRepository::new(curves))
}
```

`crates/sls-server/src/evaluation.rs` — load once in `bundled()`, store, and thread into the
timeline dispatch:

```rust
pub struct NumericalEvaluation<'a> {
    version: &'a str,
    scenarios: Arc<ParsedScenarios>,
    writer: Arc<dyn ResultWriter>,
    curves: Arc<sls_core::BlerCurveRepository>,
}
impl<'a> NumericalEvaluation<'a> {
    pub fn bundled(version: &'a str) -> Result<Self, Failure> {
        Ok(Self {
            version,
            scenarios: ScenarioCatalog::bundled().parse()?,
            writer: Arc::new(CsvResultWriter),
            curves: Arc::new(crate::curves::bundled_curves()?),
        })
    }
}
// in evaluate(): pass self.curves.as_ref() into TimelineExecution::new(...)
```

`crates/sls-server/src/workload/timeline.rs` — the PHY step. In `TimelineWorkload::table`, after the
existing `let row = LinkBudget::new(...).budget(&TimelineReport::new(...))?;` and before
`layout.values(&row)`:

```rust
if let Some(phy) = &self.input.phy {
    let snr_db = row["snr_db"]
        .as_f64()
        .ok_or_else(|| EvaluationFailure::Runtime("budget row has no snr_db".into()))?;
    let source = sls_core::TrafficSource::new(
        phy.bitrate_bps,
        phy.mcs,
        phy.tbs_bits,
        slot_s,
        phy.max_blocks_per_slot,
    );
    let blocks = source
        .blocks_per_tick()
        .map_err(EvaluationFailure::from)?;
    let bler = execution
        .curves
        .bler(sls_core::Channel::Pdsch, snr_db, phy.mcs, phy.tbs_bits)
        .map_err(EvaluationFailure::from)?;
    let mut delivered = 0u32;
    let mut rng = sls_core::Prng::new(phy.seed);
    for _ in 0..blocks {
        let (draw, next) = rng.uniform();
        rng = next;
        if draw >= bler {
            delivered += 1;
        }
    }
    let errored = blocks - delivered;
    let goodput_bps = f64::from(delivered) * f64::from(phy.tbs_bits) / slot_s;
    row["phy_offered_blocks"] = json!(blocks);
    row["phy_delivered_blocks"] = json!(delivered);
    row["phy_errored_blocks"] = json!(errored);
    row["phy_bler"] = json!(bler);
    row["phy_goodput_bps"] = json!(goodput_bps);
}
```

`TimelineLayout` gains a `PhyColumns` object appended after the budget columns (mirror
`PropagationColumns`):

```rust
struct PhyColumns;
impl PhyColumns {
    fn columns() -> Vec<Column> {
        vec![
            Column::number("phy_offered_blocks", "1"),
            Column::number("phy_delivered_blocks", "1"),
            Column::number("phy_errored_blocks", "1"),
            Column::number("phy_bler", "1"),
            Column::number("phy_goodput_bps", "bit/s"),
        ]
    }
    fn values(row: &Value) -> Result<Vec<Value>, Failure> {
        (["phy_offered_blocks", "phy_delivered_blocks", "phy_errored_blocks",
          "phy_bler", "phy_goodput_bps"])
            .into_iter()
            .map(|key| Reading::new(&row[key], key).number())
            .collect()
    }
}
```

`TimelineWorkload::resolved` and `provenance` — when `phy` is present, emit it:

```rust
// resolved(): after the existing resolved object, add:
//   if let Some(phy) = &input.phy { resolved["phy"] = json!({...}); }
// provenance(): add the curve/seed identity, e.g.
//   provenance["phy"] = json!({"curve_version":"pdsch-bler-v1",
//       "channel":"PDSCH","mcs":phy.mcs,"tbs_bits":phy.tbs_bits,
//       "seed":phy.seed,"bitrate_bps":phy.bitrate_bps,
//       "max_blocks_per_slot":phy.max_blocks_per_slot});
```

`crates/sls-server/src/workload.rs` — the error variant:

```rust
pub enum EvaluationFailure {
    // ... existing variants ...
    /// PHY (BLER lookup / traffic / draw) failure.
    Phy(sls_core::PhyError),
}
impl From<sls_core::PhyError> for EvaluationFailure {
    fn from(error: sls_core::PhyError) -> Self { Self::Phy(error) }
}
// Display: Self::Phy(error) => std::fmt::Display::fmt(error, output)
// source(): Self::Phy(error) => error
```

`docs/science/reference/scenario/evaluation.toml` (and its `generate.py`) — add after `[radio]`:

```toml
[phy]
mcs = 13
tbs_bits = 4096
seed = 42
bitrate_bps = 5000000.0
max_blocks_per_slot = 10
```

**Notes for the implementer**

- `[phy]` is optional and additive: `TimelineInput.phy` is `#[serde(default)] Option<PhyInput>`; a
  scenario without it keeps the old columns exactly, so existing `move-away`/`two-ue` pinned tests stay
  green until you explicitly add `[phy]` and update their pinned headers.
- Embed the curves with `include_str!` (like the scenario TOMLs), so the runtime never reads a file
  path or invokes Python; regeneration of `bler-curves.json` is a ticket 01 concern.
- `snr_db` comes from the budget row produced by `TimelineReport` (the `JsonBudget` already embeds it);
  read it back with `row["snr_db"]` rather than recomputing the budget.
- The `slot_s` for goodput is the same `15.0 / radio.subcarrier_spacing_hz` already computed in `table`.
- The single `Prng` stream advances across all blocks and ticks; per-node streams (multi-UE) are
  ticket 05 — do not introduce them here.
- `blocks_per_tick` and `bler` return `InvalidInput`/`PhyError`; the `From` impls map them into
  `EvaluationFailure` so the job fails causally instead of panicking.
- Add `mod curves;` to `lib.rs` (crate-private, no public re-export needed).
- `missing_docs` and `typos` apply to the new code; every new public item (none are public here except
  via existing re-exports) still needs a doc comment.

## Tests to write

Unit/parse (`crates/sls-server/src/workload/timeline_tests.rs`):

- `resolves_the_phy_section` — a `TimelineInput` with `[phy]` resolves to a configuration whose `phy` object holds `mcs`, `tbs_bits`, `seed`, `bitrate_bps`, `max_blocks_per_slot`.
- `records_phy_provenance` — `provenance()` includes the `phy` curve version, channel, MCS, TBS, seed, bitrate and capacity.
- `omits_phy_columns_without_the_section` — a scenario without `[phy]` resolves with no `phy` field and the layout has no PHY columns.
- `rejects_a_nonfinite_phy_value` — a non-finite `bitrate_bps` fails admission with a `NonfiniteValue`-style cause.

Evaluation (`crates/sls-server/src/evaluation_tests.rs`), using `ScenarioCatalog::for_test` with a
small two-tick, one-UE scenario:

- `writes_per_tick_phy_columns` — the CSV header contains `phy_offered_blocks`, `phy_delivered_blocks`, `phy_errored_blocks`, `phy_bler`, `phy_goodput_bps`, and every row has all five values.
- `delivers_zero_blocks_at_zero_bitrate` — `bitrate_bps = 0` yields `phy_offered_blocks = 0` and `phy_goodput_bps = 0`.
- `saturates_at_capacity_above_capacity` — a bitrate above `max_blocks_per_slot × tbs_bits / slot_s` emits exactly `max_blocks_per_slot` offered blocks per tick.
- `delivered_plus_errored_equals_offered` — in every row, `phy_delivered_blocks + phy_errored_blocks == phy_offered_blocks`.
- `goodput_equals_delivered_blocks_times_tbs_per_slot` — `phy_goodput_bps == phy_delivered_blocks × tbs_bits / slot_s` within `1e-6`.
- `rejects_a_bitrate_with_no_curve` — a `[phy]` MCS/TBS outside the committed curve set fails the job with a causal `Phy` error (via `EvaluationFailure::Phy`).

HTTP/E2E (`crates/sls-server/tests/`, real executable `crates/sls-cli`):

- `phy_scenario_launches_and_completes` — the committed `move-away` scenario with `[phy]` reaches `succeeded` and its CSV has the PHY header and one PHY row per tick.
- `several_bitrates_produce_distinct_throughput` — three test scenarios at below/near/above-capacity bitrates complete, and their per-tick `phy_goodput_bps` saturates at capacity above capacity (below: `offered × (1 − bler)`, above: capacity × `(1 − bler)`).
- `no_python_in_the_runtime` — the server starts and runs a PHY job with no Python subprocess or environment dependency (existing process fixtures assert no Python is spawned).

## Implementation order

1. Add `mod curves;` to `crates/sls-server/src/lib.rs` and write `crates/sls-server/src/curves.rs`.
2. Add `PhyInput` + the `phy` field, and extend `resolved`/`provenance`, in `workload/timeline.rs`.
3. Add `EvaluationFailure::Phy` + `From<sls_core::PhyError>` in `workload.rs`.
4. Add `curves` to `TimelineExecution` and thread it from `NumericalEvaluation::bundled`.
5. Add the PHY step to `table` and `PhyColumns` to `TimelineLayout`.
6. Add `[phy]` to `evaluation.toml` (and `generate.py`), and regenerate it.
7. Write the unit, evaluation, and HTTP tests; run `cargo test -p sls-server` and `cargo test -p sls-cli`.
8. Run `mise run fmt` (rustfmt + dprint for the TOML/JSON) and then `mise run ci`.

## Acceptance criteria & definition of done

- [ ] The server embeds and parses `bler-curves.json` into a `BlerCurveRepository`; no Python runs at runtime or in CI.
- [ ] A `[phy]` section resolves `mcs`/`tbs_bits`/`seed`/`bitrate_bps`/`max_blocks_per_slot` into the job's configuration and provenance.
- [ ] Each tick and the single UE emits the CBR load, draws a seeded verdict, and writes `phy_offered_blocks`, `phy_delivered_blocks`, `phy_errored_blocks`, `phy_bler`, and `phy_goodput_bps`.
- [ ] Delivered goodput matches `delivered_blocks × tbs_bits / slot_duration_s`, and saturates at capacity above capacity; delivered + errored equals offered.
- [ ] A bitrate at/below/above capacity is exercised through the HTTP API and the real executable.
- [ ] `mise run fmt` and `mise run ci` both pass.