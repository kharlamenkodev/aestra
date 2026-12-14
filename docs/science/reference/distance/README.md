# Executed deterministic LOS distance reference

Contract fixed before production implementation: [distance-contract.md](../../distance-contract.md).
This directory contains the full 194-row 35–1000 m reference at 5 m spacing,
plus six explicit independent one-link geometry observations: 559.999/560/560.001 m
at the reference heights, and (horizontal m, azimuth degrees, UE height m)
(35,-75,2.5), (270,32.5,12), (1000,179,1.5). Every actual binary64 endpoint
position is recorded alongside the input geometry. These are independent static
links, not simultaneous users, a time evolution, or a stochastic channel.
No seed is consumed; the exact list is the replayable distribution definition.
The distribution measures deterministic geometry and composition errors, not
fading, interference, stochastic LOS probability, or a calibrated network CDF.

The canonical submission input is [configuration.json](configuration.json),
identical to `reference.toml` and the artifact's configuration as parsed. The
optional generator and HTTP input fixtures read that small record directly;
scientific comparisons still read all expected observations from the unchanged
full artifact. This avoids constructing the entire scientific data tree to submit
a tiny metadata/admission job. Generation after this input-only change reproduced
all 200 records exactly; no expected physics or tolerance changed.

## Two independent routes and exact provenance

`independent.json` retains both routes, never production Rust/API output:

- `expected`: accepted ticket08 70-digit mpmath 1.3.0/Decimal budget generator,
  composed directly on each explicit input. Rotation matrices, separable Dirichlet
  factors, squared-distance logarithms and exact SI noise arithmetic differ from
  runtime endpoint summation/hypot/binary64 calculations. Precision is owned by
  each generation run. String decimal quantities retain the full independent
  precision; Rust tests round them to binary64 only for comparison.
