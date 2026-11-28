# 03: CBR traffic source layer above the gNodeB PHY

**Blocked by:** 02 (`PhyMessage`, `Channel`, `PdschPhy`, `Stack`, `Node` in `sls-core/src/phy.rs`).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/phy.rs` — the ticket 02 PHY module: `PhyMessage` (`new`, `channel()`, `payload()`), `Channel::Pdsch`, `PdschPhy`, `Stack` (`new`, `receive`, `transmit`), `Node` (`new`, `node_id`, `receive`, `transmit`). You extend `Stack`/`Node` here.
> - `crates/sls-core/src/lib.rs` — `InvalidInput { field, value, minimum, maximum }` (the scalar finite-envelope error and its `Display`), which `blocks_per_tick` returns.
> - `crates/sls-core/src/array/budget.rs` — `BudgetRadio` + `InputValidity`: the config-struct + scalar-envelope-validation style to mirror.
> - `crates/sls-core/tests/budget.rs` — `assert_eq!(..., "message")`, one assertion per test, and `Err(...).to_string()` for `InvalidInput` diagnostics.
> - `.scratch/phy-layer-pdsch/spec.md` — the "Traffic source and constant-bitrate load" section (CBR, rate-limited by per-slot MCS/TBS capacity, full-buffer = saturation, no queueing).
> - `crates/sls-core/Cargo.toml` — add no dependency; `serde_json` is already the dev-dependency.

## Goal & non-goals

**Goal:** Add a `TrafficSource` layer above the gNodeB PHY in `sls-core` that generates a
**constant-bitrate (CBR)** downlink load. Given a configurable bitrate (bps), a configured TBS and a
per-slot capacity, each tick it emits the whole transport blocks that carry that tick's bits,
rate-limited so a bitrate above the per-slot MCS/TBS capacity saturates at that capacity (full-buffer
is the saturation limit). It is exercised at the public core boundary with its own tests proving the
emitted block count and bitrate for loads below, near, and above capacity.

**Non-goals:** No server/HTTP/CLI/UI change (ticket 04), no timeline/`simulate_tick` loop (ticket 04),
no multi-UE (ticket 04), no queueing/buffering/burst/packetized models, no per-tick variable load, no
goodput accounting. The source produces the *offered* load; the PHY's BLER verdict (ticket 02) turns
that into delivered throughput elsewhere.

## Architecture

`TrafficSource` is a new immutable config object in the same `phy.rs` module (so it can construct
`PhyMessage`s directly and reuse `InvalidInput`). It is a *layer above the PHY*: the gNodeB `Stack`
gains an optional `traffic: Option<TrafficSource>` (UE stacks keep `None`), a `with_traffic`
constructor, and an `emit_traffic` method that the timeline (ticket 04) will call. CBR is stateless,
so `emit()` returns the same number of blocks every tick.

The math: per tick the source offers `bitrate_bps × slot_duration_s` bits, packs them into
`floor(demand_bits / tbs_bits)` whole transport blocks, and clamps to `max_blocks_per_slot`
(the per-slot MCS/TBS capacity). Below capacity the emitted bitrate equals the offered load; at and
above capacity it saturates at `max_blocks_per_slot × tbs_bits / slot_duration_s`.

Key signatures (exact, as written below):

```rust
pub struct TrafficSource { /* bitrate_bps: f64, mcs: u8, tbs_bits: u32, slot_duration_s: f64, max_blocks_per_slot: u32 */ }
impl TrafficSource {
    pub fn new(bitrate_bps: f64, mcs: u8, tbs_bits: u32, slot_duration_s: f64, max_blocks_per_slot: u32) -> Self;
    pub fn blocks_per_tick(&self) -> Result<u32, InvalidInput>;
    pub fn emit(&self) -> Result<Vec<PhyMessage>, InvalidInput>;
}

// Stack gains (UE: traffic = None; gNB: Some):
impl Stack {
    pub fn with_traffic(phy: PdschPhy, traffic: TrafficSource) -> Self;
    pub fn emit_traffic(&self) -> Result<Vec<PhyMessage>, InvalidInput>;
}

