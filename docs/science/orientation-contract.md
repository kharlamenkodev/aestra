# Endpoint orientation contract

Pinned before coordinate implementation: ETSI TR 138 901 V19.1.0 (2025-10),
3GPP TR 38.901 Release 19, the existing element baseline. Primary official
[PDF](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf),
retrieved 2026-11-14, SHA-256
`9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
Reproduce with `curl -fLsS <linked URL> -o tr.pdf`, `sha256sum tr.pdf`,
and `pdftotext -layout tr.pdf tr.txt`. Clauses 7.1.1–7.1.3, Figures 7.1.1 and
7.1.3-1, equations (7.1-1)–(7.1-8) define the adopted geometry. Clause 7.3.0,
Table 7.3-1 defines the unchanged scalar pattern. Clause 7.5 Step 1(c,e)
distinguishes departure/arrival and endpoint orientations. The PDF equations
and figures were inspected directly, including the composite matrix; no
Release 20 changes, latest-version or complete-channel conformance claim.

## Convention fixed for this workload

`antenna.endpoints.evaluate`, schema 1, model `3gpp-element`, new revision
`tr38901-19.1.0-orientation-v1`. Standalone `antenna.element.evaluate` and its
`tr38901-19.1.0-v1` revision retain their old local-angle semantics.
Both GCS and LCS are right-handed orthonormal Cartesian frames, x cross y = z.
Global +z is up. Local element boresight is +x. Zenith theta is measured from
+z in [0,180] degrees, azimuth phi from +x toward +y in [-180,180] degrees
(including either input seam). Elevation would be 90 minus zenith; no elevation
input is accepted. Every input must be finite and within range, without wrapping.

Orientation is intrinsic z-y-x: bearing alpha about global z, downtilt beta
about the resulting y axis, slant gamma about the resulting x axis. All three
use right-hand-positive rotations and accept [-180,180] degrees. Thus positive
bearing turns +x toward +y and positive downtilt turns +x toward -z.
Local-to-global column vectors use R = Rz(alpha) Ry(beta) Rx(gamma);
global-to-local uses its transpose. Internally trig uses radians.

Global `direction` is the unit ray from gNodeB toward UE, u =
(sin(theta)cos(phi), sin(theta)sin(phi), cos(theta)). gNodeB evaluates R_gNB^T u;
UE evaluates R_UE^T (-u), the arrival look direction from UE toward gNodeB,
not the forward wave travel vector at the receiver. No positions or distances
are inferred. Both endpoints default to identity (0,0,0), independently of link
direction: for a horizontal +x ray the default gNodeB sees boresight and UE sees
rear. There is no automatic UE steering. Each endpoint has its own optional
complete element-parameter block, with the same defaults/envelope and same
core element implementation. Omitted/null orientations resolve to identity;
a supplied orientation requires all three angles. Matched single polarization
is an explicit fixed `polarization = "matched-single"` selection, defaulted
when omitted; it applies no mismatch loss. Mechanical slant rotates geometry;
it does not introduce polarized fields, cross polarization, or field projection.

Results report the submitted global direction, gNodeB and UE global look
directions, each endpoint's local zenith/azimuth and scalar element gain in dBi.
The immutable resolved configuration includes both complete orientations and
patterns plus the fixed polarization; provenance names the convention
`right-handed-intrinsic-zyx-v1` and its sources. No gain sum is a link budget.

## Numerical acceptance fixed before implementation

Use binary64; tolerance is absolute 1e-10 degrees for each transformed angle
and 1e-9 dB for oriented gains. Spherical conversion uses atan2(hypot(x,y),z)
rather than acos(z), avoiding pole amplification. About thirty bounded
multiplications/additions and trig conversions incur roughly 100 epsilon
absolute vector error; away from poles this is well below the angle budget.
The gain derivative within the configurable envelope is bounded by about
70 dB/degree (12*(angle/beamwidth)^2 with caps at most 100 dB and beamwidth
at least 1 degree), motivating a separate gain budget. The independent fixtures use the 65-degree default
beamwidths, whose combined derivative bound is below 3 dB/degree; the 1e-9 dB
budget exceeds propagation of their 1e-10-degree angular budget.
Near poles azimuth is ill-conditioned; the numerical definition explicitly
canonicalizes hypot(x,y) <= 32*f64::EPSILON to zenith 0 or 180 and azimuth 0.
This is a coordinate singularity policy, not rejection or a guessed gain.
At an exact pole the analytical pattern is evaluated at that canonical meridian;
standalone local-angle jobs retain their original explicit pole azimuth.
Above that tiny threshold preserve azimuth, including near-pole directions.
Canonical output seam is [-180,180); input +180 and -180 are equivalent.
No approximate seam snapping is allowed. Signed zero is observationally zero.

## Independent fixtures

Project-owned analytic fixtures, not official calibration datasets. Identity,
axis rotations, and poles follow unit axes directly. A 32.5-degree bearing
for global (90,0) gives local (90,-32.5), gain 5 dBi. A 32.5-degree downtilt
for that ray gives local (57.5,0), gain 5 dBi. Identity plus UE bearing 180
produces 8 dBi at both endpoints for the horizontal +x link.

For the genuine compound orientation (30,30,30), write s=1/2, c=sqrt(3)/2
in the three elementary matrices. For global +x, taking row one of their
product gives local (3/4, -sqrt(3)/8, 5/8). Hence theta=acos(5/8) and
phi=atan(-sqrt(3)/6), in degrees. For (45,30,60) and global (90,45),
the vector is (sqrt(3)/2, sqrt(3)/4, 1/4), giving theta=acos(1/4),
phi=atan(1/2). Decimal constants are independently evaluated from these
radical expressions with mpmath 1.3.0 at 70 digits, then rounded to binary64;
no production transform is imported. Gain follows the separately pinned
Table 7.3-1 scalar equation. Tests also exercise the opposite ray, rear seam,
local poles reached by rotation, global poles with arbitrary input azimuth,
near poles and invalid finite/range input.

Existing [Sionna assessment](element-contract.md#reuse-assessment) remains
source inspection only: Sionna was not executed. No external code or reference
data is copied and no runtime Python dependency is added. The analytic
matrix fixtures above supply independent numerical evidence.

Reproduce the compound decimal constants outside the Rust runtime with
`python -m pip install mpmath==1.3.0` and this independent expression evaluation
(mpmath 1.3.0 was executed for these constants; its BSD-3-Clause tool code is not copied):

```python
import mpmath as m
m.mp.dps = 70
for x, y, z in [(m.mpf(3)/4, -m.sqrt(3)/8, m.mpf(5)/8),
                (m.sqrt(3)/2, m.sqrt(3)/4, m.mpf(1)/4)]:
    theta = m.acos(z)*180/m.pi
    phi = m.atan2(y, x)*180/m.pi
    gain = 8-12*((theta-90)**2+phi**2)/65**2
    print(theta, phi, gain)
```

| Orientation | Global (zenith,azimuth) deg | Local zenith deg  | Local azimuth deg   | Gain dBi           |
| ----------- | --------------------------- | ----------------- | ------------------- | ------------------ |
| (30,30,30)  | (90,0)                      | 51.31781254651056 | -16.102113751986015 | 3.0137097463608246 |
| (45,30,60)  | (90,45)                     | 75.52248781407008 | 26.56505117707799   | 5.400330499972955  |

The opposite of the first local vector has theta 180 minus 51.31781254651056,
phi 180 minus 16.102113751986015, and the rear-capped gain -22 dBi.
Tests just below the pole policy threshold use (1e-14,65) degrees and expect
canonical (0,0); just above it (1e-12,65) preserves the meridian. The vector
radii are approximately 1.75e-16 and 1.75e-14, bracketing 32 epsilon = 7.11e-15.