- `tool`: **executed** Sionna 1.2.1, commit
  [`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`](https://github.com/NVlabs/sionna/tree/20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4),
  Apache-2.0, TensorFlow 2.19.1 CPU, NumPy 1.26.4, SciPy 1.17.1,
  CPython 3.11.15. Frozen packages: [environment.txt](../sweep/environment.txt),
  plus mpmath 1.3.0. NumPy/SciPy/mpmath are BSD-3-Clause; Python is PSF licensed,
  TensorFlow Apache-2.0. No upstream source is copied or vendored.

The supplied `/tmp/sls06-reference` was absent on this host. It was recreated from
the accepted frozen requirements, then used to execute all 200 observations.
The project adapter composes the accepted antenna and UMa external adapters.
Sionna actually evaluates `PanelArray`, element fields, coordinate rotations,
rotated element positions and Step 11 array offsets. The antenna adapter uses
599584916 Hz, lambda 0.5 m; for identical half-wave panels and angles its
wavelength-normalized fields/factors/powers are frequency-invariant. The budget
and UMa carrier is 3.5 GHz. This explicit similarity mapping does not compare
physical aperture lengths at different carriers. Unit-norm beam contraction,
column/downward-row ordering adaptation, scalar field norm and centered origins
are unchanged from [ticket06](../sweep/README.md).

The UMa comparison executes both unmodified and spatial-adapted Sionna topology:
`original_loss_db` retains the upstream defect (`distance_3d` returns horizontal
distance); `spatial_si_loss_db` overrides only that observation with the endpoint
Euclidean norm, retaining upstream equations. The original route differs from
our rounded baseline by up to **1.7777367761969742 dB** over these 200 cases and
is explicitly unsuitable as an acceptance oracle. The adapted SI result agrees
with the separately evaluated 70-digit SI attenuation within
**2.842170943040401e-14 dB**. The upstream defect and different breakpoint constant
are neither hidden nor absorbed into a wider tolerance.

Sionna uses exact SI c, whereas the accepted empirical UMa table uses rounded c.
`rounded_adapted_loss_db = spatial_si_loss_db + decimal_rounded_loss - decimal_si_loss`
is a labelled **convention adapter**, including the small interval between the
two breakpoints. Both decimal losses are independently derived, and the unadapted
SI observation remains available. This verifies equation overlap; it is not a
claim of unmodified Sionna budget equality. Tool received powers use a linear-watt
cascade of independently computed tool gains/loss; noise uses SciPy's SI Boltzmann
constant and k*T0*B*F at the fixed 290 K input, then power ratios/logarithms. The
separate high-precision route and accepted tests cover non-290 K fixed receiver
noise. Runtime budget uses the accepted dBm composition and general source-plus-
fixed-receiver-temperature convention.

Center phase does not affect these single-path powers. We do not compare full
Sionna channel coefficients with the accepted negative-distance phase convention.
Existing analytic center-phase tests and absolute null/phasor fixtures remain
required; no null phase argument, relative null error, epsilon gain or fake floor
is introduced. The reference sweep uses coherent geometric gNodeB factors and
single-element fixed UE boresight; its rear pattern remains -22 dBi.

Installed source hashes were verified against raw upstream files at the exact
commit, not only against installed package labels:

| Source                   | SHA-256                                                            |
| ------------------------ | ------------------------------------------------------------------ |
| antenna.py               | `2230e97b1ffde1af323ea868b8a31ed6099331d5ce89b19a4d088d11b3d6207b` |
| channel_coefficients.py  | `68a1e48e3dffacd1adef2c22f0411cf9e51994102e58a59826ea8d33f5658585` |
| uma_scenario.py          | `ef1efa781109680a61652f0d181afb5ea48b48f0c6c3032b92308e056357e33d` |
| system_level_scenario.py | `4f033b51d28cd360809fe2325e78a5e962cbb6707747f44ddd7c7168330f6f5d` |

## Reproduction

Only optional setup needs network; runtime and Rust tests use the offline fixture.
From the repository root:

```sh
UV_CACHE_DIR=/tmp/sls09-uv-cache uv venv --python 3.11.15 /tmp/sls06-reference
UV_CACHE_DIR=/tmp/sls09-uv-cache uv pip install --python /tmp/sls06-reference/bin/python -r docs/science/reference/sweep/environment.txt mpmath==1.3.0
PYTHONDONTWRITEBYTECODE=1 CUDA_VISIBLE_DEVICES=-1 TF_CPP_MIN_LOG_LEVEL=3 TF_ENABLE_ONEDNN_OPTS=0 OMP_NUM_THREADS=1 /tmp/sls06-reference/bin/python docs/science/reference/distance/generate.py /tmp/sls09-reproduced.json
```

Compare parsed JSON with `independent.json`; formatter whitespace is not scientific
data. A second full execution reproduced every parsed value exactly. The source
hashes in the artifact must also match the table. No GPU is required. TensorFlow
prints plugin-registration warnings even with CUDA disabled; execution completed
successfully on CPU. The Rust fixture tests never launch this generator.

Standalone core comparison:
`mise exec -- cargo test -p aestra-core --test distance -- --nocapture`.
Complete real HTTP scientific comparison:
`mise exec -- cargo test -p aestra-server --test e2e distance -- --nocapture`.
Full reference/replay HTTP checks are classified deep under the existing 60-second
resource-test allowance; fast grid/admission/metadata HTTP checks retain the
100 ms bound. No gate, timeout or scientific budget has changed.

## Measured errors and pinned budgets

Core metrics cover all 200 explicit geometries; HTTP metrics cover the entire
194-row immutable sweep. HTTP agreement is scientific oracle comparison, separate
from additional exact CLI/API/core snapshot and replay consistency checks.

| Quantity                           | Maximum observed error                                 | Fixed budget   |
| ---------------------------------- | ------------------------------------------------------ | -------------- |
| Core loss / signal                 | 2.842170943040401e-14 dB                               | 1e-8 dB        |
| Core SNR                           | 3.552713678800501e-14 dB                               | 1e-8 dB        |
| Core gNodeB element / total gain   | 5.329070518200751e-15 / 4.218847493575595e-15 dB       | 1e-8 dB        |
| Core array power, both endpoints   | 0 linear                                               | 1e-9 absolute  |
| Core noise dBm                     | 0 dB                                                   | 1e-8 dB        |
| Core signal / noise watts          | 7.529248548454962e-15 / 1.257966660658442e-16 relative | 1e-12 relative |
| HTTP vs adapted tool loss / signal | 5.684341886080802e-14 dB                               | 1e-8 dB        |
| HTTP vs adapted tool SNR           | 6.394884621840902e-14 dB                               | 1e-8 dB        |
| HTTP vs tool local zenith          | 1.421085471520200e-14 degrees                          | 1e-10 degrees  |
| HTTP vs tool element gain          | 2.664535259100376e-15 dB                               | 1e-8 dB        |
| HTTP vs tool signal / noise watts  | 1.327233117999499e-14 / 1.257966660658442e-16 relative | 1e-12 relative |

Budgets were pinned before implementation and inherit the accepted ingredient
rounding bounds. They permit accumulated binary64 operations without concealing
wrong units, duplicated array gain, horizontal-for-spatial distance, breakpoint
slope, noise reference, or automatic UE steering. Breakpoint branch identity is
checked exactly at/below/above 560 m; the adjacent high-precision fixtures also
check both branch values. Error metrics at nulls remain absolute in their separate
accepted antenna suites, outside these logarithmic coherent reference rows.

## Official calibration and Release20 check

Checked official sources online on **2026-11-15**; the controlled baseline remains
[TR 38.901 V19.1.0 Release19](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf).
Clause 7.8.1/Table 7.8-1 uses network large-scale calibration without fast fading:
three sectors, 10x1 BS, fixed electrical tilt, isotropic single-element UT,
6/30/70 GHz, 49 dBm UMa at 6 GHz, 20 MHz there, 9 dB UT NF, 3D dropping,
attachment and wrapping; metrics include coupling loss and geometry with/without
noise. Table 7.8-1A adds 7 GHz conditions. Clause 7.8.2/Table 7.8-2 adds fast
fading, dual-polarized arrays/ports and channel/SIR/spread/singular-value metrics;
Table 7.8-2A adds 7/optional15 GHz and handheld patterns. These differ from our
3.5 GHz, 46 dBm, 7 dB NF, one 4x4 scalar panel, directional UE and geometric
steering. Faithfully reproduced ingredients are the element/coordinates, unit-norm
panel response and deterministic outdoor UMa LOS equations within their supported
bounds. The distance slices adapt those ingredients; they reproduce none of the
official network distributions or complete calibration metrics. Full channel,
stochastic calibration and blanket Release19 conformance are not claimed.

The [official release status](https://portal.3gpp.org/Releases?SubTB=825&tbid=375)
shows Release20 **Open**, planned end 2027-06-18, and Release19 Frozen. The
[38.901 version record](https://portal.3gpp.org/desktopmodules/Specifications/SpecificationDetails.aspx?specificationId=3173)
currently lists 19.5.0 uploaded 2026-09-24 and no Release20 edition. The
[official all-release CR list](https://portal.3gpp.org/ChangeRequests.aspx?q=1&specnumber=38.901)
shows 55 entries, none targeting Release20. Pertinent verification maintenance
is explicitly Release19: CR0030/R1-2507728 concerns 7–24 GHz calibration results;
CR0033/R1-2509526 updates ISAC calibration references/assumptions in 19.2.0;
CR0043/R1-2606860 corrects ZOD generation into 19.5.0. These concern other
frequencies, stochastic/ISAC channel behavior and verification, not this fixed
legacy UMa link. No Release20 replacement/calibration/test change applicable to
this slice was found in those official records. This is a dated, scoped absence
finding, not an assertion that Release20 has no verification work elsewhere.
No Release20 behavior is adopted, and no baseline upgrade is inferred from an
open release or a newer maintenance version.
