# Map: PHY layer in the UE/gNodeB stack (PDSCH only)

## Destination

A design decision for adding a **protocol-stack abstraction** to the UE and gNodeB units whose first
(and only) layer is a **PHY layer** that supports **PDSCH only**. When a transport block arrives at
the UE PHY, a **miss-detection (BLER) decision** based on BLER-vs-SNR determines whether the packet
is received. The map ends when the curve source, the stack/PHY seam, the outcome model, and the
first MCS/TBS scope are all decided — a spec to hand to `/to-spec`, not the build itself.

## Notes

- Domain: single-context SLS (`GLOSSARY.md` + `docs/adr/`). Keep the numerical engine independent of
  server/client details.
- Skills per session: `research` (curve facts), `grilling` + `domain-modeling` (product decisions).
- Standing preferences: Rust runtime only; Python/Sionna only at offline curve-generation time;
  pinned versions + provenance for every imported reference; license allowlist is
  `MIT`/`Apache-2.0`/`Unicode-3.0` (so 5G-LENA/ns-3 GPLv2 is out); the current milestone guarantees
  deterministic ticks — any stochasticity is a deliberate, recorded decision.
- The PDSCH abstraction is already declared _deferred_ in the initial spec; this effort re-scopes it.

## Decisions so far

- [BLER/SNR curve source](issues/01-bler-snr-source.md): no standardized 3GPP BLER table exists;
  generate AWGN BLER-vs-SNR offline with pinned Sionna (Apache-2.0), imported as versioned curve
  data with provenance; 5G-LENA GPLv2 excluded by license.

## Not yet specified

- How the PHY verdict appears in the scenario/config format and in the result columns (per-tick
  pass/fail, BLER, goodput) — downstream of the stack seam and outcome model, so not yet ticketable.
- Where the versioned curve data file lives and how it is resolved/served to the core — follows the
  stack seam and MCS/TBS scope decisions.

## Out of scope

- PUSCH/uplink, other physical channels, and any layer above PHY (MAC/RLC/PDCP, HARQ, scheduling,
  adaptive MCS, CSI feedback).
- Multi-cell interference/SINR, stochastic fading/channel, MIMO layers > 1, beam search.
- Runtime Python/Sionna or waveform-level simulation.
