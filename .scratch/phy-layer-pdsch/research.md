# Research: BLER-vs-SNR tables for PDSCH reception

Question posed: _"I don't have any link-level simulator and I don't know from where I can take
BLER vs SNR tables for PDSCH reception on the UE. Maybe some tables based on the implemented 3GPP
radio channel model exist?"_

Findings are pinned to primary sources consulted 2026-11-26. This note feeds the design
recommendation; it does not itself authorize implementation.

## Headline answer

There is **no standardized "3GPP BLER-vs-SNR table"**. 3GPP specifies _what_ each MCS is
(modulation order, target code rate, spectral efficiency — TS 38.214 §5.1.3.1) and _how_ the
transport block is coded and segmented (TS 38.212 §5.2.2 LDPC base graphs and code-block
segmentation), but it does **not** specify a block-error-rate (BLER) curve. BLER-vs-SNR is a
property of the _receiver implementation_ (decoder algorithm, equalizer, channel, transport-block
size), so it can only be produced by a **link-level simulator (LLS)**. System-level simulators do
not ship a spec BLER table; they ship a **PHY abstraction (link-to-system, L2S) model**: a set of
pre-computed **AWGN BLER-vs-SNR lookup tables**, generated once by a link-level simulator, plus a
mapping from the simulated link SINR to an "effective AWGN-equivalent SNR" that indexes those
tables.

## Primary sources

### 1. The 3GPP MCS tables (defines the MCS, not the curve)

- [TS 38.214 V19.2.0 (Release 19), §5.1.3.1](https://www.etsi.org/deliver/etsi_ts/138200_138299/138214/19.02.00_60/ts_138214v190200p.pdf)
  defines the PDSCH MCS tables 5.1.3.1-1 (Table 1, up to 64-QAM), 5.1.3.1-2 (Table 2, up to
  256-QAM) and 5.1.3.1-3 (Table 3, low-spectral-efficiency 64-QAM). Each row is `MCS index →
  modulation order Qm, target code rate R×[1024], spectral efficiency`. This is the _only_ PDSCH
  "MCS table" 3GPP publishes — it has no BLER column.
- [TS 38.212 §5.2.2](https://www.etsi.org/deliver/etsi_ts/138200_138299/138212/19.04.00_60/ts_138212v190400p.pdf)
  defines LDPC base graph selection (BG1/BG2) and transport-block code-block segmentation. BLER
  depends on these (code-block length), which is why any real BLER table is indexed by block size,
  not just MCS.

### 2. How system-level simulators actually obtain BLER tables

- **5G-LENA (ns-3 NR module)** — [`ns3::NrEesmErrorModel`](https://cttc-lena.gitlab.io/nr/html/classns3_1_1_nr_eesm_error_model.html)
  states verbatim: _"The BLER-SINR curves are obtained from a link level simulator (from ID) that
  uses LDPC coding and said MCSs."_ ("ID" = InterDigital.) It uses the EESM effective-SINR
  mapping; its table type is `SimulatedBlerFromSINR = vector<vector<map<uint32_t, (SINR vector,
  BLER vector)>>>` — keyed by MCS table, then MCS index, then **block size**. This is the canonical
  shape of a PDSCH BLER lookup table.
- **InterDigital, "New Radio Physical Layer Abstraction for System-Level Simulations of 5G
  Networks", IEEE ICC 2020** ([arXiv:2001.10309](https://arxiv.org/abs/2001.10309)): _"we used an
  NR-compliant link-level simulator to calibrate the EESM method as well as to obtain SINR-block
  error rate (BLER) lookup tables for various NR configurations."_ Public code, integrated into
  ns-3. Confirms the standard L2S workflow: EESM + AWGN BLER LUTs.
- **Sionna** ([PHY Abstraction tutorial, v2.2.0](https://nvlabs.github.io/sionna/sys/tutorials/notebooks/PHY_Abstraction.html)):
  abstracts PHY by _"aggregating the per-stream SINR values into a single, AWGN-equivalent
  effective SINR value"_ and _"mapping the effective SINR value to a transport block error rate
  (TBLER) using pre-computed look-up tables from the forward error correction (FEC) module of
  Sionna PHY."_ Sionna ships the 5G LDPC codec
  (`LDPC5GEncoder`/`LDPC5GDecoder`) used to _generate_ those curves, so it is both an LLS and a
  PHY-abstraction source.

### 3. A published dataset (independent cross-check, not redistributable data)

- Méndez-Monsanto et al., **"BLER-SNR Curves for 5G NR MCS under AWGN Channel with Optimum
  Quantization"**, IEEE VTC2024-Fall,
  [DOI 10.1109/VTC2024-Fall63153.2024.10757540](https://doi.org/10.1109/VTC2024-Fall63153.2024.10757540):
  _"a comprehensive set of BLER vs SNR curves under AWGN channel conditions for 5G NR MCS belonging
  to the 3GPP 5G NR TS 38.214 standard, with LDPC coded scenario according to TS 38.212"_ —
  explicitly intended _"as lookup tables for the physical layer (PHY) abstraction in link-level
  simulators."_ IEEE-paywalled; useful as an independent numerical cross-check, not as an importable
  data file.

## License constraints (decides the source)

This repo's dependency license allowlist is `MIT`, `Apache-2.0`, `Unicode-3.0`
([`deny.toml`](../../deny.toml)). The spec already warns: _"Check license compatibility before
copying code or importing redistribution-sensitive data."_

| Source               | License                                                                              | Verdict                                                                         |
| -------------------- | ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------- |
| 5G-LENA / ns-3       | GPLv2                                                                                | ❌ Copyleft; incompatible with allowlist (code _and_ its embedded BLER tables). |
| Sionna               | Apache-2.0 ([LICENSE](https://raw.githubusercontent.com/NVlabs/sionna/main/LICENSE)) | ✅ Compatible; can _generate_ curves, not just redistribute.                    |
| York VTC2024 dataset | IEEE paywalled                                                                       | ⚠️ Citation/cross-check only.                                                   |

## Recommendation (source + workflow)

Generate the AWGN BLER-vs-SNR curves **offline with a pinned Sionna release** (Apache-2.0), import
them as **versioned curve data** (JSON/CSV) with recorded provenance, following the existing
`docs/science/reference/<name>/` convention (Python only at generation time, never in the Rust
runtime or CI). This is exactly the path the initial spec already names for PDSCH: _"Use Sionna as
a candidate reference … for offline PHY-curve generation"_ and _"imported versioned curve data
rather than requiring Python runtime calls"_.

For the first PDSCH-only PHY layer the link is a deterministic single-path LOS with ideal channel
knowledge and no interference, so the per-RB/per-subcarrier "effective SINR" reduces to the
existing link-budget SNR and **no EESM/MIESM aggregation is needed** (the spec already says: _"Do
not assume effective-SNR aggregation is needed merely because an external library supports it"_).
The miss-detection decision is therefore a plain **TB-BLER lookup `(SNR, MCS, TBS) → BLER`**
followed by a pass/fail draw — see the open decisions in the map for how that draw is made
deterministic/reproducible.

## Remaining gaps this research did not settle

- Exact MCS-table subset and TBS/code-block granularity for the first generated curve set
  (product decision, not a fact).
- Whether the pass/fail draw is stochastic (PRNG + seed) or a deterministic threshold — the
  current milestone guarantees deterministic ticks, so this is a real architectural decision.
- Pinning the exact Sionna release and the independent cross-check procedure (follows the existing
  provenance pattern once the scope is chosen).
