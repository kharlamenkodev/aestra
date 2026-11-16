# 12: Export job results as JSON and CSV

**What to build:** Export a completed observation or sweep through the TUI/public API and use its JSON or CSV values in external analysis without losing interpretation.

**Blocked by:** [06: Run validated antenna angular sweeps](06-run-validated-antenna-angular-sweeps.md).

**Status:** in-progress; final scheduled implementation ticket

- [ ] Define the exported schema, numerical precision, units/column naming, row ordering, and model/input provenance needed to interpret an exported run.
- [ ] TUI export retrieves the same job results visible through the public API; a single-point result and a multirow sweep are both supported.
- [ ] JSON and CSV preserve equivalent numerical observations, correctly handle textual/quoted fields, and do not silently export a failed or incomplete result as a successful full run.
- [ ] Export introduces no parameter editor, TUI submission workflow, plots, or Python runtime dependency.
- [ ] Independent result/export comparisons, process/API checks, and the complete local pipeline pass.

Can proceed before durable persistence; uses the existing job result contract.

- [ ] **Unit tests:** cover the public export contract for column names/units, numerical precision, row ordering, and quoted textual CSV fields using independently specified expected records.
- [ ] **Integration tests:** export completed single-point and sweep jobs through the API/client workflow, compare JSON/CSV observations with the job results, and reject misleading complete exports of unsupported incomplete outcomes.

- [ ] **Smoke tests:** export one small completed result and verify readable JSON/CSV fields and units through the real client/API path.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.
