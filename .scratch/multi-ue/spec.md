# Multi-UE scenarios with one gNB

Status: ready-for-agent

Design confirmed: 2026-11-22. Test boundaries explicitly approved during the design interview.
This specification authorizes the described feature; publishing it does not implement the feature.

## Problem Statement

A radio engineer can currently investigate only one UE in each SLS scenario. Comparing several
UE trajectories requires separate jobs, without a common timeline or explicit UE identities in
the result. The engineer needs to observe several independently evaluated downlinks against one
gNB while retaining reproducible physics, interpretable results, and useful failure diagnostics.

The current distinction between static nodes and dynamic nodes also gives stationary poses a
special representation. Every node should instead have an explicit pose at every tick, whether
it moves or stays still.

## Solution

Extend server-owned timeline scenarios to exactly one gNB and one or more UEs with fixed identities.
Evaluate each gNB-to-UE link independently at every common tick, using the existing deterministic
UMa LOS link budget. Each evaluation uses the full configured gNB conducted power and ideal gNB
tracking toward that UE. These observations describe the link each UE would experience if served
individually; they do not describe simultaneous service or shared network capacity.

Keep the catalog, browser launch and monitoring, and server-side CSV workflow. Every frame contains
the position and orientation of every node. Each completed job publishes one CSV with one row per
tick and UE. Adapt the existing scenarios while keeping one UE in each, and add a two-UE scenario
with one moving UE, one stationary UE, and a stationary gNB.

## User Stories

1. As a radio engineer, I want several UEs in one scenario, so that I can compare their observations on a common timeline.
2. As a radio engineer, I want exactly one gNB, so that the extension preserves the agreed single-cell scope.
3. As a radio engineer, I want every UE evaluated independently, so that adding another UE cannot change an existing UE's link quality.
4. As a radio engineer, I want the full configured conducted power used for each link evaluation, so that no implicit power-sharing model changes the accepted physics.
5. As a radio engineer, I want geometric gNB tracking computed separately for each UE, so that each observation has the intended beam direction.
6. As a radio engineer, I want UE steering to retain local-boresight behavior, so that the extension preserves the existing receive-antenna contract.
7. As a radio engineer, I want common radio settings and noise figure, so that existing radio assumptions remain unchanged.
8. As a radio engineer, I want individual UE antenna configurations, so that UEs can have different panels and element parameters.
9. As a scenario author, I want stable node identities, so that configuration, frames, diagnostics, and results refer to the same entities.
10. As a scenario author, I want the complete roster fixed for the job, so that every tick has a well-defined set of observations.
11. As a scenario author, I want every node's coordinates supplied in every frame, so that no position depends on hidden state or inheritance.
12. As a scenario author, I want every node's orientation supplied in every frame, so that rotations are explicit and reproducible.
13. As a scenario author, I want stationary nodes represented by repeated poses, so that stationary and moving nodes follow the same rules.
14. As a scenario author, I want any node to move within the supported physical bounds, so that movement is not restricted by node role.
15. As a scenario author, I want missing and unexpected frame nodes rejected, so that accidental omissions cannot produce misleading results.
16. As a scenario author, I want malformed catalog definitions rejected before server readiness, so that invalid bundled scenarios are not advertised as available.
17. As a radio engineer, I want exact physical bounds documented, so that I can distinguish unsupported inputs from supported observations.
18. As a radio engineer, I want invalid values rejected without clamping, so that the simulator never silently changes my scenario.
19. As a radio engineer, I want a failed observation to identify its UE and tick, so that I can locate the offending state.
20. As a radio engineer, I want the original scientific failure preserved, so that numerical support failures remain explainable.
21. As a simulation user, I want the first failure reported deterministically, so that repeated executions diagnose the same input consistently.
22. As a simulation user, I want any failed UE observation to fail the job, so that a successful result always represents the complete scenario.
23. As a simulation user, I want cancellation checked between UEs, so that cancellation does not have to wait for a whole large tick.
24. As a simulation user, I want progress measured in completed ticks, so that progress retains its time-domain meaning.
25. As a simulation user, I want failed and cancelled jobs to withhold partial results, so that incomplete observations cannot be mistaken for completed results.
26. As a result consumer, I want one row per tick and UE, so that UE count does not change the CSV column set.
27. As a result consumer, I want explicit UE identity and deterministic row ordering, so that observations can be selected and compared reliably.
28. As a result consumer, I want each row to include both endpoint poses and the complete link budget, so that it is independently interpretable.
29. As a result consumer, I want scientific provenance and the independent-link assumption recorded, so that the artifact explains what was simulated.
30. As a simulation user, I want UE counts visible before launch and in job details, so that I can recognize the scenario's topology.
31. As a simulation user, I want the existing one-UE scenarios preserved, so that their established demonstrations remain available.
32. As a simulation user, I want a two-UE example with one stationary and one moving UE, so that I can see the extension's behavior clearly.
33. As a verification engineer, I want each multi-UE observation compared with its standalone equivalent, so that configuration or steering leakage is detected.
34. As a verification engineer, I want independent numerical references, so that shared production-formula mistakes cannot pass through self-comparison.
35. As a verification engineer, I want boundary and diagnostic checks, so that invalid-input behavior is as deliberate as successful evaluation.
36. As a verification engineer, I want actual HTTP, process, and browser acceptance, so that isolated correctness also reaches the user workflow.
37. As a maintainer, I want numerical contracts independent of HTTP and browser details, so that scientific validation remains standalone.
38. As a maintainer, I want no fixed UE-count cap or performance budget in this milestone, so that future capacity work remains a separate measured decision.
39. As a maintainer, I want to change the scenario and result formats without supporting old job records, so that obsolete development artifacts do not constrain this feature.
40. As a maintainer, I want old files left untouched automatically, so that a format change does not perform an implicit destructive migration.

