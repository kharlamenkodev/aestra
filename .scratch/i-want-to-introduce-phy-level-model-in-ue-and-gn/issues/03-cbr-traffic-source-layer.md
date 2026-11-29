# 03: CBR traffic source layer above the gNodeB PHY

**Blocked by:** 02 · Core PHY model: node, stack, PDSCH PHY, channel-aware lookup, seeded verdict

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `crates/sls-core/src/phy.rs` — `Node`, `Stack`, `PhyLayer`, `PdschPhy`, `PhyMessage`, `Verdict`
>   from ticket 02; the `simulate_tick(frame, link)` drive point the source plugs into.
> - `crates/sls-core/src/array/budget.rs` — `LinkBudget`, `BudgetRadio` (the MCS/TBS/bitrate inputs
>   are resolved against this style of validated config).

## Goal & non-goals

**Goal.** Add a `TrafficSource` layer above the gNodeB PHY in `sls-core`. The first model is a
constant-bitrate (CBR) source: a configurable bitrate in bits/second, emitted per tick as PDSCH
transport blocks at the configured TBS. The offered load is the configured bitrate; delivered goodput
is delivered bits over elapsed time. The source is rate-limited by the PHY (a bitrate above per-slot
capacity saturates at capacity — full-buffer is that saturation limit, not a separate model).

**Non-goals.** No queueing, buffering, burst, or self-similar traffic. No MAC/RLC/PDCP/HARQ,
scheduling, or adaptive MCS. No traffic models other than CBR. Bits above capacity are simply not
offered.

## Architecture

The gNB `Node`'s `Stack` gains a `TrafficSource` layer between the node and the PHY (the UE stacks
stay PHY-only). Each tick the source computes how many transport blocks carry that tick's bits at
the configured TBS, emits them as `PhyMessage`s (channel `Pdsch`), and hands each to the transmit
half. A CBR source needs no state beyond the config and a tick clock; it is deterministic and
reproducible.

```rust
// crates/sls-core/src/phy/traffic.rs
pub trait TrafficSource {
    /// The transport blocks this source emits for one tick at the configured TBS.
    fn blocks_for_tick(&self, tick_index: u64, slot_s: f64, tbs: u64) -> Vec<PhyMessage>;
}

/// Constant bitrate: emit floor(bitrate * slot_s / tbs) blocks per tick, capped
/// at the per-slot capacity so load above capacity saturates.
pub struct CbrTrafficSource {
    bitrate_bps: f64,
}
```

The `Node` (gNB) composes the source above the PHY in its `simulate_tick`: generate the blocks, then
transmit each. The load (bitrate) is part of the resolved configuration and provenance, immutable per
job.

## Files to change

- `crates/sls-core/src/phy/traffic.rs` — **new** (`TrafficSource`, `CbrTrafficSource`).
- `crates/sls-core/src/phy.rs` — **modified** (gNB `Node` composes the source above the PHY in `simulate_tick`).
- `crates/sls-core/src/lib.rs` — **modified** (re-export `traffic`).

## Code to write

`crates/sls-core/src/phy/traffic.rs`:

```rust
pub struct CbrTrafficSource {
    bitrate_bps: f64,
}

impl CbrTrafficSource {
    pub fn new(bitrate_bps: f64) -> Self;
}

impl TrafficSource for CbrTrafficSource {
    fn blocks_for_tick(&self, _tick_index: u64, slot_s: f64, tbs: u64) -> Vec<PhyMessage> {
        let offered = (self.bitrate_bps * slot_s / tbs as f64).floor() as u64;
        // capacity is the per-slot max; cap `offered` there so load saturates,
        // never exceeds capacity.
        (0..offered.min(capacity)).map(|_| PhyMessage {
            channel: PhyChannel::Pdsch, mcs: mcs, tbs, payload: vec![],
        }).collect()
    }
}
```

Notes for the implementer:

- The source must not carry a queue — the block count is a pure function of `(bitrate, slot_s, tbs)`.
- The capacity cap is derived from the configured MCS/TBS (one slot's worth of transport bits);
  document the exact formula so ticket 05 can test saturation.
- `mcs` and `tbs` are per-job immutable inputs; pass them into the source (or the node) at
  construction, not per tick.

## Tests to write

- `cbr_emits_floor_of_bits_over_tbs` — for a given `(bitrate, slot_s, tbs)`, the block count is `floor(bitrate * slot_s / tbs)`.
- `cbr_saturates_at_capacity` — a bitrate above capacity emits exactly the capacity block count, never more.
- `cbr_is_deterministic` — the same `(bitrate, slot_s, tbs)` yields the same blocks each tick.
- `gnb_node_composes_the_source_above_the_phy` — a gNB `Node` emits blocks through the source and hands them to the transmit half.

## Implementation order

1. Add `phy/traffic.rs` (`TrafficSource`, `CbrTrafficSource`).
2. Compose the source in the gNB `Node::simulate_tick`.
3. Re-export in `lib.rs`.
4. `mise run fmt`, `cargo clippy -p sls-core --all-targets -- -D warnings`, `cargo test -p sls-core --lib`.
5. EO/Angry audit.

## Acceptance criteria & definition of done

- [ ] A `TrafficSource` layer sits above the gNodeB PHY; the first model is CBR with a configurable bitrate.
- [ ] The source emits `floor(bitrate * slot_s / tbs)` blocks per tick, capped at capacity (full-buffer = saturation, not a separate model).
- [ ] The load (bitrate) is immutable per job and recorded in configuration/provenance.
- [ ] No queueing/buffering; bits above capacity are not offered.
- [ ] Unit tests cover the above; `cargo test -p sls-core --lib` green.
