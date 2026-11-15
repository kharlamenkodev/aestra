# 16: Reproduce and export a PDSCH reference sweep

**Future discussion outline:** Run the supported PDSCH reference sweep, inspect it in the TUI, reopen its saved result, and export it for comparison with the independent reference.

**Blocked by:** [09: Reproduce the LOS reference distance sweep](09-reproduce-los-reference-distance-sweep.md), [11: Reopen persisted project runs](11-reopen-persisted-project-runs.md), [12: Export job results as JSON and CSV](12-export-job-results-as-json-and-csv.md), [15: Predict PDSCH BLER and expected goodput](15-predict-pdsch-bler-and-goodput.md).

**Status:** future-discussion

Removed from the active implementation queue by the user on 2026-11-15.
The unchecked items below are retained as discussion notes, not scheduled or approved implementation work.
Reconsider scope and acceptance criteria before scheduling this work again.

- [ ] Compose the existing sweep, link-budget, PDSCH, persistence, and export contracts into one reproducible user workflow without expanding the supported radio scope.
- [ ] The supported operating-point set remains the bounded set approved in ticket 13; each curve comparison accounts for its declared reference uncertainty and numerical tolerances.
- [ ] CLI and external API submission yield the same results; TUI inspection and JSON/CSV exports retain consistent SNR, MCS/allocation, transport-block, BLER, and goodput observations.
- [ ] Closing clients and restarting/reopening the project preserves completed results; any cancellation or incomplete result remains truthfully identified.
- [ ] An independent end-to-end reference report identifies measured errors and limits, and does not claim full NR-stack or stochastic-channel conformance.
- [ ] All scientific acceptance checks and the complete local pipeline pass.

Potential future PDSCH milestone; not part of the active delivery plan.

- [ ] **Unit tests:** retain explicit coverage of supported PDSCH sweep boundaries and scientific observations through the public contracts; reuse existing lower-level tests when this slice adds only orchestration.
- [ ] **Integration tests:** run the supported sweep, persist/reopen its results, and compare API/TUI-visible and JSON/CSV-exported observations with the independent reference. The final workflow also has a real process-level regression check.

- [ ] **Smoke tests:** perform a minimal supported submit/read/reopen/export path; they do not execute the entire reference sweep or offline curve generation.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