// Node gains:
impl Node { pub fn emit_traffic(&self) -> Result<Vec<PhyMessage>, InvalidInput>; }
```

## Files to change

- **modified** `crates/sls-core/src/phy.rs` — add `use crate::InvalidInput;`, the `TrafficSource`
  type, the `traffic` field + `with_traffic` + `emit_traffic` on `Stack`, and `emit_traffic` on `Node`.
- **modified** `crates/sls-core/src/lib.rs` — add `TrafficSource` to the `pub use phy::{...};` block.
- **new** `crates/sls-core/tests/traffic.rs` — the CBR traffic source tests.

## Code to write

In `crates/sls-core/src/phy.rs`, add `use crate::InvalidInput;` at the top, then this type (the
`Stack`/`Node` edits are shown after):

```rust
/// A constant-bitrate (CBR) traffic source above the gNodeB PHY.
///
/// Each tick it offers `bitrate_bps × slot_duration_s` bits, packed into whole
/// transport blocks of `tbs_bits`, capped at `max_blocks_per_slot` (the per-slot
/// MCS/TBS capacity). A configured bitrate above capacity saturates at that cap —
/// full-buffer is this saturation limit, not a separate model.
#[derive(Clone)]
pub struct TrafficSource {
    bitrate_bps: f64,
    mcs: u8,
    tbs_bits: u32,
    slot_duration_s: f64,
    max_blocks_per_slot: u32,
}
impl TrafficSource {
    /// Bind bitrate (bps), MCS, TBS (bits), slot duration (s) and the per-slot
    /// block capacity without validation or calculation.
    pub fn new(
        bitrate_bps: f64,
        mcs: u8,
        tbs_bits: u32,
        slot_duration_s: f64,
        max_blocks_per_slot: u32,
    ) -> Self {
        Self {
            bitrate_bps,
            mcs,
            tbs_bits,
            slot_duration_s,
            max_blocks_per_slot,
        }
    }

    /// The number of whole transport blocks this source emits in one tick,
    /// rate-limited by the per-slot capacity.
    pub fn blocks_per_tick(&self) -> Result<u32, InvalidInput> {
        for (field, value, minimum, maximum) in [
            ("bitrate_bps", self.bitrate_bps, 0.0, 1e12),
            ("slot_duration_s", self.slot_duration_s, 1e-6, 3600.0),
            ("tbs_bits", f64::from(self.tbs_bits), 1.0, 1e7),
        ] {
            if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                return Err(InvalidInput {
                    field,
                    value,
                    minimum,
                    maximum,
                });
            }
        }
        let demand_bits = self.bitrate_bps * self.slot_duration_s;
        // Saturating float-to-u32 cast: a huge demand clamps to u32::MAX before
        // the min against the capacity below.
        let demand_blocks = (demand_bits / f64::from(self.tbs_bits)).floor() as u32;
        Ok(demand_blocks.min(self.max_blocks_per_slot))
    }

    /// The PDSCH transport blocks for one tick, each carrying `tbs_bits` bits.
    pub fn emit(&self) -> Result<Vec<PhyMessage>, InvalidInput> {
        let blocks = self.blocks_per_tick()?;
        let payload = vec![0u8; (self.tbs_bits as usize).div_ceil(8)];
        Ok((0..blocks)
            .map(|_| PhyMessage::new(Channel::Pdsch, self.mcs, self.tbs_bits, payload.clone()))
            .collect())
    }
}
```

Edit `Stack` to hold the optional layer and emit it (the existing `new`, `receive`, `transmit` stay
unchanged):

```rust
pub struct Stack {
    phy: PdschPhy,
    traffic: Option<TrafficSource>,
}
impl Stack {
    /// Bind the PHY layer (a UE stack has no traffic source) without validation.
    pub fn new(phy: PdschPhy) -> Self {
        Self {
            phy,
            traffic: None,
        }
    }

    /// Bind the PHY layer plus a traffic source layer above it (the gNodeB stack).
    pub fn with_traffic(phy: PdschPhy, traffic: TrafficSource) -> Self {
        Self {
            phy,
            traffic: Some(traffic),
        }
    }

    /// The downlink transport blocks this stack offers in one tick (empty for a
    /// stack with no traffic source).
    pub fn emit_traffic(&self) -> Result<Vec<PhyMessage>, InvalidInput> {
        match &self.traffic {
            Some(traffic) => traffic.emit(),
            None => Ok(Vec::new()),
        }
    }
    // ... existing receive(...) and transmit(...) unchanged ...
}
```

Edit `Node` to delegate (append inside the existing `impl Node`):

```rust
    /// The downlink transport blocks this node's stack offers in one tick.
    pub fn emit_traffic(&self) -> Result<Vec<PhyMessage>, InvalidInput> {
        self.stack.emit_traffic()
    }
