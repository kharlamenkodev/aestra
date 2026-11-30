# 02: Downlink cannot reach 100 Mbps (one transport block per slot, TBS ≤ 3072 bits)

**Status:** needs-triage

**Blocked by:** None.

## Summary

A user wants to run 100 Mbps downlink traffic. The current PHY model cannot carry it: one transport
block per slot at a maximum generated transport-block size of 3072 bits gives a hard ceiling of
6.144 Mbps, and the CBR traffic source silently drops everything above one block per tick.

## Evidence

- `crates/sls-core/src/phy/traffic.rs` — `CbrTrafficSource::blocks_for_tick` computes
  `offered = floor(bitrate_bps * slot_s / tbs)` and then caps it at `capacity_blocks = 1`; excess
  bits are "simply not offered".
- `crates/sls-server/src/workload/phy.rs` — `slot_s = 15.0 / subcarrier_spacing_hz`; at 30 kHz SCS
  that is 0.5 ms, so one block/slot at 3072 bits = 6.144 Mbps maximum.
- `docs/science/reference/pdsch-bler/bler-curves.json` — `provenance.tbs_set_bits` is
  `[1024, 2048, 3072]`; no larger block size has a generated BLER curve. A 100 Mbps load at 0.5 ms
  slots needs ~50 000 bits/slot, far outside the generated set.

## Why it matters

The requested scenario ("100 Mbps downlink on the existing two-UE scenario") cannot be represented
by the current engine. Raising `bitrate_bps` to 100 Mbps just saturates the source at capacity and
the delivered rate stays at the TBS/slot ceiling.

## Possible resolutions

1. Generate larger-TBS BLER curves (re-run the offline Sionna generator in
   `docs/science/reference/pdsch-bler/`) so a single transport block can carry tens of thousands of
   bits.
2. Lift the one-block-per-slot cap (multi-block scheduling per tick), which implies a scheduler-like
   change currently out of scope.

## References

- `.scratch/initial-sls/spec.md` (Out of Scope: "scheduling", "traffic generation").
- `.scratch/phy-layer-pdsch/` (introduced the single-block CBR source).
