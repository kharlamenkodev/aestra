# 01: Record per-observation MCS so "MCS vs distance" can be plotted

**Status:** needs-triage

**Blocked by:** None.

## Summary

A user wants to plot **MCS vs distance** for each UE in a downlink run. Today that is
impossible as a plot: MCS is a single immutable **per-job** constant, not a per-`(tick, ue_id)`
measurement, and no MCS column is written to the result CSV.

## Evidence

- `crates/sls-server/src/workload/phy.rs` — `PhyInput`/`ResolvedPhy` carry one `mcs: u8` for the
  whole job; every transport block emitted by the CBR source reuses that one index.
- `crates/sls-server/src/workload/timeline.rs` — `TimelineLayout::phy_fields()` writes only
  `phy_delivered`, `phy_errored`, `phy_bler`, `phy_offered_bits`, `phy_goodput_bits`; there is no
  `phy_mcs` column.
- `crates/sls-core/src/phy/traffic.rs` — `CbrTrafficSource` stamps the fixed `mcs` onto every
  `PhyMessage`.
- The specification lists "Adaptive MCS, HARQ retransmissions, scheduling" as out of scope, so the
  single-config-MCS model is intentional, not a bug.

## Why it matters

The requested 4-plot deliverable is "received DL bitrate vs distance" and "MCS vs distance" for two
UEs. The first is backed by `phy_goodput_bits`; the second has no per-row source at all. A
"plot" of the constant would be a flat horizontal line.

## Possible resolutions

1. **Cheap / low value:** add a `phy_mcs` measure column echoing the per-job constant, so the plot
   exists but is flat by construction.
2. **Meaningful / design change:** introduce per-UE or per-tick MCS selection (link adaptation),
   record the chosen index per observation, and only then plot a real MCS-vs-distance curve. This is
   currently out of scope and needs a new milestone/spec before implementation.

## References

- `.scratch/initial-sls/spec.md` (Out of Scope: "Adaptive MCS … scheduling").
- `.scratch/phy-layer-pdsch/` (the PHY milestone that introduced the fixed-MCS CBR model).
