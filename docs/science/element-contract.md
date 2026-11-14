# Single element scientific contract

Pinned baseline: [ETSI TR 138 901 V19.1.0 (2025-10), 3GPP Release 19](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf),
clauses 7.1 (coordinates), 7.3.0, Table 7.3-1 (element power pattern).
Verified online before equation implementation. This is a controlled baseline, without a latest-version claim.
No Release 20 changes are adopted.

Angles are degrees in the element's local frame: zenith from +z, azimuth from +x toward +y.
Boresight is (zenith 90, azimuth 0), along +x. Accept zenith [0,180], azimuth [-180,180],
including both representations of the rear seam; do not wrap invalid angles.
The table uses 65-degree horizontal/vertical beamwidths, 30 dB horizontal/combined cap,
30 dB vertical sidelobe cap, and 8 dBi peak gain. Its vertical/horizontal quadratic
attenuations have coefficient 12; cap each cut, sum them, cap again, subtract from peak.
Output is scalar power gain in dBi, not electric field or polarized channel amplitude.

## Supported configurable envelope

This implementation's engineering envelope, rather than additional standard applicability claims:
all values finite; horizontal beamwidth [1,360] degrees, vertical [1,180] degrees,
peak gain [-100,100] dBi, maximum attenuation and vertical sidelobe attenuation [0,100] dB.
Zero attenuation is meaningful; zero beamwidth is invalid. Bounds avoid overflow and meaningless
unbounded parameters. Defaults above are frozen in each resolved job snapshot.
No frequency is consumed by this angular pattern. In the standalone element workload, orientation, polarization fields, arrays,
multiple observations, sweeps, path loss and alternate models are rejected. A model identifier
and exact revision are mandatory after resolution.

## Independent analytical fixtures

These are project adaptations of the element table, not official complete-channel calibration
(clause 7.8), and establish no channel conformance. Expected numbers are derived here without
calling production Rust or copying another implementation as a numerical oracle:

| Zenith   | Azimuth | Derivation of gain (dBi)             | Expected            |
| -------- | ------- | ------------------------------------ | ------------------- |
| 90       | 0       | peak, zero angular deviation         | 8                   |
| 90       | +/-32.5 | half beamwidth: 8 - 12/4             | 5                   |
| 122.5    | 32.5    | two half beamwidth losses: 8 - 3 - 3 | 2                   |
| 25       | 0       | one full beamwidth: 8 - 12           | -4                  |
| 90       | 65      | one full beamwidth: 8 - 12           | -4                  |
| 0 or 180 | 0       | 8 - 12*(18/13)^2 = -2536/169         | -15.005917159763314 |
| 90       | +/-180  | horizontal cap: 8 - 30               | -22                 |
| 0        | 65      | combined uncapped loss exceeds 30    | -22                 |

Additional exact boundary fixtures use horizontal beamwidth 60 degrees and cap 27 dB:
(90,89) yields 8 - 7921/300 = -18.403333333333332;
(90,90) yields -19; (90,91) yields -19. Vertical cap is independently exercised with
vertical beamwidth 30 and sidelobe cap 12: (0,0) yields -4.
A zero combined cap yields the configured peak everywhere.

Absolute tolerance is 1e-12 dB for binary64 analytical gain, including rational constants rounded
to binary64. These cases use bounded arithmetic, no transcendental operations, and a handful of
roundings; this tolerance exceeds rounding error while detecting sign, degree/radian, missing-cut,
wrong-cap and wrong-boresight defects. HTTP/CLI round trips preserve binary64 through JSON;
equivalence tests require equal resolved snapshots and scalar values, not wider physical tolerance.
Nonfinite and out-of-range values must fail with a named field; unsupported schemas/models must fail
without a fabricated gain.

## Reuse assessment

[NVIDIA Sionna v1.2.1 antenna source](https://github.com/NVlabs/sionna/blob/v1.2.1/src/sionna/phy/channel/tr38901/antenna.py),
`AntennaElement.field`, pattern `38.901`, double precision, slant zero, is a compatible optional
cross-check for default parameters: radians in, squared field magnitudes converted to dB out.
Its [Apache-2.0 license](https://github.com/NVlabs/sionna/blob/v1.2.1/LICENSE) permits reuse.
Tag v1.2.1 resolves to commit `20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4` (verified with git ls-remote).
The exact release pins the assessment; no source is vendored or copied. TensorFlow installation
is disproportionate to this scalar rational check, so it is not a runtime or test dependency.
This assessment is source inspection, not a claim that Sionna was executed. The independently
hand-derived fixtures above are the acceptance oracle and run offline.

The separate [endpoint workload](orientation-contract.md) adds mechanical orientation without changing
this standalone input contract, pole meridians, numerical equation or revision.
