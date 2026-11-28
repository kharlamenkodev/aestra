# 01: Where do the PDSCH BLER-vs-SNR tables come from?

**Type:** research

**Status:** resolved

**Blocked by:** None

**Parent:** [PHY layer map](../map.md)

## Question

With no in-house link-level simulator, where can the simulator obtain BLER-vs-SNR tables for PDSCH
reception at the UE, and are any based on the implemented 3GPP radio channel model?

## Answer

See [research.md](../research.md) for full citations. Summary:

- **3GPP publishes no BLER table.** TS 38.214 §5.1.3.1 defines the MCS tables (modulation order,
  target code rate, spectral efficiency); TS 38.212 §5.2.2 defines LDPC coding/segmentation. BLER is
  an implementation property, so only a link-level simulator (LLS) produces it.
- **System-level practice** is PHY abstraction (L2S): pre-computed **AWGN BLER-vs-SNR** lookup tables
  (indexed by MCS and block size) plus an effective-SINR mapping. Confirmed by 5G-LENA
  `NrEesmErrorModel`, InterDigital ICC 2020 (arXiv:2001.10309), and Sionna's PHY abstraction.
- **License decides the source.** Repo allowlist is MIT/Apache-2.0/Unicode-3.0. 5G-LENA/ns-3 is
  GPLv2 (excluded). Sionna is Apache-2.0 and can *generate* the curves.

**Decision:** generate AWGN BLER-vs-SNR curves **offline with a pinned Sionna release**, import as
versioned JSON/CSV with provenance under `docs/science/reference/`, Python only at generation time.
No effective-SINR aggregation for the first layer: the deterministic single-path LOS link means
effective SNR = the existing link-budget SNR.
