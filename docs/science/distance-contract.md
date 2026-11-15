# Deterministic LOS distance sweep contract

Pinned before ticket09 implementation, 2026-11-15. Compose the accepted
[array](array-contract.md), [UMa](uma-los-contract.md), and
[budget](link-budget-contract.md) contracts without changing their revisions.
New workload `link.uma-los.sweep`, schema 1, model `uma-los-link-budget`,
revision `uma-los-distance-v1`. Existing workloads retain their schemas.

The reference grid is 194 samples, horizontal distance 35 through 1000 m inclusive,
ascending, count interpolation `start+(end-start)*i/(samples-1)` with exact supplied
endpoints. Reference spacing is 5 m. The complete table is bounded to 256 rows and
65536 endpoint phase entries. Included singleton requires equal endpoints; other
counts require increasing endpoints. Counts outside 1..256, nonfinite/negative
bounds, collapsed samples and inconsistent resolved replay grids fail admission.
A finite grid may contain unsupported physical points: evaluation fails with row
index and original budget cause, no partial table, reordering, dropping or floor.

Reference geometry: carrier 3.5 GHz; gNodeB center [0,0,25] m, UE center
[d,0,1.5] m, azimuth 0 degrees. General track binds gNodeB center, fixed UE height
and horizontal azimuth [-180,180); each UE is origin xy plus d*(cos(phi),sin(phi)).
No movement/channel history is implied. Heights refer to flat z=0 ground.
Both endpoint mechanical orientations remain identity, both patterns retain
65-degree beamwidths, 8 dBi peak, 30 dB caps. Half-wave panels are 4x4/1x1.
Ideal gNodeB electrical steering updates geometrically at each elevation; UE
local-boresight is explicit and fixed, so this +x reference sees the UE rear cap.
No automatic UE orientation or steering. Radio defaults: total conducted 46 dBm,
20 MHz matched rectangular signal/noise bandwidth, 30 kHz metadata SCS, source
290 K, NF 7 dB referenced to 290 K. UMa uses rounded c=300000000 m/s,
antennas exact SI c=299792458 m/s. Support is the intersection of accepted gates.

Each row reports index, supplied horizontal sample, actual centers, global and
local angles, component and total gains, propagation loss/distances/breakpoint
and branch, watts/dBm signal/noise, SNR and bandwidth/noise conventions. Snapshot
contains full antennas/radio, track, resolved distances and revisions; envelope
provenance applies to every row. Eight rows per TUI page; CLI wait returns the
whole table, detach returns its job identifier. No queue/cancel/durability/export
or PHY scope is added.

## Independent acceptance pinned before execution

Use the existing 70-digit mpmath/Decimal analytic route (rotation matrices,
separable Dirichlet factors, squared-distance logarithms, exact Boltzmann
arithmetic), independently of runtime summation/hypot. Execute Sionna 1.2.1
commit `20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`, Apache-2.0, frozen
[environment](reference/sweep/environment.txt), on CPU. Reuse the documented
[spatial-distance defect adapter](reference/uma-los/README.md) and SI versus
rounded-c distinction. Tool antenna powers use its actual fields/rotations and
array offsets; align panel ordering, compare power without center phase.
Reference-tool totals combine these independent ingredients with SI noise;
retain original and adapted loss separately. Do not compare a mismatched speed
constant under a small rounding tolerance.

Metrics: max absolute angles 1e-10 degrees, geometry 1e-9 m, array power 1e-9,
gains/loss/signal/noise/SNR 1e-8 dB, watt relative error 1e-12. These reuse the
accepted ingredient budgets; no tolerance is widened for tool defects, phase
origin/sign, or logarithmic nulls. Fixed sweep points are resolved coherent gains,
not nulls. Existing absolute null/phasor fixtures remain separate and required.
Additional explicit independent one-link geometries include b-0.001/b/b+0.001
at b=560 m plus rotated azimuth/height samples. Every input is recorded; no seed
or runtime randomness is needed. Their error distribution validates deterministic
geometry/steering composition only, never fading, interference or stochastic CDFs.
Official calibration and Release20 research and measured errors accompany the
reference artifact before review acceptance. Milestone acceptance requires review.
