# 14: Report PDSCH allocation and transport-block size

**What to build:** Submit a supported configured MCS/allocation and inspect the resolved PDSCH resource accounting and transport-block size as a job result.

**Blocked by:** [03: Evaluate a single antenna element as a job](03-evaluate-single-element-antenna-response.md), [13: Pin a PDSCH operating-point and reference contract](13-pin-pdsch-reference-contract.md).

**Status:** ready-for-agent

- [ ] Implement only the supported MCS/allocation contract settled by ticket 13, with one layer and the agreed resource/overhead/time accounting.
- [ ] Compute and expose the necessary transport-block sizing and segmentation observations without claiming a BLER result before its mapping exists.
- [ ] Core behavior is usable without the server, while CLI/API inputs and TUI result tables expose the same versioned, unit-defined observations.
- [ ] Reject unsupported combinations and compare against the independent operating-point and boundary references established in ticket 13.
- [ ] The complete local pipeline passes.

PDSCH runtime slice; block-size accounting can be implemented independently of the finished LOS sweep.

- [ ] **Unit tests:** compare supported resource accounting, transport-block sizing, and segmentation boundaries with the independent operating-point examples fixed by ticket 13.
- [ ] **Integration tests:** submit supported and unsupported MCS/allocation combinations through HTTP, verify structured failures, and check that client-visible accounting/provenance matches the public core result.

- [ ] **Smoke tests:** submit one supported PDSCH allocation and retrieve interpretable block-size/resource observations.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
