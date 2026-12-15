# PDSCH AWGN BLER-vs-SNR curves

Versioned, offline-generated BLER curves for the PDSCH physical channel, keyed by
(channel, SNR, MCS, TBS). The committed `bler-curves.json` is the curve data that the
runtime `BlerCurveRepository` loads; the top-level `provenance` object in that file is the
authority for the generator version, Sionna version, MCS table, coding, channel model,
receiver assumptions, MCS/TBS support, SNR grid, Monte Carlo budget, seed, and tolerance.
`spot-checks.json` is the committed report of the structural and independent analytic
cross-checks in `validate.py`.

## Source and assumptions

- Generator: `generate.py`, pinned to Sionna 2.2.0 (Apache-2.0) on its torch backend,
  CPython 3.12.3, torch 2.15.0. Sionna performs the 5G NR LDPC encoding, rate matching,
  QAM mapping, APP demapping, and hard-decision belief-propagation decoding; the committed
  JSON is factual curve data, not vendored code, so the repository license allowlist is
  unaffected.
- MCS: TS 38.214 V19.2.0 Table 5.1.3.1-1 rows 3..28 (see `mcs_table.py`, all 29 rows
  verified against the pinned PDF). Rows 0..2 (target rates 120, 157, 193 x 1024) are below
  the 1/5 coderate floor of the pinned encoder, which implements no outer repetition
  coding, so they are not generated; a lookup against them must be rejected as out of
  range.
- Coding: TS 38.212 V19.4.0 LDPC base graphs with encoder-selected lifting, one codeword
  per transport block (no segmentation: every TBS plus its rate overhead fits a single
  code block), no HARQ, ideal channel knowledge.
- TBS set: {1024, 2048, 3072} bits. The set is capped at 3072 so the lowest-rate included
  MCS (3, rate 251/1024) still fits the base graph 2 information limit of 3840 bits;
  larger blocks at those rates are unsupported by the pinned encoder. Curves exist at
  exactly these sizes; no interpolation across block sizes is valid.
- SNR: Es/N0 in dB over unit-average-energy QAM symbols, noise variance 10^(-snr/10) per
  complex symbol, grid -10..30 dB in 1 dB steps. The link is single-path AWGN, so the
  effective SNR equals the link-budget SNR and no effective-SINR aggregation applies.
- Monte Carlo budget per point: seeded batches of 200 blocks, at least 200 blocks, stop
  after 50 block errors, at most 1000 blocks. Once a curve's ascending SNR sweep observes
  a zero-error point, later (higher-SNR) points use a 200-block tail budget, so tail
  resolution is 1/200 rather than 1/1000. Every (MCS, SNR, TBS) point uses its own
  deterministic seed derived from the recorded base seed, so the dataset is byte-for-byte
  reproducible in the pinned environment regardless of worker scheduling.
- Decoder: 20 belief-propagation iterations, hard output. Fewer iterations than a
  reference receiver shift the waterfall by a small fraction of a dB; the curves are a
  system-level error model, not a receiver conformance measurement.

## PUSCH load-time copy

No separate PUSCH Monte Carlo dataset is generated. CP-OFDM PUSCH (transform
precoding disabled) uses the same MCS table — TS 38.214 6.1.4.1 falls back to
Table 5.1.3.1-1, the PDSCH table — and the same TS 38.212 LDPC coding and QAM
constellations as PDSCH, so its AWGN BLER is numerically identical at every
(MCS, TBS, SNR). When the runtime parses the committed document
(`PdschCurves::repository()`), each PDSCH curve is emitted once under `Pdsch`
and once under `Pusch` with the identical `(SNR, BLER)` points: the copy is a
load-time duplication, not a new dataset. A PUSCH lookup therefore returns the
exact PDSCH values at every committed grid point and inherits the same
out-of-grid SNR, MCS, and TBS rejections. Because the underlying curve data and
the timeline's scientific identity are unchanged, the per-run provenance
continues to record only the committed PDSCH document (`channel: "PDSCH"`,
version `pdsch-bler-v1`). The equivalence is scoped to CP-OFDM (DFT-s-OFDM,
transform precoding, and π/2-BPSK are out of scope); PDCCH and PUCCH remain
polar control channels with no curve family and stay rejected as
`UnknownChannel`.