```

`crates/sls-core/src/lib.rs` — add `TrafficSource` to the re-export:

```rust
pub use phy::{
    BlerCurve, BlerCurveRepository, Channel, Node, PdschPhy, PhyError, PhyLayer, PhyMessage, Prng,
    Stack, TrafficSource, VerdictReport,
};
```

**Notes for the implementer**

- `TrafficSource` lives in the same `phy.rs` module so it can construct `PhyMessage`s and reuse
  `InvalidInput` (whose private fields are visible to the crate's child modules, exactly as
  `array.rs`/`budget.rs` already do).
- `blocks_per_tick` returns `Result<u32, InvalidInput>` (not a result bag), matching `Element::gain_dbi`
  → `Result<f64, InvalidInput>`. There is no report port for a scalar count.
- CBR is stateless: `emit()` returns the same `Vec` every tick. Do not add an accumulator or queue;
  bits above capacity are simply not offered (full-buffer = the saturation cap).
- The float→`u32` cast saturates (Rust 1.45+), so a full-buffer bitrate cannot overflow before the
  `.min(max_blocks_per_slot)` clamp. The payload length uses `tbs_bits as usize` (lossless on the
  supported 64-bit targets).
- The `Stack` change is additive: `Stack::new` still builds a PHY-only (UE) stack, so ticket 02's
  tests are unaffected.
- Every public item needs a doc comment (`missing_docs = "warn"` is denied in CI).

## Tests to write

All in `crates/sls-core/tests/traffic.rs`, one assertion per test. Fixture: `tbs_bits = 1000`,
`slot_duration_s = 0.001` (1 ms), `max_blocks_per_slot = 10` → capacity 10 Mbit/s; `source(bitrate)`
builds a `TrafficSource` with `mcs = 0`.

- `emits_no_blocks_at_zero_bitrate` — `blocks_per_tick()` at `0.0` bps → `Ok(0)`.
- `emits_the_whole_demand_below_capacity` — `5_000_000` bps (5000 bits/slot) → `Ok(5)` blocks.
- `saturates_at_the_capacity_above_capacity` — `50_000_000` bps → `Ok(10)` blocks (full-buffer cap).
- `emits_exactly_the_capacity_at_the_boundary` — `10_000_000` bps → `Ok(10)` blocks (near capacity).
- `rejects_negative_bitrate` — `-1.0` bps → `Err` with `to_string()` `"bitrate_bps: observed -1, expected finite [0, 1000000000000]"`.
- `rejects_zero_tbs` — `tbs_bits = 0` → `Err` with `to_string()` `"tbs_bits: observed 0, expected finite [1, 10000000]"`.
- `rejects_zero_slot_duration` — `slot_duration_s = 0.0` → `Err` (`is_err`, the non-positive duration).
- `emit_returns_one_message_per_block` — `emit()` at `5_000_000` bps has `len() == 5`.
- `emit_tags_each_block_as_pdsch` — `emit()[0].channel() == Channel::Pdsch`.
- `emit_sizes_each_payload_to_the_tbs` — `emit()[0].payload().len() == 125` (1000 bits / 8).
- `emitted_bitrate_matches_offered_below_capacity` — `blocks × tbs / slot` at `5_000_000` bps → `5_000_000.0`.
- `emitted_bitrate_saturates_at_capacity_above_capacity` — `blocks × tbs / slot` at `50_000_000` bps → `10_000_000.0` (not 50 Mbit/s).
- `stack_with_traffic_emits_its_load` — `Stack::with_traffic(phy, source).emit_traffic()` has `len() == 5`.
- `stack_without_traffic_emits_nothing` — `Stack::new(phy).emit_traffic()` is empty.

## Implementation order

1. In `crates/sls-core/src/phy.rs`, add `use crate::InvalidInput;`, the `TrafficSource` type, the
   `traffic` field + `with_traffic` + `emit_traffic` on `Stack`, and `emit_traffic` on `Node`.
2. In `crates/sls-core/src/lib.rs`, add `TrafficSource` to the `pub use phy::{...};` block.
3. Write `crates/sls-core/tests/traffic.rs` with the fixtures and named tests above.
4. Run `cargo test -p sls-core --test traffic` and fix until green.
5. Run `mise run fmt` (rustfmt formats the source and test files).
6. Run `mise run ci` (must stay green; `clippy -D warnings`, `missing_docs`, `typos`, coverage).

## Acceptance criteria & definition of done

- [ ] `TrafficSource` exists in `crates/sls-core/src/phy.rs` and is re-exported from `lib.rs`.
- [ ] `blocks_per_tick` emits the whole demand below capacity and saturates at `max_blocks_per_slot` at/above capacity; `emit()` returns one PDSCH `PhyMessage` per block with a `tbs_bits`-sized payload.
- [ ] `Stack::with_traffic` and `emit_traffic` wire the source as a layer above the PHY; a PHY-only stack emits nothing.
- [ ] Negative bitrate, zero TBS, and non-positive slot duration are rejected with `InvalidInput`.
- [ ] Tests prove emitted block count and bitrate for loads below, near, and above capacity.
- [ ] No new dependency is added; `mise run fmt` and `mise run ci` both pass.