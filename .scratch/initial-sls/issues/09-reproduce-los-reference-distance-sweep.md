# 09: Reproduce the LOS reference distance sweep

**What to build:** Run the configured 35 m to 1 km reference sweep and compare its link-budget table against independently reproducible scientific references.

**Blocked by:** [06: Run validated antenna angular sweeps](06-run-validated-antenna-angular-sweeps.md), [08: Evaluate received power, noise, and SNR](08-evaluate-received-power-noise-and-snr.md).

**Status:** ready-for-agent

- [ ] Resolve the distance grid, positions, steering at each elevation, antenna defaults, and all propagation/noise conventions explicitly.
- [ ] The same submitted sweep can be followed and inspected through CLI/API/TUI, with stable row ordering and complete per-point metadata.
- [ ] Compare against independent equation checks and pinned reference-tool fixtures; publish measured errors, chosen metrics, justified tolerances, and the exact specification versions.
- [ ] Identify relevant official calibration cases and any useful Release 20 verification material; distinguish faithful reference cases from single-link adaptations and reject a claim of full stochastic-channel calibration.
- [ ] Support independent one-link geometry samples when needed for a validation distribution without introducing fading randomness into the model.
- [ ] Reference acceptance and the complete local pipeline pass.

Closes the initial LOS/link-budget milestone.

- [ ] **Unit tests:** cover distance-grid and per-point geometry/steering boundary behavior; reuse existing numerical-contract tests rather than inventing a second production-derived reference.
- [ ] **Integration tests:** run the reference distance sweep as a job and compare its rows, measured errors, and provenance with pinned independent datasets, including declared calibration adaptations.

- [ ] **Smoke tests:** keep the reference-distance workflow to a tiny supported sample; full distance/reference acceptance remains in the numerical/integration suites.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