## Reproduction (optional, outside normal Rust tests)

```sh
python -m venv /tmp/sls-bler-reference
/tmp/sls-bler-reference/bin/pip install "sionna==2.2.0"
cp docs/science/reference/pdsch-bler/bler-curves.json /tmp/bler-curves.committed.json
/tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/generate.py
cmp /tmp/bler-curves.committed.json docs/science/reference/pdsch-bler/bler-curves.json
/tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/validate.py
```

Generation is CPU-bound Monte Carlo (26 MCS x 3 TBS x 41 SNR points) and takes hours on a
six-core machine; it is never run by tests or CI and adds no Python dependency to the Rust
build, runtime, or `mise.toml` tools. The environment used for the committed data:
CPython 3.12.3, sionna 2.2.0, sionna-rt 2.2.0, torch 2.15.0, numpy 2.5.5, scipy 1.18.1
(`pip freeze` of the generation venv minus CUDA wheel pins).

## Cross-checks

`validate.py` re-reads the committed curves and writes `spot-checks.json`:

- `monotonic_non_increasing`: BLER is non-increasing in SNR within a statistical slack
  (0.02 absolute plus 30% relative), because adjacent points are independent seeded
  estimates and small upward jitter is Monte Carlo noise, not a broken waterfall.
- `bler_within_unit_interval`: every estimate lies in [0, 1].
- `waterfall_ordered_by_mcs`: at fixed TBS the BLER=0.1 crossing SNR is non-decreasing in
  MCS index.
- `waterfall_ordered_by_tbs`: at fixed MCS the BLER=0.1 crossing SNR is non-increasing in
  TBS (larger blocks code closer to capacity), within a 0.5 dB tolerance because the TBS
  coding-gain ordering at these block sizes is smaller than the waterfall-position noise of
  the recorded Monte Carlo budget; the check guards against gross curve-family or block-size
  mix-ups, not sub-decibel effects.
- `shannon_lower_bound_holds`: every BLER=0.1 crossing sits at or above the AWGN capacity
  SNR `10*log10(2^(qm*rate) - 1)` minus a 1 dB margin; no code beats capacity.

The `subset` section records the crossing and capacity SNRs for one QPSK, one 16-QAM, and
one 64-QAM curve at TBS 2048 as an at-a-glance sanity table. These checks are structural
and analytic, not a conformance calibration; the independent acceptance of the lookup
against committed reference observations is described next.

## Independent reference observations

`reference-observations.json` is the committed independent acceptance data for the runtime
BLER lookup: 156 saturated anchor points, one per generated curve at each SNR grid
endpoint (−10 dB: BLER 1.0; +30 dB: BLER 0.0), with an absolute tolerance of 1e-6.
`reference.py` derives them analytically — AWGN capacity with the strong converse,
quantified by the Polyanskiy–Poor–Verdú finite-blocklength refinement and its Gaussian
Q-function upper bound — using only the Python standard library and the pinned
TS 38.214 Table 1 operating-point table (`mcs_table.py`). It imports no Sionna code,
model, or Monte Carlo and no production lookup equations, so agreement between the
committed Sionna curves and these anchors is evidence about the curve data and the
lookup, never a self-comparison.

At −10 dB every operating point transmits at least 0.3527 bits per channel use above
capacity (MCS 3, TBS 1024) and at +30 dB at least 4.4171 bits per channel use below it
(MCS 28, TBS 2048); the generator records these tightest margins and their Q-function
deviation upper bounds (10⁻¹⁵⁸ and 10⁻⁷⁵⁴) in the artifact's `certification` section and
refuses to write the file unless every point's bound sits at least two orders of
magnitude under the tolerance. No receiver implementation can deviate from these
anchors, so they pin the lookup's curve selection, axis, and grid boundaries across all
78 curves; the mid-waterfall points between them remain seeded Monte Carlo estimates
covered by the structural cross-checks above. The Rust acceptance test
`bler_lookup_matches_the_independent_reference` (in `crates/aestra-core/tests/phy.rs`)
drives the production `BlerCurveRepository` at every committed point.

Reproduction (standard library only, seconds):

```sh
python3 docs/science/reference/pdsch-bler/reference.py
git diff --exit-code docs/science/reference/pdsch-bler/reference-observations.json
```
