# Initial 5G NR System-Level Simulator

Historical initial specification, preserved from the original planning records. Interface and
implementation scope statements below describe that milestone. See the [implemented API](../api/server-api.md)
and [CLI-only architecture decision](../adr/0007-cli-only-simulator.md) for current behavior.

Status: saved locally; active scope updated 2026-11-16

Testing boundaries: confirmed in ticket 01 and recorded in the development guide.

This local specification retains the original planning context and subsequent explicit scope changes.
The project now implements the antenna and deterministic LOS/link-budget slices. No external issue
tracker is required.

## Current scope decision (2026-11-16)

Tickets 01–12 are complete, independently reviewed, committed and verified on main. PDSCH reference
research, allocation, BLER/goodput prediction and the integrated PHY sweep are retained as
unnumbered drafts for future discussion, not delivery requirements.

The next milestone is **time-evolving scenarios**: a `link.uma-los.timeline` workload that advances
one gNodeB and one UE through discrete slot-aligned ticks, reusing the accepted antenna and
deterministic UMa LOS link-budget contracts. The scenario design was settled on 2026-11-16 and is
recorded in [Time-evolving scenarios](#time-evolving-scenarios). No scheduler, MAC/RLC/PDCP protocol
stack, traffic model, multi-node interference or stochastic channel is authorized by this note;
those remain deferred. Existing Release 19 guidance, implemented numerical contracts and
contributor rules remain applicable.

## Problem Statement

A radio engineer needs a reproducible way to investigate how antenna configuration, beam steering, and propagation affect a 5G NR downlink. The initial system must be small enough to validate rigorously: one gNodeB, one UE, and a static outdoor urban macrocell LOS link. A possible future PDSCH abstraction connecting link quality to error probability and goodput is deferred for discussion.

The simulation engine must be implemented in Rust and accessible independently of its terminal interface. Users must be able to run one command in a project directory to open the terminal interface without manually coordinating client and server processes. External clients must have the same simulation capabilities through a documented API.

Scientific credibility requires explicit specification versions, physical assumptions, power conventions, and independent reference comparisons. Public availability of another simulator does not by itself establish compatible licensing or numerical validity.

## Solution

Provide a Rust simulation engine behind a local background server with a versioned HTTP/JSON API and an OpenAPI contract. Provide a terminal client and noninteractive submission commands in one executable.

Running `sls` in a project directory discovers or starts the user's shared local server and opens the TUI for that project. Closing a TUI does not stop the server or its submitted jobs. Provide an explicit server shutdown command. The server initially listens on loopback for single-user operation.

Users edit `sls.toml` externally. Running `sls run --config sls.toml` discovers or starts the server, submits an evaluation or sweep, and waits for completion by default. The `--detach` option returns the job ID without waiting. External clients can submit through the same API. The initial TUI monitors and cancels jobs, inspects result tables, and exports JSON or CSV; it does not edit parameters or submit jobs.

Project-local records and results are stored under `.sls/`. Reopening the project restores access to previous runs and their resolved configurations. One job executes at a time initially, with subsequent submissions queued.

The current delivery covers two scientific milestones:

1. **Antenna model:** analytical 3GPP element patterns, configurable rectangular arrays, orientation, matched single polarization, and normalized geometric beamforming, verified through angular evaluations.
2. **LOS link evaluation:** deterministic single-path propagation, array-dependent phase, path loss, antenna gains, received power, thermal noise, and SNR, exposed through individual evaluations and distance/angular sweeps.
   **Future discussion only — PDSCH abstraction:** the former third milestone and the unnumbered
   PDSCH drafts are deferred. The assumptions below remain historical discussion material and
   require renewed scoping before implementation.

### Reference configuration

These are agreed configurable project defaults, not a claim that this combination is an official calibration case.

| Parameter                 | Reference value                                                      |
| ------------------------- | -------------------------------------------------------------------- |
| Deployment                | Outdoor urban macrocell; one gNodeB and one UE                       |
| Propagation               | LOS only; deterministic direct path                                  |
| Carrier frequency         | 3.5 GHz                                                              |
| Channel bandwidth         | 20 MHz                                                               |
| Subcarrier spacing        | 30 kHz                                                               |
| gNodeB array              | 4 by 4 elements                                                      |
| UE array                  | One element; uses the same configurable array model                  |
| Element spacing           | Half the carrier wavelength                                          |
| Polarization              | Matched single polarization                                          |
| gNodeB transmit power     | 46 dBm total conducted power across the array                        |
| Noise temperature         | 290 K                                                                |
| UE noise figure           | 7 dB                                                                 |
| gNodeB height             | 25 m                                                                 |
| UE height                 | 1.5 m                                                                |
| Horizontal distance sweep | 35 m to 1 km                                                         |
| Initial azimuth geometry  | UE on the gNodeB array's boresight azimuth                           |
| Steering                  | gNodeB beam points toward the known UE position, including elevation |

## User Stories

1. As a radio engineer, I want to evaluate one gNodeB-to-UE downlink, so that I can verify basic behavior before increasing scenario complexity.
2. As a radio engineer, I want an outdoor UMa LOS model, so that the initial propagation assumptions are explicit and bounded.
3. As a radio engineer, I want deterministic static evaluations, so that identical resolved inputs reproduce numerical results.
4. As an antenna engineer, I want the analytical 3GPP element pattern, so that I can trace pattern behavior to a published reference.
5. As an antenna engineer, I want configurable rectangular arrays at both endpoints, so that I can evaluate different antenna configurations with one model.
6. As an antenna engineer, I want configurable element spacing, so that I can study array geometry effects.
7. As an antenna engineer, I want explicit endpoint orientation, so that azimuth and elevation results are physically interpretable.
8. As an antenna engineer, I want matched single-polarization operation initially, so that the first model has a manageable validation scope.
9. As a radio engineer, I want ideal steering toward the known UE position, so that I can evaluate array gain before implementing beam acquisition.
10. As a radio engineer, I want beamforming weights normalized to total conducted power, so that changing array size does not silently change transmitted power.
11. As a radio engineer, I want direct-path phase differences across antenna elements, so that array behavior follows endpoint geometry.
12. As a radio engineer, I want path loss and antenna gains reported separately, so that I can audit the received-power calculation.
13. As a radio engineer, I want thermal noise and UE noise figure represented explicitly, so that SNR has a reproducible definition.
14. As a radio engineer, I want configurable carrier frequency, bandwidth, and subcarrier spacing, so that the reference configuration is not hard-coded.
15. As a radio engineer, I want unsupported configurations rejected clearly, so that apparently valid output does not conceal an invalid model combination.
16. As a radio engineer, I want a distance sweep, so that I can inspect propagation and beam-steering behavior across range.
17. As an antenna engineer, I want angular sweeps, so that I can verify behavior away from boresight.
18. As a radio engineer, I want independent one-link realizations, so that I can compare sampled geometry distributions when required for validation.
19. As a terminal user, I want one command to open the TUI in my project, so that I do not have to start a server separately.
20. As a terminal user, I want separate invocations to reuse my local server, so that I can monitor the same jobs from multiple clients.
21. As a terminal user, I want closing the TUI to leave jobs running, so that terminal lifetime does not determine simulation lifetime.
22. As a terminal user, I want an explicit way to shut down the server, so that I can control its lifetime.
23. As a terminal user, I want the current working directory to select the project, so that one shared server can serve distinct project folders.
24. As a simulation user, I want to edit configuration in TOML, so that scenarios are inspectable and reproducible.
25. As a CLI user, I want to submit an evaluation or sweep noninteractively, so that I can automate simulation runs.
26. As a CLI user, I want submission to wait by default, so that a simple command yields a completed result or a useful failure.
27. As a CLI user, I want detached submission to return a job ID, so that I can submit work without keeping the terminal occupied.
28. As an external client developer, I want the same versioned API used by the first-party clients, so that I can integrate the engine without depending on the TUI.
29. As an external client developer, I want an OpenAPI description and structured errors, so that integration does not require reverse engineering client behavior.
30. As a simulation user, I want queued and executing jobs distinguished, so that I understand when my work can run.
31. As a TUI user, I want to monitor job state, so that I can follow submitted work.
32. As a TUI user, I want to cancel queued or executing work, so that I can stop unwanted computation.
33. As a TUI user, I want to inspect completed result tables, so that I can compare evaluations and sweep points.
34. As a TUI user, I want JSON and CSV export, so that I can analyze results in external tools.
35. As a project user, I want completed results persisted, so that reopening the project restores access to previous work.
36. As a project user, I want each run to preserve its resolved inputs and model versions, so that later configuration changes do not make old results ambiguous.
37. As a verification engineer, I want equation-based checks and independent reference comparisons, so that agreement is not limited to a single implementation.
38. As a verification engineer, I want applicable official calibration cases identified with their assumptions, so that I can distinguish standard calibration from project-specific checks.
39. As a verification engineer, I want recorded tolerances and pinned reference-tool versions, so that comparisons can be repeated and assessed objectively.
40. As a project maintainer, I want a Release 19 baseline and explicit adoption of relevant Release 20 improvements, so that the implementation follows a controlled standards baseline.
41. As a project maintainer, I want reference tools outside the Rust runtime, so that using them for verification does not impose a Python runtime on simulation clients.
42. As a radio engineer, I want a later PDSCH abstraction with configured MCS and allocation, so that I can connect link quality to transport-block errors.
43. As a radio engineer, I want expected goodput for that allocation and error probability, so that I can evaluate delivered payload under the stated idealized assumptions.
44. As a verification engineer, I want BLER-curve provenance and supported ranges, so that interpolation or extrapolation cannot silently invalidate a result.
45. As a radio engineer, I want to run a time-evolving scenario in which the UE moves along a trajectory and the gNodeB beam tracks it, so that I can inspect link quality across a sequence of time steps.

## Time-evolving scenarios

Settled 2026-11-16, before implementation. This milestone advances the accepted single
gNodeB/UE deterministic LOS link through time; it reuses the antenna and UMa LOS link-budget
contracts and the existing job/queue/persistence/export machinery, adding a time axis only.

### Scope and time model

- One gNodeB and one UE. Node identity is generic (a `nodes` map) so a future multi-node
  extension needs no format change, but **no interference, SINR, scheduling, multi-user or
  multi-cell behavior is introduced** here.
- Time advances in **fixed discrete ticks equal to NR slots**: the tick duration is derived
  from `radio.subcarrier_spacing_hz`. Evaluation is deterministic — identical resolved inputs
  yield identical ticks; no random seed, fading, or stochastic channel.
- gNodeB steering is **automatic geometric tracking** toward the UE, derived per tick and never
  stored in the scenario.

### Scenario representation (TOML)

A scenario is a TOML document submitted through the existing `sls run --config` path, with a
static identity section and an ordered `ticks` sequence:

- **Static identity**: `carrier_hz`, `model`, `radio`, and each node's `panel` and
  `element_parameters`; immutable for the whole run.
- **Dynamic state** is node-level: a static node declares `position_m` and `orientation` once in
  the static section and never appears in `ticks`; a dynamic node appears in every frame with
  its `{position_m, orientation}`.
- Time is derived: tick `i` occurs at `t = i × slot_duration`; no timestamp is stored.
- The per-tick node object is the extension point for a future per-tick traffic `rate`
  (scheduler and PDCP/MAC/RLC are deferred).

### Output and streaming

Each tick produces one row: `tick`, `t_s`, the per-tick node positions and orientations, then
the full link-budget observation (gNodeB/UE element/array/total gains, path loss, distances,
breakpoint, branch, received signal/noise in W and dBm, SNR, bandwidths) — reusing the accepted
column vocabulary so persistence, the TUI and JSON/CSV export apply unchanged.

Large scenarios are streamed: the client parses the scenario locally and streams the static
configuration and tick entries to the server over HTTP; the server stores them in job-owned
storage and the worker reads ticks one at a time during execution, appending result rows
incrementally. Scenario files stay on the client and the server never reads a file path; the run
consumes an immutable job-owned copy, so later edits to the source file do not change an admitted
run. There is no fixed tick-count limit, and the streamed scenario path is not subject to the
ordinary request-size cap. The resolved per-tick format is intended to be emitted directly by a
future scenario-maker application, so preview equals simulation.

### Evaluation scenario

The milestone is accepted when `sls` runs the committed evaluation scenario and passes the checks
below. Positions use the global right-handed coordinate system in metres `[x, y, z]` (z up);
azimuth is measured from +x toward +y and zenith from +z, in degrees.

- One gNodeB at `[0, 0, 25]` m (4×4 panel, geometric steering) and one UE (1×1 panel, fixed
  orientation) at height 1.5 m; carrier 3.5 GHz; SCS 30 kHz; radio 46 dBm / 20 MHz / 290 K / 7 dB NF.
- The UE moves 100 m in a straight line along +x (azimuth 0°), from `[100, 0, 1.5]` to
  `[200, 0, 1.5]`, at a constant 10 m/s over 10 s — 20 000 slot-aligned ticks (0.5 ms each).

Acceptance checks:

- `sls run --config` submits and completes the scenario.
- Exactly 20 000 ticks span 10 s; the first tick places the UE at `[100, 0, 1.5]`, the last at
  `[200, 0, 1.5]`.
- Start and end SNR and path loss agree with an independent reference within the accepted tolerance.
- JSON/CSV export succeeds with the expected columns.
- The run stays memory-bounded (streamed in and out).
- A static SNR-versus-distance PNG is produced from the exported CSV/JSON by an offline plotting
  script; the Rust runtime gains no plotting or Python dependency.

## Implementation Decisions

### Architecture and module boundaries

- Build a separate Rust core engine with a public programmatic evaluation interface. Numerical behavior must be usable without a terminal or an HTTP server.
- Separate engine responsibilities for antenna response, deterministic LOS propagation/link budget, and the later PDSCH abstraction. These are logical responsibility boundaries; exact crate packaging remains an implementation choice.
- Place job scheduling, project/run persistence, and HTTP exposure in the server layer. Keep transport and terminal concerns outside the numerical engine.
- Provide one executable with a default TUI entry point, noninteractive job submission, and explicit server lifecycle control. Both first-party clients use the public HTTP API for simulation operations.
- Model a shared local server per user, discovered or started automatically by clients. Project identity comes from the client's selected directory rather than the server process's current working directory.
- Initially expose the server on loopback for one user. Initial shared-server startup must tolerate simultaneous client launches without creating competing active services. The precise discovery and startup-lock mechanism remains an implementation choice.
- Use a versioned HTTP/JSON API with an OpenAPI specification, structured results, and structured errors. Exact routes and generated client tooling remain implementation choices.

### Jobs and project records

- Submission creates a job with an identifier. Clients can inspect status, retrieve results, and request cancellation through the API.
- Run at most one job at a time initially; additional jobs queue. An evaluation or a sweep is a submitted workload.
- Preserve each run's resolved configuration independently of later edits to the source configuration. Persist completed results and sufficient metadata to reproduce or explain the run.
- Client disconnection or TUI exit must not cancel a submitted job. Explicit cancellation is a separate operation.
- Job states must distinguish queued, executing, successful, failed, and cancelled outcomes. Restart behavior for unfinished jobs and partial-result export policy are not yet agreed; define them before implementing durable job execution, without implying resumable execution.
- Store project records locally to the project, while keeping shared-server discovery separate from individual project state. Keep projects isolated from accidental result mixing.
- The initial TUI supports monitoring, cancellation, result tables, and JSON/CSV export. Configuration editing and job submission within the TUI are deferred.

### Antennas and propagation

- Start with one gNodeB and one UE at fixed positions, outdoors in UMa LOS conditions. There is no stochastic LOS/NLOS selection in this scope.
- Implement analytical 3GPP antenna-element patterns and configurable rectangular arrays at both endpoints. The reference uses a 4-by-4 gNodeB array and a single-element UE with matched single polarization.
- Represent orientation explicitly and document coordinate, angle, phase, and polarization conventions. The exact element-pattern parameters, endpoint orientation defaults, and convention mapping must be recorded with their specification references before the first validated reference run.
- Model one direct path, including geometry-dependent phase across elements. Do not introduce clustered multipath or interpret this model as a complete stochastic TR 38.901 channel implementation.
- Use the applicable Release 19 UMa LOS path-loss equations and their applicability constraints. Record required ancillary assumptions, including any effective-height or breakpoint parameters; do not add random shadow fading implicitly.
- Keep gNodeB conducted power, element/array response, propagation attenuation, and receiver noise accounting explicit. Normalize beamforming weights so array size does not change total conducted power accidentally.
- Use ideal geometric gNodeB steering toward the UE. UE antenna orientation remains part of the explicit configuration; ideal gNodeB steering does not imply automatic UE pattern steering.
- Compute noise from temperature, noise bandwidth, and receiver noise figure. Received signal power and noise must refer to compatible bandwidths. State the bandwidth convention in every result definition.
- Report path loss, antenna gains, received signal power, noise power, and SNR with units and clear definitions. Initial aggregate received power is not an NR RSRP measurement, and initial SNR has no interference term.
- Treat carrier frequency, bandwidth, subcarrier spacing, antenna geometry, power, noise, and endpoint positions as configurable within the implemented model's documented validity range.
- Distance and angular sweeps must preserve enough resolved geometry to interpret each row. Default distance sampling density and angular sweep grids remain configuration details to document before publishing reference datasets.

### Standards and reuse

- Use 3GPP Release 19 as the baseline and pin exact versions of the specifications used by each implemented behavior. Release 20 may contribute explicitly selected changes, particularly testing and verification material; record the adopted document, version, and rationale.
- Use TR 38.901 for applicable antenna/channel guidance and calibration procedures. Use the applicable Release 19 NR physical-layer specifications for the later PDSCH abstraction; anticipated references include TS 38.211, TS 38.212, and TS 38.214.
- No unverified latest-version claim or blanket Release 19 compliance claim follows from this specification. Exact document-version selection is a prerequisite to implementation of the corresponding model.
- Keep the runtime in Rust. Reuse independently implemented reference behavior through external verification and, later, imported versioned curve data rather than requiring Python runtime calls for each evaluation.
- Use Sionna as a candidate reference for overlapping antenna and propagation behavior and for offline PHY-curve generation. Record the reference version and any difference from the chosen 3GPP baseline; reference-tool agreement does not supersede the specification.
- Check license compatibility before copying code or importing redistribution-sensitive data. No runtime foreign-language integration or adoption of every reference tool is required by this scope.

### Deferred PDSCH discussion notes

- Limit the initial PHY abstraction to downlink PDSCH with one spatial layer, configured MCS and allocation, ideal channel knowledge, and full-buffer traffic.
- Produce transport-block BLER and expected goodput. Do not imply scheduler, feedback, HARQ, or waveform-level simulation behavior that is absent from the model.
- Before implementation, settle receiver/equalizer assumptions, supported MCS table, allocation and overhead accounting, transport-block sizing/segmentation, curve generation, curve coverage/interpolation policy, and goodput time basis.
- Treat those items as deferred milestone decisions, not authorization to invent numerical defaults. Include decoder and channel assumptions in curve provenance.
- Do not assume effective-SNR aggregation is needed merely because an external library supports it; justify the selected mapping for the actual single-path, single-layer model.

## Testing Decisions

### Confirmed public testing boundaries

Use two substantive public boundaries rather than tests coupled to internal classes or helper functions:

1. **Core engine evaluation interface:** pass resolved physical scenarios and receive numerical antenna/link results. Use this boundary for equation checks, numerical reference fixtures, and scientific regression checks. It remains accessible without HTTP.
2. **Public HTTP API:** submit and inspect jobs, retrieve results, cancel work, and exercise project persistence. Use this as the primary boundary for externally visible server behavior.

Add a small number of process and terminal smoke checks for behavior the HTTP boundary cannot establish: automatic shared-server startup/reuse, working-directory project selection, submission wait/detach behavior, TUI connection, and export interaction. These are boundary checks, not a parallel suite duplicating all engine/API cases. No existing testing seams or prior tests exist in the empty project.

### Numerical and scientific acceptance

- Test observable results against independently derived values or pinned external references. Do not create expected results by calling the same production formula through another wrapper.
- Validate the analytical element pattern at meaningful angles, including boresight and attenuation boundaries; record parameter values and angle conventions.
- Validate array behavior through coherent gain and angular response with total conducted power fixed. Include the single-element limit and steering toward positions off boresight.
- Validate direct-path phase behavior with controlled geometry and a documented phase convention. Avoid treating numerically different global phase conventions as a physical disagreement when only power is being compared.
- Validate UMa LOS path loss at selected distances, including applicable breakpoint behavior and parameter-range rejection. Keep these checks distinct from a free-space-only reference.
- Verify received power, noise power, and SNR through independently checked link budgets, with explicit bandwidth and unit conventions.
- Compare overlapping numerical behavior against versioned Sionna fixtures generated offline. State exactly which outputs and model assumptions match; do not assume a different model/version is an interchangeable oracle.
- Record exact specification clauses, reference-tool versions, inputs, comparison metrics, and tolerances with each reference dataset. Numerical acceptance thresholds must be justified and fixed before the corresponding milestone is accepted; this document does not invent them.
- Use applicable TR 38.901 calibration procedures where the implemented behavior supports them. Identify adapted one-link fixtures and their departures from official conditions. Do not claim full channel calibration when stochastic multipath behavior is absent.
- Permit many independent one-gNodeB/one-UE samples in a validation harness. Statistical checks apply to sampled geometry or later stochastic behavior; the current model does not introduce fading randomness to satisfy a statistical test.
- A separately identified larger-topology calibration fixture may be used if an official reference requires it; this does not enlarge the product scenario or add interference to its first link-budget model.
- For PDSCH, verify curve provenance, supported ranges, transport-block error mapping, allocation accounting, and expected-goodput definitions at the agreed public boundary before accepting that milestone.

### API, persistence, and client acceptance

- Verify that an external HTTP client can submit the same resolved workload and retrieve the same numerical results as the first-party clients.
- Verify structured failure for unsupported or malformed configurations and failed numerical workloads.
- Verify queue ordering, the single-executing-job constraint, observable completion/failure, and cancellation of queued and executing jobs. Define cancellation-completion race semantics before asserting a specific outcome.
- Verify project isolation and that completed run metadata/results remain readable after closing and reopening clients and restarting the server.
- Verify that disconnecting a client does not cancel work. Process smoke checks must establish that closing the TUI leaves the server running.
- Verify that concurrent initial client launches discover or establish one shared service, and that different working directories select distinct projects.
- Verify default waiting and detached submission behavior. Confirm exported JSON/CSV values agree with stored results and retain interpretable field names and units.
- Test the initial TUI's promised monitoring, cancellation, table inspection, and export workflows. Do not add tests for deferred parameter editing or TUI submission.

## Out of Scope

- Multiple gNodeBs or UEs in the initial product scenario.
- Uplink, other NR physical channels, or a complete protocol stack.
- Inter-cell or inter-user interference and SINR modeling.
- NLOS, LOS-probability selection, outdoor-to-indoor penetration, shadow fading, and clustered multipath.
- Mobility, Doppler evolution, temporal correlation, and spatial-consistency evolution (deterministic endpoint trajectories over time are in scope; channel Doppler/temporal correlation are not).
- Multiple PDSCH spatial layers, cross-polarized operation, beam search, practical CSI estimation, and feedback.
- Adaptive MCS, HARQ retransmissions, scheduling, and non-full-buffer traffic in the first PHY abstraction.
- Scheduling, traffic generation, and the PDCP/MAC/RLC protocol stack, including in the time-evolving scenarios.
- Runtime waveform simulation, a required GPU, or a required Python numerical runtime.
- TUI configuration editing, TUI job submission, interactive plots, and a graphical desktop/web interface in the initial interface.
- Remote deployment, authentication, multi-user tenancy, and concurrent job execution in the first server (the streamed-scenario design is forward-compatible with a remote client, but the server remains loopback-only for now).
- Automatic resumption/checkpointing of unfinished computation after server failure; no such behavior has been agreed.
- A claim of full 3GPP simulator conformance or complete TR 38.901 calibration.

## Further Notes

### Delivery and open implementation gates

The two active scientific milestones integrate with clients as they develop; PDSCH is deferred for future discussion. The server, submission command, and minimal TUI should be integrated as the corresponding milestone's workloads become available. This specification does not prescribe crate names, Rust networking/UI libraries, or source layout.

Before milestone 1 acceptance, pin the applicable antenna references, coordinate/orientation conventions, exact reference element parameters, and numerical tolerances. Before milestone 2 acceptance, pin propagation versions and ancillary assumptions, compatible signal/noise bandwidth definitions, sweep grids, and reference datasets. If PDSCH is reconsidered, first settle the receiver and curve-generation decisions listed above; that work is not currently scheduled.

Before durable job execution is implemented, specify restart behavior for unfinished records, cancellation race semantics, and whether partial sweep results are exposed. These operational details were not resolved in the interview and must not be presented as already agreed.

The user selected local Markdown publication instead of an external issue tracker. This file is the canonical local specification and follows the to-spec template. External publication and issue-tracker setup are not prerequisites for saving or reviewing it. Testing boundaries were confirmed in ticket 01; only the active ticket sequence is scheduled for implementation. No implementation is performed by publishing this specification.

### Primary references identified during planning

- [3GPP release status](https://portal.3gpp.org/Releases?SubTB=537&tbid=535): basis for selecting a frozen Release 19 baseline while considering relevant Release 20 material.
- [ETSI publication of TR 38.901 V19.1.0](https://www.etsi.org/deliver/etsi_TR/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf): an identified Release 19 reference, including calibration procedures in clause 7.8; this link is not a claim that it remains the latest available version at implementation time.
- [Sionna source and license](https://github.com/NVlabs/sionna) and [3GPP antenna/channel model documentation](https://nvlabs.github.io/sionna/phy/api/channel/wireless/3gpp.html): candidate independent numerical reference; pin a specific compatible version when generating fixtures.
- [Sionna PHY abstraction documentation](https://nvlabs.github.io/sionna/v2.2.0/sys/api/sionna.sys.PHYAbstraction.html): candidate offline error-curve and abstraction reference; verify coverage and assumptions for the actual PDSCH operating points.
- [OpenCode CLI documentation](https://opencode.ai/docs/cli/) and [service connection source](https://github.com/anomalyco/opencode/blob/dev/packages/cli/src/services/server-connection.ts): inspiration for one-command automatic shared-server discovery and startup. OpenCode-specific APIs and lifecycle internals are not SLS requirements.
