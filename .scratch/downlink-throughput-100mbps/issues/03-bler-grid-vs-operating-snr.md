# 03: Committed scenarios operate above the BLER curve grid, so the PHY verdict layer is never exercised

**Status:** needs-triage

**Blocked by:** None.

## Summary

The generated PDSCH BLER curves cover SNR −10…30 dB, but the committed UMa LOS scenarios run at
~48–54 dB (100–200 m, 46 dBm, 4×4 array). Any transport block actually offered at that SNR would be
**rejected** as out-of-grid and fail the job, so the PHY receive/verdict layer is effectively never
exercised in the reference scenarios. "Received bitrate vs distance" therefore has no BLER-driven
variation to show today.

## Evidence

- `docs/science/reference/pdsch-bler/bler-curves.json` — `provenance.snr_db` is
  `{ min: -10.0, max: 30.0 }`.
- `crates/sls-core/src/phy/bler.rs` — `bler_at` rejects a lookup outside the grid
  (`PhyError::Snr`); `PdschPhy::receive` propagates that rejection and fails the job.
- `docs/science/reference/scenario/independent.json` — start SNR ≈ 54.37 dB, end ≈ 48.31 dB.
- `docs/science/reference/two-ue/independent.json` — same operating band.
- `docs/science/reference/two-ue/evaluation.toml` — the comment records the workaround:
  `bitrate_bps = 1 000 000` with `tbs_bits = 1024` yields `floor(1e6·0.0005/1024) = 0` blocks per
  tick, so no block is offered and no out-of-grid verdict is fabricated.

## Why it matters

Even after issue 02 (capacity) is resolved, the committed scenarios still sit far above the BLER
grid, so goodput would be a flat step at capacity and every MCS would look identical. Meaningful
"bitrate vs distance" or "MCS vs distance" curves require an operating point **inside** −10…30 dB
(larger distance, lower power, or a wider curve grid).

## Possible resolutions

1. Add a scenario whose geometry places SNR inside the grid (e.g. extend the trajectory well past
   1 km, or reduce conducted power), so the BLER draw actually varies.
2. Regenerate the BLER curves over a wider SNR range covering the reference operating band.

## References

- `docs/science/reference/pdsch-bler/` (curve generation and provenance).
- `docs/science/reference/scenario/` and `docs/science/reference/two-ue/` (committed scenarios).
