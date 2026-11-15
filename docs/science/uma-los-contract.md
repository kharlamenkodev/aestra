# Deterministic UMa outdoor LOS attenuation

Pinned before implementation: [ETSI TR 138 901 V19.1.0 (2025-10), Release 19](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf),
retrieved 2026-11-15; SHA-256
`9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
Visually verified printed pages 36 and 38, clause 7.4.1, Table 7.4.1-1,
UMa LOS row and notes 1, 2, 6, 7. No latest-version or full-conformance claim.

The table specifies horizontal distance 10–5000 m, BS height 25 m, UT height
1.5–22.5 m, and frequency strictly between 0.5 and 100 GHz. Distances in
logarithms are normalized by 1 m, frequency by 1 GHz. Note 1 uses Hz in
b = 4*(hBS-hE)*(hUT-hE)*f/c with c=300000000 m/s. With D the 3D distance:
PL1=28+22*log10(D)+20*log10(fGHz);
PL2=28+40*log10(D)+20*log10(fGHz)-9*log10(b²+(hBS-hUT)²).
The table includes equality in both branches. Note 1 gives hE=1 m with
probability one below UT height 13 m; greater heights generally require
stochastic environment selection.

## Product restrictions and conventions

This scalar slice supports horizontal distance [10,5000] m, BS height exactly
25 m and UT height [1.5,13) m. Reject 13 m and above rather than adding random
environment selection (even though 13 m itself has C=0). The frequency range is
strictly (0.5e9,100e9) Hz. These deliberately conservative height restrictions
are project support bounds, distinct from the table's wider UT range.
The agreed 35 m–1 km, 3.5 GHz, 25/1.5 m case is included.

Core `UmaLos` binds a `LosGeometry` and `Carrier`. Geometry explicitly selects
horizontal metres or 3D metres, with both physical endpoint heights in metres.
3D input must exceed the absolute height difference; derive horizontal distance
as sqrt(D-delta)*sqrt(D+delta), avoiding subtraction of squares. Horizontal input
uses hypot(distance,delta) for D. Apply horizontal applicability after conversion.
Do not clamp or extrapolate. All inputs must be finite and positive where physical.

Use the table's rounded c for this empirical attenuation model, preserving its
560 m breakpoint at 3.5 GHz and reference heights. Existing antenna wavelength
and phase calculations retain exact SI c=299792458 m/s. This deliberate
model-specific convention is retained in provenance; it does not redefine SI.
The first branch includes b; second branch applies strictly above b, only where
b is inside the supported horizontal range. Both meet algebraically because
40*log10(sqrt(b²+delta²))-9*log10(b²+delta²)=22*log10(D).
No artificial breakpoint is forced inside the model range at other frequencies/heights.

Result attenuation is positive power loss in dB, separate from all antenna gains.
No antenna, received power, noise, SNR, shadow fading (the table's 4 dB is a
statistical standard deviation, never a fixed added loss), stochastic LOS selection,
NLOS, penetration, multipath or distance sweep is implemented here.

## Acceptance fixed before implementation

Absolute tolerances: attenuation 1e-9 dB; distance/breakpoint 1e-9 m;
geometry/unit cross-representation 1e-9 dB. These exceed ordinary binary64
roundoff over this bounded scalar calculation by thousands of times, while
rejecting wrong units, horizontal-for-3D substitution, free-space substitution,
wrong slope/height correction and added shadow loss. Branch identity is exact.
Near-breakpoint distances b±0.001 m distinguish branch slope and inclusion.
Independent decimal arithmetic at 70 digits supplies versioned fixture values;
Rust tests never calculate expected loss through production code. Separate
Sionna 1.2.1 CPU observations check overlapping LOS equations with its exact-SI
breakpoint convention explicitly recorded. Numerical references are independent
of API/core equality tests. These adapted single-link checks are not official
clause 7.8 statistical/full-channel calibration.