## Implementation Decisions

### Physical scope and module responsibilities

- Exactly one gNB and at least one UE participate in a scenario. The roster is immutable throughout
  a job; joining, leaving, inactive intervals, and missing observations are not supported.
- Reserve the node ID `gnb` for the sole gNB. Every other node-map entry represents a UE with its
  own stable ID; `ue` remains suitable for the existing one-UE scenarios. IDs must be nonempty and
  unique. Do not infer additional gNBs from similar-looking names.
- Each tick evaluates every UE against the same gNB pose. Adding, removing, or reordering other
  UEs in a separate scenario cannot affect a retained UE's numerical observations.
- Use full configured aggregate gNB conducted power separately for each evaluation. Beamforming
  remains normalized across antenna elements. There is no division by UE count, resource sharing,
  interference term, simultaneous multi-beam transmission claim, or aggregate throughput claim.
- Derive geometric gNB steering independently toward each UE; retain UE local-boresight steering.
  Per-node panel and element configuration remain immutable over the job.
- Carrier, polarization, bandwidth, SCS, conducted power, source temperature, and UE noise figure
  retain their existing shared configuration and defaults. Do not add per-UE radio overrides.
- Preserve the accepted deterministic outdoor UMa LOS, matched-single-polarization, antenna,
  noise, and power conventions. Results remain SNR and aggregate received power, not SINR or RSRP.
- `sls-core` remains responsible for physical evaluation and its scientific support bounds.
  `sls-server` extends its existing scenario, timeline, job, and result contracts. `sls-ui` displays
  UE counts and retains control/monitoring responsibilities. `sls-cli` retains lifecycle behavior
  and its existing process-test role. No new crate or client input surface is required.
- Use existing behavioral contracts and small immutable domain objects under the project's EO
  rules. Serialization records remain boundary representations. Do not move server or browser
  concerns into the numerical engine or expose private APIs solely for tests.

### Scenario representation and time

- Static node configuration contains identity, panel, and element parameters; node poses belong
  exclusively to tick frames. Remove the static-versus-dynamic node distinction.
- Every frame contains exactly the declared node set, including `gnb`, with complete coordinates
  and orientation for each node. Reject omitted, extra, incomplete, or unknown fields. No pose
  defaults, carry-forward behavior, interpolation, or stationary-node exception applies.
- A scenario contains at least one tick. Tick order is authored order. Tick zero is at time zero;
  time is derived as tick index multiplied by slot duration, with slot duration equal to
  `15 / subcarrier_spacing_hz` seconds. Do not add authored timestamps.
- Every node may move or rotate within the existing per-sample physical bounds. The gNB may move
  horizontally and rotate while retaining its required height. UE height may vary within the
  accepted range. No continuity, speed, acceleration, collision, or Doppler validation is added.
