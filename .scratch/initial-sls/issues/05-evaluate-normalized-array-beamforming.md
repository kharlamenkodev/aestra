# 05: Evaluate normalized array beamforming

**What to build:** Configure rectangular arrays and known endpoint positions, then inspect the directional array response and direct-path phase for an ideally steered one-layer link.

**Blocked by:** [04: Evaluate antennas in endpoint coordinates](04-evaluate-oriented-endpoint-antennas.md).

**Status:** ready-for-agent

- [ ] Support array dimensions, carrier-dependent element spacing, orientation, and matched single polarization at both endpoints, including the 4-by-4 gNodeB and single-element UE reference.
- [ ] Use explicit direct-path phase and steering conventions; normalization preserves total conducted transmit power when element count changes.
- [ ] Expose interpretable array/element gain and phase observations through the public core contract, submitted API jobs, CLI results, and TUI tables.
- [ ] Independent checks cover the single-element limit, coherent array scaling at fixed total power, off-boresight steering, and controlled phase differences.
- [ ] Pin compatible external-reference versions and document phase-equivalent comparisons; the complete local pipeline passes.

Scientific milestone 1; clustered multipath and multiple layers remain out of scope.

- [ ] **Unit tests:** cover the single-element limit, coherent array response, fixed-total-power normalization, off-boresight steering, and known direct-path phase differences using independent expectations.
- [ ] **Integration tests:** submit different array configurations through the job API and verify that resolved dimensions/spacing/steering and returned gains/phases agree with the public core contract.

- [ ] **Smoke tests:** run one tiny supported array observation through the real client/server path and verify that a usable array response is returned.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
