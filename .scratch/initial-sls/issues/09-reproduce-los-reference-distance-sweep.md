# 09: Reproduce the LOS reference distance sweep

**What to build:** Run the configured 35 m to 1 km reference sweep and compare its link-budget table against independently reproducible scientific references.

**Blocked by:** [06: Run validated antenna angular sweeps](06-run-validated-antenna-angular-sweeps.md), [08: Evaluate received power, noise, and SNR](08-evaluate-received-power-noise-and-snr.md).

**Latest integration status:** second main gate failed after accepted pooling; the new owned-storage/HTTP correction passed its plain 18-stage gate with 750 tests. Independent Kimi third follow-up accepted it (Standards 0 hard / Spec 0). The parent authorized the corrective commit and retains fresh main verification. Ticket10 remains held.

**Historical feature status:** scientific feature accepted and committed as `d87a387`; parent main integration failed its first plain coverage gate. The profiling-I/O correction passed all 18 plain CI stages and independent Kimi follow-up review (Standards 0 / Spec 0); the parent authorized its corrective commit and retains main verification. See the [timing handoff](../09-timing-followup.md).

- [x] Resolve the distance grid, positions, steering at each elevation, antenna defaults, and all propagation/noise conventions explicitly.
- [x] The same submitted sweep can be followed and inspected through CLI/API/TUI, with stable row ordering and complete per-point metadata.
- [x] Compare against independent equation checks and pinned reference-tool fixtures; publish measured errors, chosen metrics, justified tolerances, and the exact specification versions.
- [x] Identify relevant official calibration cases and any useful Release 20 verification material; distinguish faithful reference cases from single-link adaptations and reject a claim of full stochastic-channel calibration.
- [x] Support independent one-link geometry samples when needed for a validation distribution without introducing fading randomness into the model.
- [x] Reference acceptance and the complete local pipeline pass.

Closes the bounded deterministic LOS/link-budget milestone in this accepted worktree: the documented single-link slice and reference evidence only, without full stochastic-channel calibration or a default-timing reliability claim.

- [x] **Unit tests:** cover distance-grid and per-point geometry/steering boundary behavior; reuse existing numerical-contract tests rather than inventing a second production-derived reference.
- [x] **Integration tests:** run the reference distance sweep as a job and compare its rows, measured errors, and provenance with pinned independent datasets, including declared calibration adaptations.

- [x] **Smoke tests:** keep the reference-distance workflow to a tiny supported sample; full distance/reference acceptance remains in the numerical/integration suites.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

Implementation/evidence: [ticket09 report](../09-implementation-report.md),
[scientific contract](../../../docs/science/distance-contract.md),
[reference reproduction](../../../docs/science/reference/distance/README.md).
Accepted evidence: [Kimi re-review](../09-kimi-accepted.txt). The unresolved host timing limitation is retained in the implementation report and development guide.
