# 03: Evaluate a single antenna element as a job

**What to build:** Submit a configured 3GPP antenna-element observation from the CLI or an external client, obtain its gain, and inspect the completed job/result in the TUI.

**Blocked by:** [02: Open a project through the shared local server](02-open-project-through-shared-local-server.md).

**Status:** completed; local acceptance verified; independent Kimi review accepted; parent integration pending

- [x] Before implementing the equation, pin the applicable Release 19 document/version/clauses, element parameters, local angle conventions, validity limits, and independent numerical tolerances.
- [x] The core evaluates the element response independently of the server; reference values cover boresight, off-axis behavior, attenuation limits, and invalid inputs.
- [x] A TOML submission creates a versioned API job and an immutable resolved-input/model-version record. The CLI waits by default, while detached submission returns a job identifier.
- [x] The API exposes useful execution/success/failure states and structured errors; the monitor TUI displays the resulting observation without implementing submission or editing.
- [x] An external HTTP client and the CLI obtain equivalent numerical results; unsupported inputs fail clearly and do not produce plausible fabricated gains.
- [x] Numerical fixtures identify independent provenance and tolerances; core, API, and process checks plus the complete local pipeline pass.

Scientific milestone 1 begins. Durable records and full queue/cancellation semantics arrive in their own slices.

- [x] **Unit tests:** compare element gain at boresight, off-axis angles, attenuation boundaries, and invalid inputs with independently derived reference values.
- [x] **Integration tests:** submit configured work through HTTP, observe job outcomes, preserve resolved inputs/model versions, and compare returned results with the standalone core contract; invalid submissions return structured failures.

- [x] **Smoke tests:** submit one tiny supported antenna-element job and verify successful completion plus an interpretable result through the real client/server path.

Design reference: [proposed server API](../../../docs/api/server-api.md). Review the new operational
policies before implementation; this reference does not silently amend the approved scientific scope.

Source: [initial SLS specification](../spec.md). Every implementation ticket must follow the
[contributor rules](../../../CONTRIBUTING.md), including EO/Angry Tests priority and the complete
local pipeline after final code changes. Infrastructure already committed is not work to recreate.

## Implementation evidence

See [the ticket 03 implementation report](../03-implementation-report.md) for the exact scope,
scientific contract, public-boundary acceptance, final 18-stage CI metrics and manual standards audit.
Implementation and independent review are complete. Kimi found no hard standards or specification
violations in two direct passes in one context; [the report](../03-implementation-report.md) records
the review limitations and seven optional observations, all retained without claiming fixes.
The coordinator authorized the feature commit; parent integration remains pending.
No subsequent ticket was started.
