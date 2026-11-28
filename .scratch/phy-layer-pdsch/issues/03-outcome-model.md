# 03: Is the packet outcome stochastic or deterministic?

**Type:** grilling

**Status:** claimed

**Blocked by:** 01

**Parent:** [PHY layer map](../map.md)

## Question

The BLER lookup yields a *probability* of miss-detection. "Deciding whether data is successfully
received or not" from a rate implies drawing an outcome. The current milestone guarantees
**deterministic ticks** (identical inputs → identical ticks, no seed or fading). How is the
pass/fail decision made, and how does reproducibility survive?

## Recommendation (needs the human's confirmation)

- Draw the verdict stochastically: `fail if u < BLER(SNR, MCS, TBS)` for a uniform `u ∈ [0,1)` from an
  explicit, seeded **PRNG** owned by the PHY layer.
- Preserve reproducibility by recording the **seed** in the job's resolved configuration and
  provenance, so a re-run reproduces the same packet outcomes. This *narrows* the existing
  determinism guarantee (now "deterministic given a seed") rather than silently breaking it.
- Do **not** use a fixed BLER threshold (e.g. `BLER ≥ 0.1 → fail`); a rate is a probability, and a
  threshold would misrepresent it as a hard SNR cutoff.

## Open sub-decisions the human must settle

- Whether a seeded PRNG is acceptable at all (vs. deferring stochasticity and reporting a
  deterministic expected-BLER/expected-goodput column instead).
- PRNG choice and whether the seed is user-authored or engine-assigned per run.
