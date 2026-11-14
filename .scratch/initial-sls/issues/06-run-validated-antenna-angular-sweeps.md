# 06: Run validated antenna angular sweeps

**What to build:** Submit an angular sweep and inspect its deterministic per-point antenna results in the TUI or API, with a reproducible reference case for milestone 1.

**Blocked by:** [05: Evaluate normalized array beamforming](05-evaluate-normalized-array-beamforming.md).

**Status:** ready-for-agent

- [ ] Specify and resolve the angular grid, endpoint orientation, fixed scenario values, and point ordering explicitly.
- [ ] One submitted job evaluates the sweep through the existing antenna contracts and returns a table whose rows retain their geometry, units, and model versions.
- [ ] The CLI wait/detach behavior and TUI result-table navigation work for multirow results without adding interactive plots or a parameter editor.
- [ ] Reproduce a documented analytical or applicable official antenna reference and a pinned independent implementation comparison; record all adaptations and justified tolerances.
- [ ] Repeat runs agree within the stated numerical contract, unsupported grids fail clearly, and the complete local pipeline passes.

Closes the initial antenna milestone and supplies reusable sweep behavior.

- [ ] **Unit tests:** cover angular-grid resolution, point ordering, invalid-grid rejection, and the scientific antenna responses sampled by the sweep.
- [ ] **Integration tests:** execute a configured multirow sweep through HTTP, verify its terminal state and independent reference rows, and preserve ordering/units when clients inspect the result.

- [ ] **Smoke tests:** complete a minimal angular sweep with a bounded row count and verify readable results without running the full calibration dataset.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
