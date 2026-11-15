# Independent scalar UMa LOS references

The [contract](../../uma-los-contract.md) fixed equations and tolerances before
implementation. `independent.json` contains 12 single-link observations derived
with Python decimal arithmetic at 70 digits, including unrounded decimal losses.
The core tests' literal expected constants were taken from the `primary` records;
they never call production code to generate expected values. No runtime Python,
TensorFlow, GPU or network is needed by tests.

Inputs cover 10/35/100/1000/5000 m, b−0.001/b/b+0.001 m at 3.5 GHz and
25/1.5 m heights, frequencies just inside both strict standard endpoints,
a near-13 m UT and an alternative supported UT. The primary breakpoint is
560 m. The 35 m loss is 74.62859463890854 dB; the 1 km loss is
109.411894774695 dB. Geometry and unit conversion checks are separate public-core
contracts, and HTTP/core equality is separate from independent numerical acceptance.
The decimal route uses squared-distance logarithms rather than the production
hypot/log10 route. Its 70-digit precision makes fixture rounding negligible relative
to the preselected 1e-9 dB tolerance.

## Executed open-source cross-check

Sionna **1.2.1**, commit
[`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`](https://github.com/NVlabs/sionna/tree/20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4),
Apache-2.0, CPython 3.11.15, TensorFlow 2.19.1, NumPy 1.26.4, CPU.
Reused the executed ticket-06 environment `/tmp/sls06-reference`;
[all package versions and licenses](../sweep/README.md) and
[frozen requirements](../sweep/environment.txt) remain pinned there.
No upstream implementation source is copied or redistributed here.

Installed files were verified against raw files at the pinned source commit:

| File                     | SHA-256                                                            |
| ------------------------ | ------------------------------------------------------------------ |
| uma_scenario.py          | `ef1efa781109680a61652f0d181afb5ea48b48f0c6c3032b92308e056357e33d` |
| system_level_scenario.py | `4f033b51d28cd360809fe2325e78a5e962cbb6707747f44ddd7c7168330f6f5d` |

The adapter executes actual `UMaScenario.set_topology` and basic LOS equations,
with LOS forced, outdoor state and shadow fading disabled, double precision.
Random environment draws in this external implementation have no effect in the
selected UT domain: the effective height is deterministically 1 m. No shadow
realization is sampled into these basic attenuation observations.

A source defect in 1.2.1 makes `distance_3d` return `_distance_2d` in
`system_level_scenario.py`. The original `sionna_1_2_1` observations are retained;
they differ by up to 8.95855496549484 dB from the correct 3D model and are **not**
a compatible acceptance oracle. A clearly labelled `SpatialUmaScenario` adapter
overrides only that external observation with the Euclidean endpoint norm.
Its inherited LOS equations are unchanged. `sionna_spatial_adapter` agrees with
the independent `exact_si` decimal calculation within 1.4210854715202004e-14 dB
across all 12 cases. This is adapted equation overlap, not unmodified Sionna
whole-channel agreement.

Sionna uses exact SI c=299792458 m/s, giving b=560.3876799328955 m at the
reference frequency/heights. Its `<` branch selection differs at equality, where
the equations agree algebraically. The Rust model follows the table's rounded
c and inclusive first branch. Do not apply the 1e-9 dB tolerance to mismatched
constants: at 1 km the different speed conventions change loss by about
0.005400428668 dB. Both decimal conventions are retained to expose this difference.
No stochastic high-UT environment behavior from Sionna is adopted.

Reproduce offline after installing the pinned environment:

```sh
CUDA_VISIBLE_DEVICES=-1 TF_CPP_MIN_LOG_LEVEL=3 TF_ENABLE_ONEDNN_OPTS=0 OMP_NUM_THREADS=1 /tmp/sls06-reference/bin/python docs/science/reference/uma-los/generate.py /tmp/sls07-reference.json
```

The project-authored adapter and derived numeric observations are local reference
support, outside Rust runtime dependencies. They are not official clause 7.8
statistical or full-channel calibration cases. No full Release 19 conformance or
latest-baseline claim follows from this check.
