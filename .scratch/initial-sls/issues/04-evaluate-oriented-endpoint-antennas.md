# 04: Evaluate antennas in endpoint coordinates

**What to build:** Configure gNodeB and UE orientations and inspect the element response for a specified link direction in global coordinates through the existing job workflow.

**Blocked by:** [03: Evaluate a single antenna element as a job](03-evaluate-single-element-antenna-response.md).

**Status:** completed and accepted by independent Kimi re-review; all 18 local CI stages passed; parent integration pending.

- [x] Record right/left handedness, axes, angle units/ranges, azimuth/zenith or elevation mapping, endpoint orientation defaults, and the applicable reference conventions.
- [x] Both endpoints use the same configurable element/orientation behavior with matched single polarization; no automatic UE steering or cross-polarized propagation is implied.
- [x] Job inputs, structured results, CLI observations, and TUI tables expose enough geometry and units to interpret off-boresight cases.
- [x] Independent fixtures cover identity and nontrivial rotations, relevant angular boundaries, and convention consistency without deriving expected values from production transforms.
- [x] Invalid geometry fails at the public contract; all existing behavior and the complete local pipeline remain green.

Scientific milestone 1; no physical path attenuation yet.

- [x] **Unit tests:** validate endpoint coordinate/orientation behavior against independent nontrivial rotations and angular-boundary fixtures, not only round trips through production transformations.
- [x] **Integration tests:** submit distinct endpoint orientations and verify the resolved geometry and resulting observations remain consistent through the API and client result tables.

- [x] **Smoke tests:** retain one supported oriented-antenna observation through the real job workflow; comprehensive rotation/angle checks stay in unit/integration tests.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

Implementation checks above are backed by local evidence and accepted independent Kimi re-review.
See [the implementation report](../04-implementation-report.md) and
[the acceptance report](../04-kimi-accepted.txt). The parent authorized the feature commit;
integration and verification on main remain the parent's responsibility.
