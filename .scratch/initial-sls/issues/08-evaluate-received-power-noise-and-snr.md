# 08: Evaluate received power, noise, and SNR

**What to build:** Submit a one-gNodeB/one-UE LOS scenario and inspect a complete audited link budget, including the effects of array configuration and beam steering.

**Blocked by:** [05: Evaluate normalized array beamforming](05-evaluate-normalized-array-beamforming.md), [07: Evaluate UMa LOS path loss](07-evaluate-uma-los-path-loss.md).

**Status:** completed and accepted by independent Kimi re-review. The mandatory
stored-getter finding is resolved; no mandatory Standards or Spec findings remain.
Parent authorized the feature commit; main integration and verification remain
with the coordinator.

Implementation and evidence: [ticket-08 report](../08-implementation-report.md)
and [accepted Kimi re-review](../08-kimi-accepted.txt).

- [x] Combine antenna response and propagation exactly once, using 46 dBm reference total conducted power and normalized beamforming.
- [x] Resolve and document compatible signal/noise bandwidth conventions, temperature, receiver noise figure, and supported radio parameter ranges before accepting reference results.
- [x] Report separate path loss, endpoint antenna/array gains, received signal power, noise power, and SNR with unambiguous units.
- [x] Support the configurable reference 20 MHz bandwidth, 30 kHz subcarrier spacing, 290 K temperature, and 7 dB UE noise figure without inventing a PDSCH allocation yet.
- [x] Do not label aggregate received power as RSRP or noise-only SNR as SINR; independently derived link budgets catch double counting and power/bandwidth conversion defects.
- [x] Equivalent core/API/CLI/TUI observations and the complete local pipeline pass.

Scientific milestone 2; only one deterministic direct path and no interference.

- [x] **Unit tests:** use independently calculated power/noise/SNR cases to catch double-counted array gain, conducted-power normalization errors, bandwidth mismatches, and unit-conversion defects.
- [x] **Integration tests:** submit complete link budgets through HTTP, verify consistent returned components and units, and show that changing configured power/noise/geometry reaches the intended core behavior.

- [x] **Smoke tests:** execute one tiny reference link-budget job and retrieve received power, noise, and SNR without substituting exhaustive scientific validation.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
