# Independent aggregate budgets

Frozen before production budget equations: `independent.json`, twenty named cases,
70-digit arithmetic, `generate.py` executed with CPython 3.12 and mpmath 1.3.0.
The generator imports no project runtime and calls no Rust/API implementation.
Its original analytic route uses rotation matrices, a separable Dirichlet array
factor (rather than production summation), decimal UMa attenuation and exact SI
Boltzmann arithmetic. Element/orientation/array and UMa versions are the accepted
contracts; the previous executed pinned Sionna 1.2.1 evidence supports their
overlapping ingredients. No new Sionna execution is claimed for these budgets.

Optional reproduction outside normal Rust tests:

```sh
python3 -m venv /tmp/sls-budget-reference
/tmp/sls-budget-reference/bin/pip install mpmath==1.3.0
/tmp/sls-budget-reference/bin/python docs/science/reference/link-budget/generate.py /tmp/budgets.json
cmp docs/science/reference/link-budget/independent.json /tmp/budgets.json
```

mpmath is BSD-3-Clause; Python standard-library decimal is PSF licensed. No third
party implementation is copied or vendored. Rust runtime/tests are offline and
consume only versioned strings rounded to binary64. Expected powers use watts,
dBm relative to 1 mW, and SNR uses a power ratio. JSON numeric inputs are evaluated
as their actual binary64 representations; expectations retain 70 significant digits
as strings, including integer-valued capped gains. The generator owns its private
precision context. Reproduction was checked byte for byte after generation.

The [budget contract](../../link-budget-contract.md) gives primary references,
support envelope, receiver assumptions and fixed tolerance rationale. Core tests
check every reference budget's signal and SNR, all reference components separately,
noise variations, watt conversions, fixed conducted-power array scaling, steering,
pattern rotation, UE effects, and both breakpoint branches. Absolute budget/gain
agreement is 1e-8 dB, array power 1e-9 absolute, watt power 1e-12 relative.
HTTP equality and client round trips are additional integration checks, never
substitutes for the independent oracle.

Separate adversarial public-boundary fixtures exercise finite support violations
and actual binary64 cancellation: a 2x2 gNodeB steered globally toward (90,-90)
with a +x horizontal 10 m separation and heights 25/1.5 m returns an exact numeric
zero; at 35 m a residual below accepted factor resolution is explicitly rejected.
A resolved near-null at (90,-89) remains positive without a gain floor. These
rejections do not change the prior antenna-only contract or snap its coefficients.
The 1e-22 array-power resolution threshold squares its accepted 1e-11 absolute
factor accuracy; rejection avoids asserting logarithmic accuracy at an unresolved
analytic null. Overflow/underflow defenses return causal errors, never invalid JSON.

These are adapted deterministic single-link ingredient fixtures, not an official
TR 38.901 clause 7.8 full calibration dataset. No random topology, multipath,
polarization matrix, interference or allocation/conformance claim is made.

The core report-contract regression also evaluates the independent reference into
a caller-owned SNR-margin string at a 10 dB requirement: `SNR margin 50.117595263 dB`.
This checks representation through the public evaluation boundary after removal of
the stored-result getter API. It changes no scientific expected values, generator,
tolerances or HTTP/CLI/TUI output schema.
