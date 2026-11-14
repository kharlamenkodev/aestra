# 15: Predict PDSCH BLER and expected goodput

**What to build:** Evaluate one supported PDSCH link using the LOS link quality and configured allocation, and inspect transport-block BLER and expected goodput.

**Blocked by:** [08: Evaluate received power, noise, and SNR](08-evaluate-received-power-noise-and-snr.md), [14: Report PDSCH allocation and transport-block size](14-report-pdsch-allocation-and-block-size.md).

**Status:** ready-for-agent

- [ ] Import/reference versioned offline curves with the exact receiver, decoder, channel, MCS, block-size, and interpolation assumptions approved by ticket 13.
- [ ] Map the supported link quality and segmentation to transport-block BLER and expected delivered payload per agreed time basis, with ideal channel knowledge and full-buffer traffic.
- [ ] Do not introduce HARQ, adaptive MCS, scheduling, extra layers, or unjustified effective-SNR aggregation.
- [ ] Unsupported or out-of-coverage operating points follow the recorded error policy rather than silently clamping to a convenient boundary curve.
- [ ] Core/API/CLI/TUI results agree with independent reference examples and error limits; all report fields retain their units/provenance.
- [ ] The complete local pipeline passes.

PDSCH runtime slice; receiver and curve choices are inherited rather than reopened implicitly.

- [ ] **Unit tests:** check supported curve lookup/interpolation boundaries, out-of-range policy, block-error mapping, and expected-goodput calculations against independently fixed reference cases.
- [ ] **Integration tests:** combine configured link quality and PDSCH allocation through submitted jobs, verify the selected curve/receiver provenance and numerical results, and ensure unsupported cases cannot silently succeed.

- [ ] **Smoke tests:** evaluate one tiny supported PDSCH link and retrieve finite, correctly named BLER/goodput results through the real workflow.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
