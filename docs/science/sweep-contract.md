# Angular sweep contract

Contract and tolerances fixed before implementation for ticket 06. The existing
[element](element-contract.md), [orientation](orientation-contract.md) and
[array](array-contract.md) contracts remain in force, including engineering bounds,
UE local-boresight default, matched scalar polarization and negative distance phase.

## Grid and fixed scenario

`antenna.array.sweep`, schema 1, model `3gpp-array`, revision
`tr38901-19.1.0-array-v1`, grid convention `angular-count-grid-v1`.
Both axes require `start_deg`, `end_deg`, `samples` and `end` (`included` or
`excluded`). Zenith endpoints lie in [0,180], azimuth endpoints in [-180,180].
Each count is 1–256; their product is at most 256. Increasing axes only.
An included singleton requires identical endpoints; otherwise start < end.
For count n > 1, included values are start + (end-start)*(i/(n-1));
excluded values use i/n, also when n=1. Included endpoints are assigned
exactly, with no cumulative addition or fused multiply-add. Reject any
nonfinite input, collapsed/nonincreasing floating samples or inconsistent axis.

Generated azimuths must lie in [-180,180): +180 is only an excluded bound.
No seam wrapping. Reject a sampled zenith pole unless the azimuth axis is
exactly the singleton 0 degrees. Thus each ray is unique, with no silently
removed or reordered rows. Enumerate zenith ascending outside, azimuth ascending
inside (azimuth fastest), zero-based row indices. These semantics support
one-dimensional cuts and two-dimensional rectangular grids, not arbitrary lists,
step-size grids, distance grids or adaptive sampling.

Required fixed inputs: carrier Hz, gNodeB origin_m, distance_m, and both endpoint
antenna blocks (orientation, pattern, panel, steering default exactly as the scalar
array workload). UE center = origin + distance * spherical unit ray. At exact
poles construct [0,0,+/-1]; at zenith 90 use z=0 exactly. Orientations and explicit
steering angles stay fixed over the grid; geometric steering follows each ray.
No automatic UE mechanical reorientation or electrical steering. Retain generated
angles and both actual binary64 center positions in every result row; evaluate
the existing ArrayLink using those positions. Its bounds, including far field,
apply independently to every point. At most 65536 phase entries across the sweep
(points * gNodeB elements * UE elements); this bounds the complete response.
Resolved snapshots retain all fixed inputs, exact resolved axes and conventions.

Invalid grids and oversized phase tables fail admission. A physical point failure
fails the entire job with its row index and original numerical cause. No partial
result is published. Successful rows are published atomically only after all points
succeed, with completed_points = total_points. This does not establish cancellation,
restart durability, resumability or partial-result guarantees for future jobs.

The HTTP result returns the complete bounded `observation.rows` array, without row
pagination or truncation. Job-list pagination remains separate. CLI wait prints
the whole JSON envelope; detach prints the admitted UUID. The monitor retrieves
whole results and shows eight rows per result page; n/p + Enter change result
pages, preserving row order and permitting every row to be inspected. No plots,
parameter editor or monitor submission.

## Acceptance budgets

Binary64 grid values must equal the documented expression exactly; repeat runs,
snapshot replay and direct scalar evaluation of the retained positions must agree
exactly on the same engine/build. Scientific comparisons are separate: local angles
1e-10 degrees, gain 1e-9 dB, array complex components 1e-11 absolute, array power
1e-9 absolute, coefficient and phase phasors 2e-7 absolute for default gains (scaled
by element amplitude for configured gain). These retain earlier scalar/array budgets.
Use absolute complex differences at nulls and unit phasor differences across phase
seams; no undefined null argument or relative null metric. Count-based interpolation
has a few rounding operations over at most 360 degrees; 1e-12 degrees suffices for
independent decimal grid values. It is not permission to merge adjacent samples.
Sionna double-precision comparisons use these same budgets for overlapping quantities;
no full-coefficient comparison across incompatible center-phase conventions.

## Primary reference and adaptations

Pinned official baseline: [TR 38.901 V19.1.0 Release 19](https://www.etsi.org/deliver/etsi_TR/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf),
verified online 2026-11-15. Clauses 7.1.1–7.1.3 (coordinate transformations),
7.3.0 Figure 7.3-1/Table 7.3-1 (panel/element), 7.3.1 equation (7.3-1)
(unit-norm weights), and 7.5 equation (7.5-29) (LOS spatial phases) apply.
Clause 7.8.1/Table 7.8-1 and 7.8.2/Table 7.8-2 define larger scale/full
calibration. Our deterministic angular cuts isolate their antenna ingredient:
one centered panel per endpoint, one scalar matched polarization, one LOS ray,
no random topology/LOS selection, penetration, shadowing, clusters, fast fading,
path attenuation or network CDF. It is an analytical antenna reference adapted
from the model, not an official calibration dataset or full channel conformance.
No Release 20 changes are adopted. Table 7.8-2 configuration 1 uses dual-polarized
4x4 panels (two horizontal panels, half-wave element spacing and 2.5-wavelength
panel spacing), with an isotropic dual-polarized single-element UT. Our 4x4 case
keeps one panel's geometry and replaces polarization/port mapping and the UT pattern
with the agreed scalar model. The 0.5 m reference wavelength replaces its listed
6/30/60/70 GHz carriers; wavelength-normalized antenna quantities are compared.
Network coupling loss, SIR, delay/angular-spread and singular-value CDFs remain
outside this antenna-only adaptation.

Analytic cut: identity gNodeB, UE bearing 180 degrees, half-wave 1x2 gNodeB,
1x1 UE, fixed local-boresight weights, zenith 90, azimuth 0/30/90 degrees.
Transmit factors are sqrt(2), 1, 0; powers 2, 1, 0 at fixed conducted power.
At 60 degrees the independent closed form is 2*cos(pi*sqrt(3)/4)^2 =
0.08727580189782183 linear.
Element gains are 8, 8-10800/4225, 8-97200/4225 dBi at both endpoints.
A compound (30,30,30) rotation at global +x uses the independent radical
local vector (3/4,-sqrt(3)/8,5/8) and factor sqrt(2)*cos(pi*sqrt(3)/16).
Geometric steering gives sqrt(N) at every direction without rotating the pattern.
Pole and rear-seam cases exercise coordinate canonicalization and attenuation caps.

Independent tool execution and generated artifact provenance are recorded in
[the reference notes](reference/sweep/README.md).
