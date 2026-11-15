# Static outdoor UMa LOS link budget

Contract fixed before implementation for ticket 08. Schema 1 workload
`link.uma-los.evaluate`, model `uma-los-link-budget`, revision `uma-los-budget-v1`.
The accepted element, orientation, array, sweep and UMa LOS contracts/revisions
remain unchanged. One path, one gNodeB, one UE, matched scalar polarization.
No interference, fading, NR measurement, resource allocation or PHY abstraction.

## Primary evidence

Consulted online 2026-11-15, pinned without a latest-version claim:

- [TR 38.901 V19.1.0](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf):
  accepted antenna clauses 7.1, 7.3 and 7.5; attenuation Table 7.4.1-1 and notes.
  Prior provenance and reference artifacts remain authoritative for these ingredients.
- [TS 38.104 V19.4.0 (2026-04)](https://www.etsi.org/deliver/etsi_ts/138100_138199/138104/19.04.00_60/ts_138104v190400p.pdf),
  5.3.1 Figure 5.3.1-1 and 5.3.2 Table 5.3.2-1 distinguish nominal channel
  bandwidth from transmission bandwidth. The 20 MHz/30 kHz FR1 entry is 51 RB.
- [TS 38.211 V19.3.0 (2026-04)](https://www.etsi.org/deliver/etsi_ts/138200_138299/138211/19.03.00_60/ts_138211v190300p.pdf),
  4.2 Table 4.2-1 defines numerologies; 4.4.4.1 defines twelve subcarriers/RB.
  Thus 51*12*30000 = 18.36 MHz is an RB-grid span, not nominal 20 MHz.
- [BIPM SI defining constants](https://www.bipm.org/en/measurement-units/si-defining-constants):
  exact Boltzmann constant k = 1.380649e-23 J/K.
- [Analog Devices, System Noise-Figure Analysis for Modern Radio Receivers,
  2013-06-14](https://www.analog.com/en/resources/technical-articles/system-noisefigure-analysis-for-modern-radio-receivers.html):
  equivalent input receiver temperature Te = T0*(F-1), T0 = 290 K.

## Engineering bandwidth and receiver convention

`channel_bandwidth_hz` is explicitly the common rectangular signal integration
and receiver equivalent noise bandwidth, convention `matched-rectangular-channel-v1`.
All configured total conducted signal power falls within that passband. The path
and antenna response are narrowband/flat at the configured carrier across it.
This engineering approximation does not create an OFDM waveform, occupy every
nominal-channel frequency with NR data, select RBs or calculate PDSCH power.
No occupied-signal bandwidth is inferred. SCS is validated metadata only; changing
it does not alter aggregate power or noise. No band/channel/SCS allocation
conformance is claimed. Never substitute 18.36 MHz noise for the reference
20 MHz signal integration. Future resource allocation needs a separate contract.

`source_temperature_k` is available antenna/source noise temperature, not receiver
physical temperature. `ue_noise_figure_db` is referenced to T0=290 K, held fixed
as source temperature changes. F=10^(NF/10), Te=290*(F-1), and input-referred
combined noise N=k*B*(Tsource+Te) watts. At Tsource=290 this equals k*T0*B*F;
away from 290, k*Tsource*B*F would incorrectly scale the fixed receiver noise.
Assume matched loads, white classical thermal noise, independent equal per-element
receiver noise and unit-norm receive combining; no correlation or losses ahead
of the specified noise reference. No universal receiver physics claim follows.
Doubling source temperature alone gives 10log10((580+Te)/(290+Te)), not 3.0103 dB
at NF=7. Doubling source temperature at NF=0, or doubling bandwidth, gives 3.0103 dB.

## Power, composition and support

`total_conducted_power_dbm` is aggregate across transmit elements before gains,
not per-element power or EIRP. Unit-norm weights remain the accepted array model.
For each endpoint expose local angles, element gain dBi, dimensionless squared
array factor, and total endpoint gain = element dBi + 10log10(array gain).
Apply propagation once: Pr_dBm = Pt_dBm + Gt_dBi + Gr_dBi - PL_dB.
Pr is aggregate received signal over the common passband after ideal combining;
N has the same input reference and bandwidth. SNR_dB=Pr_dBm-N_dBm; no interference.
This is neither RSRP nor SINR. Common complex phase has unit magnitude and cannot
change single-path power. Do not multiply an already antenna-weighted coefficient
by antenna gains again. dBm=10log10(Pw/0.001); Pw=10^((dBm-30)/10).
Power dB uses 10log10(ratio); complex amplitudes would use 20log10.

Geometry is specified once by global panel centers in metres above common flat
z=0 ground. Propagation derives horizontal separation and heights from those same
centers. Intersection of accepted antenna and UMa bounds applies, including
25 m BS, 1.5 <= UE height <13 m, 10–5000 m horizontal separation, far field,
and 0.5e9 < carrier <100e9 Hz. Antenna exact SI c=299792458 and empirical UMa
rounded c=300000000 remain distinct and appear separately in provenance.
Defaults: 46 dBm, 20e6 Hz, 30e3 Hz SCS, 290 K, 7 dB NF; antenna defaults
4x4/1x1, geometric gNodeB and explicit local-boresight UE steering.

Additional engineering bounds: conducted power [-100,100] dBm; common bandwidth
[1e6,400e6] Hz; source temperature [1,2000] K; NF [0,40] dB; SCS one of
15000,30000,60000,120000,240000 Hz. All finite. These prevent nonsensical/unbounded
arithmetic and are not additional NR standard support claims. Nonpositive or
nonfinite derived gains/powers fail with the original field and cause; exact zero
response fails explicitly as `zero_array_response`, without epsilon floors or
undefined logarithms. Nonzero array power <=1e-22 fails as `unresolved_array_response`: the accepted
1e-11 absolute factor resolution cannot establish its logarithmic gain. This is
an explicit support rejection, never a substituted epsilon gain. Larger resolved
near-nulls remain finite observations; relative/dB accuracy deteriorates near the
resolution boundary. Numerical agreement tolerances below apply to the listed
reference cases, not arbitrary logarithmic null residuals. Underflow to
zero and overflow fail rather than publishing NaN/Infinity or fabricated power.

## Standalone core representation boundary

`LinkBudget` binds the accepted array link and radio assumptions. Its one-method
`BudgetEvaluation` contract computes and validates the complete budget, then calls
a supplied `BudgetReport` once with unit-documented endpoint gains, propagation,
powers and SNR. The report's associated output type belongs to its caller. The
server implements this port as a JSON representation; independent core tests use
their own report, including a standalone SNR-margin representation. The core has
no stored-result observation/getter API and no serialization dependency. All
numerical equations and validation complete before representation begins.

## Independent acceptance fixed before production equations

Use the existing independent 70-digit Decimal propagation evidence plus independent
70-digit mpmath geometry/element and analytic array-factor calculations. The
versioned generator imports no production Rust or server. Fixed cases: 35 m,
1000 m, 559.999/560/560.001 m; 1x1 versus 4x4 at fixed power; off-steering,
pattern rotation, UE orientation/array effects; +3 dB transmit power; doubled
bandwidth and temperature (both zero and nonzero NF); changed NF; units and
invalid bounds. Tolerances: 1e-8 dB budget/gain/SNR, 1e-9 absolute array power,
1e-9 m geometry, 1e-12 relative watt powers. These exceed accepted ingredient
rounding and bounded transcendental accumulation while detecting duplicated N,
path loss, wrong noise reference or dBm/W conversion. Near-null comparisons use
absolute array power, never relative error. No expected budget is produced by
calling production equations through another interface.

These deterministic one-link fixtures adapt ingredients of TR 38.901 clause 7.8,
without random topology, polarization matrices, clusters or network distributions.
They are not official full calibration or blanket Release 19 conformance. No
Release 20 behavior is adopted. Optional external reference dependencies remain
isolated from offline Rust tests and runtime.
