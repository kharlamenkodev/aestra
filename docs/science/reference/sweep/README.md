# Executed independent antenna comparison

Generated on 2026-11-15 with Sionna **1.2.1**, source commit
[`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`](https://github.com/NVlabs/sionna/tree/20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4),
Apache-2.0. TensorFlow 2.19.1 (Apache-2.0), NumPy 1.26.4 (BSD-3-Clause),
CPython 3.11.15, CPU execution.
The isolated environment is `/tmp/sls06-reference`; its complete installed package
versions are in [environment.txt](environment.txt). Both TensorFlow distribution
packages were installed; CUDA was disabled and no GPU is required. These are
optional offline generation dependencies, outside the Rust runtime/test gate.
No Sionna source code is copied into this repository. The project-authored
adapter, input definitions and generated numerical observations are versioned here.

Installed source hashes were checked against the raw files at that exact commit:

| Source                  | SHA-256                                                            |
| ----------------------- | ------------------------------------------------------------------ |
| antenna.py              | `2230e97b1ffde1af323ea868b8a31ed6099331d5ce89b19a4d088d11b3d6207b` |
| channel_coefficients.py | `68a1e48e3dffacd1adef2c22f0411cf9e51994102e58a59826ea8d33f5658585` |

Reproduce from the repository root, with network access only for environment setup:

```sh
UV_CACHE_DIR=/tmp/sls06-uv-cache uv venv --python 3.11.15 /tmp/sls06-reference
UV_CACHE_DIR=/tmp/sls06-uv-cache uv pip install --python /tmp/sls06-reference/bin/python -r docs/science/reference/sweep/environment.txt
CUDA_VISIBLE_DEVICES=-1 TF_CPP_MIN_LOG_LEVEL=3 TF_ENABLE_ONEDNN_OPTS=0 OMP_NUM_THREADS=1 /tmp/sls06-reference/bin/python docs/science/reference/sweep/generate.py docs/science/reference/sweep/inputs.json /tmp/sls06-regenerated.json
```

Generation itself is offline once the environment exists. Compare parsed JSON
with `sionna-1.2.1.json` (formatting may differ). No randomness is consumed.
The original installation used `uv pip install --python /tmp/sls06-reference/bin/python
sionna==1.2.1 tensorflow-cpu==2.19.1`; the frozen environment records all resolved
versions. Rust tests consume only the checked-in artifact and never invoke Python,
TensorFlow, GPU services or Internet.

## Overlap and adaptations

The adapter **executes** Sionna's `PanelArray`, `AntennaElement.field`,
`ChannelCoefficientsGenerator._gcs_to_lcs`, rotated endpoint positions and
`_step_11_array_offsets`. Underscored methods are an intentional version-pinned
offline reference seam, not a promised public Sionna API or a Rust test seam.
The local-angle scalar power is the squared norm of Sionna's polarization fields;
we do not compare its polarized channel matrix to the matched scalar Rust model.
NumPy contracts independently generated rotated panel positions with unit-norm
beam weights, covering coherent scaling and fixed/global steering. It imports no
Rust engine and does not transcribe the Rust pattern/rotation calculation.

Sionna's column-first, downward-row ordering is mapped to our upward-row,
columns-fastest order: Rust (r,c) maps to `(R-1-r)+c*R`. Panel centers coincide.
The spatial phase matrix comes directly from Sionna step 11, reordered on both
axes. Compare unit complex spatial phasors after removing Rust's center phase.
Sionna's LOS center-distance sign differs from the adopted official negative
distance phase, so neither whole-channel nor full-coefficient equivalence is
claimed. Rust center phase remains covered by prior independent analytic fixtures.
Canonical pole azimuth is explicitly zeroed for identity rotations; Sionna leaves
that singular coordinate undefined. No near-pole azimuth tolerance is relaxed.

The 29 directions cover horizontal pattern variation and rear attenuation,
half-wave beam nulls, vertical cuts including both poles, unequal panels under
compound endpoint orientations, geometric steering and fixed global steering.
All use exact SI lambda=0.5 m at 599584916 Hz, radius 100 m, zero origin, default
element parameters and half-wave spacing. `inputs.json` records every rotation,
panel dimension, steering selection and sampled direction. Each reference ray is
evaluated through the standalone public sweep contract as a singleton grid;
a separate complete three-row -90/0/90 degree sweep compares both endpoint
factors directly to the tool fixture. Grid/sweep/HTTP tests establish rectangular
ordering, analytical multirow responses and retention.
This separates scientific agreement from cross-boundary consistency.

## Observed comparison metrics

`mise exec -- cargo test -p aestra-core --test sweep -- --nocapture` executes all
reference comparisons. The maximum errors over the five cases are:

| Quantity                 | Maximum absolute difference   | Fixed acceptance |
| ------------------------ | ----------------------------- | ---------------- |
| Local angles             | 2.842170943040401e-14 degrees | 1e-10 degrees    |
| Element gain             | 1.0658141036401503e-14 dB     | 1e-9 dB          |
| Array factor component   | 1.6653345369377348e-15        | 1e-11            |
| Array power              | 4.440892098500626e-15 linear  | 1e-9 linear      |
| Spatial phasor component | 3.0253577421035516e-15        | 2e-7             |

The [contract](../../sweep-contract.md) fixed tolerances before numerical
implementation. All comparisons are absolute, including nulls; phases are
compared as phasors without principal-angle discontinuities. These are generated
reference data and measured overlapping-model agreement, not a 3GPP calibration
certificate or a statistical/full-channel comparison.

A second execution regenerated exactly equal parsed JSON for all five cases and
29 reference directions. The final public sweep reference suite passed 35 tests.
