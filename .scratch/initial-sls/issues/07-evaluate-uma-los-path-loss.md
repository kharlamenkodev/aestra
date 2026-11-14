# 07: Evaluate UMa LOS path loss

**What to build:** Submit one outdoor UMa LOS link geometry and inspect distance-dependent path loss through the core, API, CLI, and TUI job workflow.

**Blocked by:** [03: Evaluate a single antenna element as a job](03-evaluate-single-element-antenna-response.md).

**Status:** ready-for-agent

- [ ] Pin the Release 19 UMa LOS equations, applicability ranges, effective-height/breakpoint assumptions, and independent acceptance references before implementation.
- [ ] Use explicit horizontal/3D geometry and carrier-frequency units; support the agreed reference heights, 3.5 GHz carrier, and 35 m to 1 km distance interval.
- [ ] Keep the result deterministic: no shadow fading, stochastic LOS selection, NLOS, penetration, or clustered multipath.
- [ ] Results retain resolved inputs and document propagation attenuation separately from antenna gain; invalid or unsupported scenarios return structured errors.
- [ ] Independent cases exercise both applicable sides of the breakpoint and model boundaries; numerical/API/process checks and the complete local pipeline pass.

Scientific milestone 2; can proceed independently of orientation/array/sweep work after the first numerical job exists.

- [ ] **Unit tests:** check UMa LOS attenuation on both applicable sides of the breakpoint, geometry/frequency validity boundaries, and explicit unsupported-condition rejection against independent reference values.
- [ ] **Integration tests:** submit valid and invalid LOS scenarios, verify structured job outcomes, and confirm reported path loss and provenance match the standalone propagation contract.

- [ ] **Smoke tests:** execute one supported LOS path-loss job and verify that the real client/server returns a finite, unit-defined observation.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
