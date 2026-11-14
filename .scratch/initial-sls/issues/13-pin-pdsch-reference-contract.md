# 13: Pin a PDSCH operating-point and reference contract

**What to build:** Produce the bounded, reviewable receiver/allocation/curve contract and independent reference evidence required before implementing PHY abstraction.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [ ] Use primary Release 19 physical-layer references with exact versions/clauses; assess relevant Release 20 verification additions explicitly rather than silently changing the baseline.
- [ ] Resolve ideal receiver/equalizer assumptions, supported MCS table and bounded MCS/allocation set, overhead/transport-block sizing/segmentation, curve coverage, interpolation/out-of-range behavior, and goodput time basis.
- [ ] Produce a reproducible reference example for one selected operating point and identify the independent BLER data/generation method with channel, decoder, sample-size, and uncertainty assumptions.
- [ ] Record license/redistribution conditions, reference-tool version, units, numerical/error acceptance criteria, and unsupported cases. Keep generation tools outside the Rust runtime.
- [ ] Record agreement on the previously deferred choices; downstream runtime tickets must not invent missing defaults.
- [ ] Review the reference artifact against the agreed one-layer, full-buffer, no-HARQ scope and run the applicable documentation/reference checks.

Required scientific decision/reference gate, not a horizontal runtime layer. It can begin independently of runtime work.

- [ ] **Reference validation:** independently reproduce the selected published accounting/curve example, record measured agreement and uncertainty, and verify the exact supported assumptions. This is a research/decision gate; runtime unit/integration acceptance is explicitly assigned to tickets 14–16 rather than replaced by placeholder tests.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
