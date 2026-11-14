# 06: Run validated antenna angular sweeps

**What to build:** Submit an angular sweep and inspect its deterministic per-point antenna results in the TUI or API, with a reproducible reference case for milestone 1.

**Blocked by:** [05: Evaluate normalized array beamforming](05-evaluate-normalized-array-beamforming.md).

**Status:** completed and accepted by independent Kimi review; parent authorized the feature commit. Main integration and verification remain with the parent.

Evidence: [implementation report](../06-implementation-report.md) and
[accepted Kimi review](../06-kimi-accepted.txt). One independent reviewer performed
two direct, sequential passes (Standards and Spec), with no confirmed findings;
these were not parallel reviewers. The reviewer independently re-executed targeted
and scientific checks, including exact Sionna fixture regeneration, but did not
rerun the complete eighteen-stage pipeline. The implementation agent runs that
full gate again after the final acceptance edits.

- [x] Specify and resolve the angular grid, endpoint orientation, fixed scenario values, and point ordering explicitly.
- [x] One submitted job evaluates the sweep through the existing antenna contracts and returns a table whose rows retain their geometry, units, and model versions.
- [x] The CLI wait/detach behavior and TUI result-table navigation work for multirow results without adding interactive plots or a parameter editor.
- [x] Reproduce a documented analytical or applicable official antenna reference and a pinned independent implementation comparison; record all adaptations and justified tolerances.
- [x] Repeat runs agree within the stated numerical contract, unsupported grids fail clearly, and the complete local pipeline passes.

Closes the initial antenna milestone for the implemented bounded scalar antenna,
endpoint orientation, normalized array and angular sweep scope. It supplies reusable
sweep behavior without claiming full-channel calibration, queue/cancellation,
restart persistence, export, path loss or PHY implementation.

- [x] **Unit tests:** cover angular-grid resolution, point ordering, invalid-grid rejection, and the scientific antenna responses sampled by the sweep.
- [x] **Integration tests:** execute a configured multirow sweep through HTTP, verify its terminal state and independent reference rows, and preserve ordering/units when clients inspect the result.

- [x] **Smoke tests:** complete a minimal angular sweep with a bounded row count and verify readable results without running the full calibration dataset.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