- Separate UEs may share coordinates. They remain independent observations; no UE-to-UE separation
  restriction is introduced.
- Catalog scenarios remain embedded, server-owned TOML definitions parsed before readiness.
  Clients launch by scenario ID and never submit scenario contents or tick frames.

### Bundled scenarios

- Preserve `move-away` and `perpendicular-crossing`, with one UE each. Convert their representation
  to complete all-node frames while retaining their sampled positions, orientations, timestamps,
  radio and antenna settings, tick counts, and numerical behavior.
- Add the catalog scenario `two-ue`, displayed as "Two UEs", with a stationary gNB, one moving UE,
  and one stationary UE. This supersedes every earlier five-UE example discussed in the interview.
- Use 3.5 GHz carrier, 46 dBm conducted power, 20 MHz common bandwidth, 30 kHz SCS, 290 K source
  temperature, and 7 dB shared UE noise figure. Use the existing 4-by-4 gNB and 1-by-1 UE panels,
  half-wavelength spacing, default element parameters, and identity mechanical orientations.
- Use the following positions, in metres, with `t` in seconds:

| Node   | Position at time t    | Behavior             |
| ------ | --------------------- | -------------------- |
| `gnb`  | `[0, 0, 25]`          | Stationary           |
| `ue_1` | `[100 + 10t, 0, 1.5]` | Moves away at 10 m/s |
| `ue_2` | `[150, 100, 1.5]`     | Stationary           |

- Author 20,000 frames at 0.5 ms intervals: tick indices 0 through 19,999, with the last observation
  at 9.9995 s. The moving UE starts at x = 100 m and ends at x = 199.995 m. The samples cover the
  half-open 10-second interval; do not force the last position to x = 200 m.
- Write all three node poses in every frame, including repeated stationary positions and identity
  orientations. The completed result has exactly 40,000 observation rows.
- Preserve the older scenarios' existing endpoint-inclusive spatial samples and timestamps rather
  than changing their trajectories as part of format conversion. Documentation must distinguish
  their last sample time from nominal duration and avoid inaccurate exact-speed claims.

### Results, progress, and cancellation

- Publish one job-owned CSV only after the whole job succeeds. Keep provenance and resolved
  configuration in its metadata, including stable UE identities, UE count, and the explicit
  independent-full-power-link interpretation.
- Use one row per `(tick, ue_id)`, ordered first by increasing tick and then lexicographically by
  UE ID, independent of node declaration order. Use the same ordering for evaluation. IDs are
  compared as strings; do not introduce natural-number or locale-dependent sorting.
- Retain unit-bearing geometry and complete link-budget columns, adding explicit UE identity.
  Each row contains the current gNB and selected UE poses, endpoint gains, path loss, distances,
  breakpoint and branch, received power, noise, SNR, and integration bandwidths. Repeat the gNB
  pose in each row. Proper CSV quoting applies to identity fields as to other text.
- Distinguish tick count from row count everywhere. A successful job with N ticks and M UEs has
  N times M rows. Stored-result validation must allow repeated ticks, require exactly the declared
  UE set in each tick, and reject missing, duplicate, unknown, or out-of-order observations.
- Keep progress in completed ticks: a tick is complete only after every UE has been evaluated.
  Check cancellation before individual UE evaluations and retain the final completion/cancellation
  arbitration. Repeated checkpoints with the same completed-tick count are valid.
- Refusal at a cancellation checkpoint prevents evaluation of the next UE. Cancellation is
  cooperative between link evaluations, not an interruption inside an individual core calculation.
- A cancelled or failed job publishes no result summary or CSV result. Temporary partial output
  may exist during execution; terminal worker handling discards it. Filesystem cleanup failure is
  an operational failure to report, never permission to advertise partial output as a result.
- Extend catalog metadata and browser scenario selection with UE count. Display the frozen job's
  UE count in job details; progress continues to display ticks. Update the API documentation and
  generated/embedded UI artifacts through the existing workflow during implementation.

### Validation and failure policy

- Preserve the distinction between catalog-definition errors and execution errors. Malformed
  definitions fail catalog loading before server readiness; no job exists at that point. Numerical
  failures during an admitted job fail that whole job, even after earlier observations succeeded.
