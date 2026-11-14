# Array response contract

Pinned before implementation: [ETSI TR 138 901 V19.1.0, Release 19 (2025-10)](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf),
retrieved 2026-11-14, SHA-256
`9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
Clauses 7.1.1–7.1.3 define coordinates/rotations; 7.3.0 and Figure 7.3-1 define
rectangular uniform panels and Table 7.3-1 the scalar element pattern. Clause
7.3.1 equation (7.3-1) supplies the unit-norm steering precedent. Clause 7.5
Step 11 equation (7.5-29) supplies LOS distance and spatial-offset phases.
The official PDF equation was visually inspected. This is a scalar antenna
adaptation, without the polarized field matrix, Doppler, Ricean clusters or
Step 12 attenuation. No complete channel or calibration claim is made.

## Geometry and support

Use the accepted [orientation contract](orientation-contract.md), including
opposite UE look direction and unchanged element pattern. Each panel has rows
along local +z and columns along local +y, normal +x. Element (r,c) is at
(0, (c-(C-1)/2)*dH, (r-(R-1)/2)*dV); enumerate row first, columns fastest.
The configured endpoint position is the panel center in global metres.
Both arrays rotate mechanically with their elements. Scalar matched single
polarization introduces no field projection or mismatch loss.

Engineering bounds, not additional 3GPP applicability claims: each dimension
1–8; both spacing ratios [0.1,1] wavelengths; carrier [0.5e9,100e9] Hz;
each position coordinate [-10000,10000] m; center distance [1,20000] m.
Every floating input must be finite. Coincident endpoints fail. Let D be the
sum of the two panel diagonal apertures; require distance >= 2*D²/lambda
as a conservative engineering far-field gate. This workload is a plane wave,
not spherical per-element distances. No near-field claims follow.
Use exact SI speed of light 299792458 m/s, lambda=c/f in metres. Multiply
spacing ratios by lambda; carrier changes both physical aperture and phase.
Bounds avoid overflow and keep distance below 6.7 million wavelengths.
Difference positions before normalization, use chained hypot, and compute
spatial offsets separately from the center distance to avoid subtracting
nearly equal long paths. Inputs are interpreted as their binary64 values.

## Steering, phase and power

Workload `antenna.array.evaluate`, schema 1, model `3gpp-array`, revision
`tr38901-19.1.0-array-v1`. Default dimensions are gNodeB 4x4, UE 1x1;
default spacing is 0.5 wavelengths in both axes. Positions and carrier are
required. Default gNodeB steering is `geometric` toward the UE; default UE
steering is `local-boresight`, independent of positions. Either endpoint may
explicitly select either mode or `global-direction` with a complete zenith/
azimuth pair. These are electrical steering references; none rotates the
scalar pattern or mechanically reorients the UE. Resolved snapshots include
mode (and angles for explicit global steering), complete dimensions,
spacing ratios, orientations, patterns, carrier and positions. Successful
observations add physical spacing and wavelength; invalid geometry never
receives fabricated derived directions or spacing.

Time convention is Re{h exp(+j*2*pi*f*t)}. With u from gNodeB center to UE,
local element offsets transformed globally p_t and p_r, center distance d:
h_rs = exp(j*2*pi*(-d/lambda + u.p_t/lambda - u.p_r/lambda)).
This matches the negative distance and positive endpoint-look dot products
in (7.5-29), without path attenuation. Phases are principal radians [-pi,pi).
The exposed matrix is indexed [UE element][gNodeB element].

For endpoint look direction v and steering reference s, define a_n(v)=
exp(+j*2*pi*v.p_n/lambda). Transmit w_n=conj(a_n(s))/sqrt(N).
Receive combining vector q_n=a_n(s)/sqrt(N), applied as q^H. Thus each
endpoint factor is sum a_n(v)*conj(a_n(s))/sqrt(N). Both weight vectors have
squared norm one. The combined coefficient is the product of these factors,
exp(-j*2*pi*d/lambda), and 10^((G_t+G_r)/20). Element gains G are dBi;
array power gains are squared factor magnitudes, dimensionless. Coherent
factors have amplitude sqrt(N), power N, not N². Total conducted transmit
power is an external fixed scalar multiplying the squared coefficient;
changing N never increases that input power. Receive unit-norm combining
provides coherent N power gain under independent equal receiver noise,
without implementing noise or SNR here. The coefficient includes antenna
amplitude only, and must never be called received power or a link budget.

Centering fixes the reference origin. A different origin introduces a common
unit complex factor that can be removed when comparing power or normalized
relative phase. Such a change is phase-equivalent only after aligning origins
and weights; per-element relative phase differences remain observable.
Translating both endpoints together leaves these center-relative results
invariant. Changing physical distance changes center phase, not array gain.
Cancellation nulls use absolute complex/power comparisons; argument at zero
is undefined, so outputs retain real/imaginary components instead of inventing
a phase angle for a zero combined response.

## Independent acceptance and reuse

Tolerances fixed before equations: oriented angles 1e-10 degrees and scalar
gains 1e-9 dB (existing contract); local array complex components 1e-11;
array power 1e-9 absolute; full coefficient and phase phasors 2e-7 absolute
for default elements across the bounded distance/carrier envelope. Center
phase error is dominated by binary64 position/distance and division over
6.7 million cycles (about 1e-8 radians); the budget allows accumulated
rounding without masking sign or quarter-wave errors. High configurable
element gains scale the complex tolerance by 10^((G_t+G_r)/20). No relative
error criterion is used at zeros, no phase-angle comparison across a seam.

Independent analytic fixtures use lambda=0.5 m at 599584916 Hz: a single element
has factor 1; geometric 4x4 gives amplitude 4, power 16. Two half-wave
horizontal elements with look y component 1/2 and local boresight steering
have centered phases +/-pi/4, sum/sqrt(2)=1. Two elements with y component
1 give +/-pi/2 and cancel. A compound (30,30,30) orientation and global +x
has local components (3/4,-sqrt(3)/8,5/8), independently established in the
orientation contract; these give nontrivial array offset phases directly.
At d=10 m and lambda=0.5 m center phase is zero; d=10.125 m gives -pi/2.
Direct-path phase differences use centered offsets rather than subtraction
of large distances. Translation invariance and reference-phase removal
are checked separately from amplitude and transport equivalence.

[Sionna v1.2.1 antenna source](https://raw.githubusercontent.com/NVlabs/sionna/v1.2.1/src/sionna/phy/channel/tr38901/antenna.py)
and [coefficient source](https://raw.githubusercontent.com/NVlabs/sionna/v1.2.1/src/sionna/phy/channel/tr38901/channel_coefficients.py),
commit `20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`, Apache-2.0, were inspected
online. Its centered y–z panel positions and positive endpoint spatial dot
products overlap. Sionna enumerates columns first with rows toward -z; our (r,c) maps to
Sionna index (R-1-r)+c*R. Align ordering/origin before phase comparison.
Its `_step_11_los` uses positive distance phase, unlike the official negative
phase in (7.5-29). Remove the center phase before spatial comparison; do not
claim whole-coefficient agreement. Full polarized fields also differ from
our matched scalar model. Sionna was inspected, not executed. No Sionna
source is copied and no runtime Python dependency is introduced. Independent
analytic/radical fixtures are the acceptance oracle, not Sionna output.

The compound two-element real factor is sqrt(2)*cos(pi*sqrt(3)/16) =
1.33321521818873264998736206184099371636. The positive-y element phase is
-pi*sqrt(3)/16 = -0.34008738079391584698638967330790419980 rad.
These radical expressions were evaluated independently using mpmath 1.3.0
at 70 decimal digits (BSD-3-Clause tool, no copied source), executed with
`uv run --with mpmath==1.3.0 python`; they do not import the Rust engine.
The finite decimal constants are rounded once to binary64 for offline tests.
Transport consistency requires exact binary64 equality separately from
these scientific budgets. JSON uses the pinned serde_json float_roundtrip
feature to prevent repeated snapshot/HTTP parsing from changing values.

Additional high-precision expressions executed with the same pinned mpmath:
10^(16/10) = 39.8107170553497250770 is the two-boresight-element coefficient
power; two coherent 4x4 panels multiply it by 256, giving
10191.5435661695296197. Comparing the integer-wave and quarter-wave center
ranges checks common-phase power invariance, independently of array-factor
checks. Coefficient-power fixtures use absolute 2e-7 (rounding amplification
when squaring amplitudes), while endpoint array power retains 1e-9.
At 20000 m, 100e9 Hz, exact SI c gives principal center phase
0.603418009788342955154 rad. This independently exercises argument reduction
at the largest admitted distance/carrier. The constants use
`m.power(10,m.mpf(16)/10)` and `-2*m.pi*m.frac(m.mpf(20000)*100000000000/299792458)`
with principal wrapping, rather than production numerical code.
