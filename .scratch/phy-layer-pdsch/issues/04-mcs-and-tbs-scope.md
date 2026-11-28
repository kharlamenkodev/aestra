# 04: First MCS/TBS scope and curve granularity

**Type:** grilling

**Status:** claimed

**Blocked by:** 01

**Parent:** [PHY layer map](../map.md)

## Question

AWGN BLER curves are indexed by (MCS, transport-block/code-block size), and generating them offline
costs link-level time. Which MCS rows and block sizes does the first generated curve set cover, and
what is the allocation/TBS model?

## Recommendation (needs the human's confirmation)

- Start with **TS 38.214 Table 5.1.3.1-1 (Table 1)** only — QPSK/16-QAM/64-QAM — single spatial
  layer, full-buffer, ideal channel knowledge. Defer Table 2 (256-QAM) and Table 3.
- Fix a **small set of transport-block sizes** (or one default TBS per MCS) rather than full
  code-block segmentation; generate curves at exactly that granularity so no interpolation crosses
  block sizes. Record supported ranges; reject out-of-range inputs (no silent extrapolation).
- Allocation/overhead accounting stays minimal for the first layer: report the configured MCS/TBS
  and goodput (payload × (1 − BLER)) on the accepted time basis; do not model DMRS/RE overhead or
  RB-level allocation yet.

## Open sub-decisions the human must settle

- The exact TBS list and whether BLER is per-TB or per-code-block.
- Whether goodput is an output column of this milestone or deferred.