- Check shared radio and per-node antenna configuration before emitting numerical observations.
  Preserve existing startup checks where applicable. Physical checks remain authoritative in the
  core and are applied to every evaluated link, not just the first UE or first tick.
- Report the first failure rather than aggregating every possible violation. Structural parsing
  precedes execution. Runtime frame order is chronological and UE order is lexicographic. Document
  deterministic rule order within each validation phase without promising the globally earliest
  physical failure ahead of earlier structural validation.
- Diagnostics carry a stable category/code, scenario ID, parameter path, observed value, expected
  condition or bounds, and original cause where applicable. Include tick index/time, offending
  node, and UE-link identity when relevant. Shared-configuration failures need not invent a UE
  or tick. Syntax errors retain source location. Render nonfinite offending values safely in errors
  rather than attempting invalid JSON numeric values.
- Separate parameter/support violations from I/O, persistence, and other operational failures.
  Do not clamp, wrap, extrapolate, substitute epsilon gains, skip UEs, or fabricate successful values.
- Use the matrix below as the implementation and test checklist. Closed intervals include both
  endpoints; parentheses exclude the corresponding endpoint. All numerical inputs must be finite.

| Category / parameter             | Accepted condition                                                                                         | Validation responsibility and timing                                                                    |
| -------------------------------- | ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Document and model identity      | Valid TOML; supported schema, timeline workload, model and revision; only matched-single polarization      | Catalog loading; unknown or obsolete format fails explicitly                                            |
| Node roster                      | Exactly one reserved `gnb`; at least one UE; unique nonempty node IDs                                      | Catalog loading                                                                                         |
| Static node configuration        | Antenna parameters only; no position or orientation fields                                                 | Catalog loading                                                                                         |
| Tick sequence                    | Nonempty ordered sequence; exactly every declared node in every frame                                      | Catalog loading                                                                                         |
| Pose structure                   | Three coordinates and all three mechanical orientation angles for every node                               | Catalog loading                                                                                         |
| Absolute coordinates             | Each component in `[-10000,10000]` m                                                                       | Catalog pose validation; core remains defensive                                                         |
| Mechanical orientation           | Bearing, downtilt and slant each in `[-180,180]` degrees, without wrapping                                 | Catalog pose validation; core remains defensive                                                         |
| Carrier frequency                | Strictly `(0.5e9,100e9)` Hz                                                                                | Align catalog/configuration validation with authoritative propagation validation; reject both endpoints |
| Panel dimensions                 | Integer rows and columns each in `[1,8]`, at most 64 elements per endpoint                                 | Antenna configuration validation before numerical observations; core evaluation                         |
| Panel spacing                    | Horizontal and vertical spacing each in `[0.1,1]` wavelengths                                              | Antenna configuration validation; core evaluation                                                       |
| Element horizontal beamwidth     | `[1,360]` degrees                                                                                          | Antenna configuration validation; core evaluation                                                       |
| Element vertical beamwidth       | `[1,180]` degrees                                                                                          | Antenna configuration validation; core evaluation                                                       |
| Element peak gain                | `[-100,100]` dBi                                                                                           | Antenna configuration validation; core evaluation                                                       |
| Element attenuation limits       | Maximum attenuation and vertical sidelobe attenuation each in `[0,100]` dB                                 | Antenna configuration validation; core evaluation                                                       |
| Conducted transmit power         | `[-100,100]` dBm across gNB elements                                                                       | Shared-radio validation before numerical observations; core evaluation                                  |
| Common signal/noise bandwidth    | `[1e6,400e6]` Hz                                                                                           | Shared-radio validation; core evaluation                                                                |
| Source temperature               | `[1,2000]` K                                                                                               | Shared-radio validation; core evaluation                                                                |
| UE noise figure                  | Shared value in `[0,40]` dB                                                                                | Shared-radio validation; core evaluation                                                                |
| SCS                              | Exactly 15000, 30000, 60000, 120000 or 240000 Hz                                                           | Catalog/configuration validation; core evaluation                                                       |
| gNB height                       | Exactly 25 m above common flat ground                                                                      | Every link evaluation                                                                                   |
| UE height                        | `[1.5,13)` m above common flat ground                                                                      | Every link evaluation                                                                                   |
| Horizontal gNB-to-UE distance    | `[10,5000]` m                                                                                              | Every link evaluation                                                                                   |
| Array-center distance            | At least `max(1 m, 2(Dg + Du)^2 / wavelength)` and at most 20000 m; Dg and Du are physical panel diagonals | Every link evaluation using both endpoint panels and current carrier                                    |
| Coincident endpoints             | gNB-to-UE horizontal coincidence is invalid; UE-to-UE coincidence is permitted                             | Per-link propagation validation only                                                                    |
| Derived local angles             | Zenith in `[0,180]`, azimuth in `[-180,180]` degrees; retain existing conversion convention                | Core evaluation; no additional authored direction fields                                                |
| Array power response             | Finite and greater than `1e-22`; exact zero and unresolved positive residuals retain distinct errors       | Core link-budget evaluation                                                                             |
| Derived received signal          | Positive normal binary64 watts; zero, subnormal, overflow and nonfinite results rejected                   | Core link-budget evaluation                                                                             |
| Other derived observations       | Retain accepted finite-power/noise/gain and logarithm-domain requirements                                  | Core evaluation; preserve original cause                                                                |
| Output identity and completeness | Exactly one observation for every declared `(tick, ue_id)` in canonical order                              | Result writing and persisted-result validation                                                          |

