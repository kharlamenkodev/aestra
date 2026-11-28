# 02: What is the stack abstraction and the PDSCH-only PHY seam?

**Type:** grilling

**Status:** claimed

**Blocked by:** 01

**Parent:** [PHY layer map](../map.md)

## Question

The UE and gNodeB units need a **stack abstraction** with a **PHY layer** as the first member,
supporting **PDSCH only**. What is the seam — where does the stack live, what does the PHY layer
consume and emit, and how does the existing link-budget SNR feed it?

## Recommendation (needs the human's confirmation)

- Put a `Stack` (per-node protocol stack) and a `PhyLayer` trait in **`sls-core`**, independent of
  server/client. The stack is a small immutable composition; the first concrete layer is a
  PDSCH-only PHY.
- **Inputs** to the PHY receive path: the existing link-budget **SNR** (per link, per tick), plus a
  transport-block description (**MCS**, **TBS**). **Output**: a pass/fail (delivered/errored)
  verdict, produced by looking up `BLER = curve(SNR, MCS, TBS)`.
- The BLER **curve repository** is a versioned, immutable data type + loader (provenance attached),
  fed by the offline Sionna-generated data; the server resolves/supplies it, the core stays data-agnostic
  except for the typed curve contract.
- gNodeB side is the transmit half (it *sends* the PDSCH transport block); the miss-detection decision
  belongs to the **UE receive** side only.

## Open sub-decisions the human must settle

- One `Stack`/`PhyLayer` trait for both node roles vs. separate TX/RX traits.
- Whether the stack is exposed in the scenario/config format now, or remains an internal
  engine-only abstraction for this first milestone.
