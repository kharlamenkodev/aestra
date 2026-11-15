# 07: Evaluate UMa LOS path loss

**What to build:** Submit one outdoor UMa LOS link geometry and inspect distance-dependent path loss through the core, API, CLI, and TUI job workflow.

**Blocked by:** [03: Evaluate a single antenna element as a job](03-evaluate-single-element-antenna-response.md).

**Status:** completed and accepted by independent Kimi re-review; parent authorized the feature commit. Main integration and verification remain the parent's responsibility.

Evidence and acceptance mapping: [implementation report](../07-implementation-report.md).
Independent evidence: [initial review](../07-kimi-review.txt) and
[accepted re-review](../07-kimi-accepted.txt).

One independent Kimi reviewer executed Standards and Spec directly as two
sequential passes in each review round. The initial Low diagnostic finding in two
tests is resolved; no mandatory findings remain. The re-review reran 70 targeted
tests and inspected complete local CI artifacts, without rerunning full CI itself.
Optional design observations remain documented in the report. The implementation
agent must run the complete local gate after finalization before committing.

- [x] Pin the Release 19 UMa LOS equations, applicability ranges, effective-height/breakpoint assumptions, and independent acceptance references before implementation.
- [x] Use explicit horizontal/3D geometry and carrier-frequency units; support the agreed reference heights, 3.5 GHz carrier, and 35 m to 1 km distance interval.
- [x] Keep the result deterministic: no shadow fading, stochastic LOS selection, NLOS, penetration, or clustered multipath.
- [x] Results retain resolved inputs and document propagation attenuation separately from antenna gain; invalid or unsupported scenarios return structured errors.
- [x] Independent cases exercise both applicable sides of the breakpoint and model boundaries; numerical/API/process checks and the complete local pipeline pass.

Scientific milestone 2; can proceed independently of orientation/array/sweep work after the first numerical job exists.

- [x] **Unit tests:** check UMa LOS attenuation on both applicable sides of the breakpoint, geometry/frequency validity boundaries, and explicit unsupported-condition rejection against independent reference values.
- [x] **Integration tests:** submit valid and invalid LOS scenarios, verify structured job outcomes, and confirm reported path loss and provenance match the standalone propagation contract.

- [x] **Smoke tests:** execute one supported LOS path-loss job and verify that the real client/server returns a finite, unit-defined observation.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