- The gNB/UE height and far-field restrictions are existing model-support bounds. They are not
  broadened by permitting motion. No velocity, acceleration, inter-UE collision, LOS probability,
  or channel-history restriction is introduced.
- Keep engineering bounds distinct from 3GPP conformance claims. Preserve the accepted exact-SI
  antenna wavelength constant and rounded empirical UMa propagation constant in provenance.

### Compatibility, scale, and delivery sequence

- Treat the scenario/result changes as an explicit format break, with appropriate schema/model
  identity updates. Old stored jobs may be invalid; no legacy reader or migration is required.
  Unsupported records fail clearly. Do not automatically delete or rewrite old files.
- No fixed UE-count cap, benchmark gate, runtime target, or memory budget is added. Thousands of
  UEs are a possible future use case, not an achieved capacity claim for this milestone.
- Keep streamed result production. Current catalog input materialization is an existing design
  characteristic; this feature does not require a new scenario-streaming architecture. Use checked
  count arithmetic and do not conflate implementation representation limits with physical bounds.
- Deliver through the existing modules in this order: define the format/validation/diagnostic
  contracts; extend all-node frame parsing and per-UE evaluation; update output and job progress,
  cancellation, and record validation; adapt the existing scenarios and add the two-UE reference;
  update API/UI metadata; complete the agreed tests, documentation, and full verification gate.
- This sequence is a dependency guide, not a replacement for separately numbered implementation
  tickets if the work is later split into issues.

## Testing Decisions

### Approved boundaries and test discipline

- The user explicitly approved these seams. Public scientific acceptance uses the standalone
  `sls-core` evaluation contracts. Public service acceptance uses the HTTP API and job-owned CSV
  artifacts. A small number of real process and browser workflows verify the delivered experience.
- Existing internal scenario/timeline behavioral tests complement those public boundaries for
  small, precise cases. Do not add an upload route, public parser, or test-only public visibility.
- Test observable contracts, not private helper structure, getter behavior, or implementation
  call sequences. Each test identifies the failure it would catch and reports useful actual and
  expected values. Observe output and failures through existing contracts.
- Apply EO and Angry Tests to both tests and supporting objects: immutable composed fixtures,
  code-free constructors, behavioral traits, one assertion expression per Rust test, a single
  contracted behavior per assertion, specific diagnostics, and independent temporary resources.
  Existing imperative test helpers are not permission to reproduce their design violations.
- Use small two- or three-tick cases for most combinations. Keep full committed scenarios for a
  few acceptance checks. No new benchmark suite or capacity budget is part of acceptance.
- Reuse existing tests that already establish a rule. The validation matrix maps each rule to its
  responsible test boundary; do not repeat every physical boundary through HTTP and the browser.

### Core scientific and boundary integration tests

- Retain the existing public-core budget, propagation, array, and orientation reference suites.
  Extend them only for gaps required by the matrix or changed behavior. Multi-UE support does not
  require replacing or duplicating the single-link formulas.
- Cover exact inclusive/exclusive bounds, representative values just outside them, nonfinite
  inputs, and numerical support failures through the appropriate core contract. In particular,
  both carrier endpoints and UE height 13 m must be rejected.
- Use existing independent high-precision fixtures and accepted tolerances. Budget/gain/SNR
  comparisons use the established 1e-8 dB tolerance, array power 1e-9 absolute, geometry 1e-9 m,
  and watt powers 1e-12 relative where the existing reference contract applies. Preserve stricter
  ingredient-specific tolerances in their established suites. Near-null checks use the existing
  absolute-response/support contract rather than an invented relative-dB tolerance.

### Server scenario and timeline unit tests

- Extend existing small TOML parsing and frame-contract tests for complete all-node frames,
  nonempty UE membership, stable IDs, forbidden static poses, missing/extra nodes, incomplete
  orientations, malformed values, unknown fields, and supported schema/model identities.
- Use real numerical evaluation with tiny frame sources and a real CSV writer in owned temporary
  storage for composition checks. Give the UEs distinctive geometry and, in dedicated cases,
  different antenna configurations so accidental state reuse is observable.
- Compare a two-UE scenario with each equivalent one-UE scenario at every small-fixture tick.
  Compare physical fields for the matching UE, excluding intentionally different roster metadata.
  Adding/removing another UE and reordering declarations must leave retained observations unchanged.
  These are isolation/composition checks, not independent evidence that the physics formulas are right.
- Check that the stationary UE's geometry and link-budget observations remain constant when the
  gNB is stationary, even as the other UE moves. Time and tick fields still advance.
- Exercise moving gNB poses and changing orientations in separate small cases. The bundled two-UE
  scenario is not intended to demonstrate every supported movement or antenna configuration.
- Check canonical row ordering, time derivation, two rows per tick, complete per-UE geometry,
  unchanged global radio settings, and completed-tick progress independently of result row count.
- Exercise an invalid later UE and an invalid later tick, verifying first-failure ordering and
  scenario/tick/node/link/parameter context. Do not silently skip the failed observation.

### Deterministic cancellation and job lifecycle

- Reuse the existing progress and controlled-evaluation contracts. Gate execution immediately
  before the checkpoint for the second UE; synchronize the test through an event/channel, request
  cancellation, release the gate, then consult actual cancellation state before proceeding.
- The fixture must gate before delegating the cancellation check. A fixture that already received
  permission before waiting would not prove that cancellation prevents the next UE evaluation.
- At the timeline boundary, verify cancellation before the next UE and unchanged completed-tick
  progress for the partial tick. Use contract collaborators rather than sleeps, timing races,
  framework mocks, or tests that depend on private loop implementation details.
- At the worker/HTTP boundary, verify the terminal cancelled state, absent result summary, and
  absent published CSV. A timeline-only test cannot prove cleanup performed by terminal handling.
- Retain corresponding whole-job failure and completion/cancellation arbitration coverage.
  Physical failures and operational write failures must retain distinct causes.

### Result, HTTP, and persistence tests

- Extend existing CSV writer and stored-record tests for identity quoting, canonical `(tick, ue_id)`
  ordering, row count, and repeated ticks. Reject duplicate, missing, unknown, and reordered UE rows.
  Preserve the distinction between a partially written file and a published successful result.
- Extend existing catalog/launch HTTP tests to list three scenarios with UE counts 1, 1, and 2,
  without exposing frame contents. Launch through the existing scenario-by-ID route.
- Verify the two-UE job reaches success, reports 20,000 completed ticks, produces 40,000 rows,
  and publishes interpretable provenance and frozen configuration. Verify a new-format completed
  job and its CSV remain valid after reopening/restart using existing persistence test patterns.
- Do not test preservation or migration of obsolete job formats. Retain unrelated project
  isolation, queue, and lifecycle regressions while adapting their fixtures to the new format.

### Independent scenario references and process acceptance

- Preserve the existing one-UE reference observations and geometry/time assertions when converting
  their scenario representation and CSV expectations. Do not regenerate expected scientific
  values from changed production code merely to make a regression pass.
- For the two-UE scenario, commit independently computed observations for both UEs at ticks 0,
  10000, and 19999. Use the established high-precision reference approach with recorded inputs,
  versions, assumptions, units, and tolerances. The reference generator must not call production
  Rust equations. Rust tests consume committed fixtures offline; Python is not a runtime or normal
  test dependency.
- Reuse the existing real-executable scenario acceptance workflow in `sls-cli`: start the actual
  service, launch by HTTP scenario ID, wait for terminal state, and read the server-side CSV.
  Verify numerical sample agreement and the full observation identity/count contract through
  focused assertions. Retain existing one-UE process regressions.
- For the new scenario, sample times are 0, 5, and 9.9995 seconds; the moving UE's corresponding
  x coordinates are 100, 150, and 199.995 m. The stationary UE's observations must remain constant.

### Browser acceptance and final gate

- Extend existing Vitest component tests for catalog UE count, selection, and frozen job details.
  Add a small Playwright workflow selecting the two-UE scenario, observing completion, and
  confirming progress is 20,000 ticks rather than 40,000 rows. Do not add browser physics checks
  or result visualization.
- Run the complete local `mise run ci` pipeline after the final source, test, fixture, build, or
  tooling edit during implementation. The pipeline and nextest configuration remain authoritative;
  a subset or earlier run is not a substitute. Fix failures and rerun, reporting the failed stage
  if execution is blocked.
- Review EO and Angry Tests compliance separately. Automated success does not certify design
  compliance. Publishing this prose-only specification requires applicable formatting and spelling
  checks; it is not evidence that the implementation or its acceptance suite has passed.

## Out of Scope

- Multiple gNBs, cell association, handover, uplink, and server multi-user tenancy.
- Simultaneous multi-user transmission, scheduling, shared power/resource allocation, interference,
  SINR, traffic generation, throughput/goodput, PDSCH abstraction, and protocol-stack simulation.
- Stochastic channels, fading, shadowing, NLOS, Doppler, temporal correlation, collision detection,
  movement interpolation, and speed/acceleration constraints.
- UE joining/leaving, inactive periods, sparse frames, inherited poses, static-node shortcuts,
  per-tick antenna configuration, and per-UE radio/noise-figure overrides.
- Partial successful results, skipping invalid UEs, exhaustive error aggregation, automatic input
  correction, checkpoint/resume, and automatic migration or deletion of old jobs.
- User-authored scenario submission, interactive scenario editing, new CLI submission commands,
  HTTP result delivery, and browser plots or result tables.
- Performance budgets, benchmarks, arbitrary fixed UE-count limits, or a claim that thousands of
  UEs have been validated. Large-topology input/storage redesign remains future work.

## Further Notes

The interview is complete and the user confirmed the shared design before requesting publication.
The approved testing seams were discussed explicitly; no additional interview or approval is needed
to publish this specification. The two-UE decision supersedes the earlier five-UE proposal, and the
user explicitly declined performance budgets and compatibility work for old jobs.

This specification extends the initial specification's one-UE restriction and replaces its
static/dynamic pose representation. It preserves the accepted ADRs for server-owned scenarios,
CSV artifacts, browser-only interaction, and internal ingredient stages. Older initial-spec text
about client streaming, TUI interaction, or HTTP result exports is historical, not a restored feature.

Implementation planning should account for two existing scaling details without turning them into
new capacity promises: catalog frames are materialized in memory, and completed-result validation
currently reads a complete CSV. Existing tick-index narrowing also needs explicit treatment when
reviewing count arithmetic; absence of a product budget does not mean machine representations are
unbounded. None of these observations authorizes a new input architecture or performance gate.

Primary repository context:

- [Domain glossary](../../GLOSSARY.md).
- [Original specification](../initial-sls/spec.md).
- [Server-owned scenarios](../../docs/adr/0001-server-owned-scenarios.md).
- [CSV result contract](../../docs/adr/0002-csv-results-polymorphic-output-seam.md).
- [Browser interaction](../../docs/adr/0003-browser-sole-surface-cli-lifecycle.md).
- [Internal ingredient stages](../../docs/adr/0004-ingredient-stages-internal.md).
- [Link-budget contract](../../docs/science/link-budget-contract.md).
- [UMa LOS contract](../../docs/science/uma-los-contract.md).
- [Array contract](../../docs/science/array-contract.md).
- [Development and verification guide](../../docs/development.md).

Publish and track implementation locally using the project's Markdown issue-tracker conventions.
If implementation is divided into tickets, create one numbered issue per ticket; this specification
remains the feature contract rather than a combined ticket file.
