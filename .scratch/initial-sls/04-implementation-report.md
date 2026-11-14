# Ticket 04 implementation report

Status: **completed, locally verified and accepted by independent Kimi re-review; parent integration pending**.
The parent authorized the Conventional Commits feature commit after acceptance.
No other ticket, review, child thread or main change was started.
The parent relationship and automatic completion notification were verified with `bb status --json`.
The coordinator owns integration, verification on main and subsequent tickets.

Baseline: `061ccb201525764afedc572dbd7f231aa7a7bf03` (accepted/integrated ticket 03).
Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_cw2b24bt2g-1/system-level-simulator`.

## Delivered runtime slice and acceptance mapping

- Coordinate contract: [orientation-contract.md](../../docs/science/orientation-contract.md)
  pins sources, axes, handedness, spherical mapping, degrees/radians, intrinsic rotation order,
  signs, accepted ranges, identity defaults, endpoint look directions and singularity policy.
  It was recorded before coordinate implementation, including numerical tolerances and radical
  fixture derivations. Both endpoints use the same `Antenna`, `Orientation`, `Element` behavior.
- Public numerical contract: dependency-free core `OrientedLink` implements `EndpointResponse`.
  Input is a global gNodeB-to-UE unit-ray direction and two independent antenna configurations.
  Result is gNodeB then UE local zenith/azimuth/gain. UE evaluates the opposite look ray, without
  steering. Construction only binds immutable collaborators; numerical validation occurs at evaluation.
- Job/configuration contract: schema 1 `antenna.endpoints.evaluate` adds per-endpoint optional complete
  orientation and element-parameter blocks. Required `gnb` and `ue` objects may be empty to select
  defaults. Omitted/null orientations resolve to identity independently; patterns use existing defaults.
  `polarization` resolves to `matched-single`. Unsupported polarization, revision, shape, missing
  members and unknown fields fail admission with structured 422 errors.
- Results and interpretation: each endpoint reports local degree angles and scalar dBi gain.
  The observation also retains the global submitted ray and both global look directions.
  Admission freezes both complete endpoint configurations, model revision and source/convention
  provenance. Replay and post-file-edit checks preserve snapshots and numerical results.
- Runtime workflow: the existing HTTP job routes, TOML CLI wait/detach commands and actual monitor
  render the new workload. The monitor distinguishes gNodeB/UE, global propagation and local angles
  with units and matched polarization. The small smoke job yields gNodeB 5 dBi, UE 8 dBi.
- Scientific failures: finite out-of-range geometry becomes failed `invalid_element_input`, naming
  the invalid field/value/range with no result. Nonfinite wire inputs fail decoding/admission; TOML
  NaN/Infinity represented as JSON null receives 422, not an invented numerical result.
- Existing behavior: standalone local element workload/revision/equation/pole semantics remain intact.
  Existing discovery, concurrency, aborted-client completion, health/reuse, shutdown, structured errors,
  scalar CLI/TUI and immutable-record regressions remain enabled and passed.

## Numerical sources and independent evidence

Official primary source: [ETSI TR 138 901 V19.1.0 (2025-10), Release 19](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf).
The downloaded PDF SHA-256 is
`9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
Clauses 7.1.1–7.1.3, Figures 7.1.1/7.1.3-1 and equations (7.1-1)–(7.1-8)
pin coordinates/rotation; 7.3.0 Table 7.3-1 pins the unchanged scalar pattern;
7.5 Step 1(c,e) distinguishes endpoint arrival/departure and orientation.
Official PDF text, including the forward/reverse matrices, was fetched and inspected directly.
Reproduction commands and independent decimal evaluation code are in the scientific contract.
No relevant reason required a different baseline, and no Release 20 change was adopted.

The independently hand-multiplied compound matrices yield:

| Orientation (bearing,downtilt,slant) deg | Global direction (zenith,azimuth) deg | Independent local vector  | Expected local angles deg               | Gain dBi           |
| ---------------------------------------- | ------------------------------------- | ------------------------- | --------------------------------------- | ------------------ |
| (30,30,30)                               | (90,0)                                | (3/4,-sqrt(3)/8,5/8)      | (51.31781254651056,-16.102113751986015) | 3.0137097463608246 |
| (45,30,60)                               | (90,45)                               | (sqrt(3)/2,sqrt(3)/4,1/4) | (75.52248781407008,26.56505117707799)   | 5.400330499972955  |

mpmath **1.3.0**, 70 decimal digits, was executed in an external temporary virtual environment to
round the independent radical expressions to binary64 constants. It is not a Cargo, test execution
or runtime dependency; no external implementation or licensed dataset was copied. mpmath uses
BSD-3-Clause. Existing pinned Sionna v1.2.1/Apache-2.0 source assessment remains inspection-only:
**Sionna was not executed**. No production transform generated numerical expectations.
The old HTTP scalar equivalence fixture now uses independent analytical 2 dBi rather than invoking
production core as its expected value. CLI/HTTP equality and replay checks establish transport and
snapshot consistency; they are not presented as independent scientific oracles.

Tolerances fixed before implementation: absolute **1e-10 degrees**, **1e-9 dB** for oriented reference
fixtures. Binary64 trig and bounded matrix arithmetic motivate the angle budget; the default-pattern
derivative bound below 3 dB/degree motivates the gain budget. The wider configurable envelope's
worst derivative is separately explained without claiming a universal error bound at singularities.
`atan2(hypot(x,y),z)` avoids acos amplification. Local horizontal radius <=32 binary64 epsilon
selects the canonical pole meridian; tests bracket this policy with 1e-14 and 1e-12 degree inputs.
Local output seam is [-180,180); both input seam representations remain accepted.
This is a project numerical convention, not official full-channel calibration or a conformance claim.

There are **41 new core tests** covering identity, explicit UE facing/rear, both downtilt signs,
slant, two genuine compound rotations, the same compound behavior at UE, opposite compound rays,
seams, global/local/near poles, pole threshold, inclusive orientation limits, customized pattern,
and nonfinite/out-of-range inputs. **29 new HTTP tests** exercise independent geometry constants,
range failures, null nonfinite representation, incomplete/unknown input, unsupported polarization/
revision, independent endpoint patterns, resolved defaults, global look directions, provenance and replay.
**Three rendering integration tests**, **one compiled oriented smoke** and **eight compiled oriented E2E tests** complete
the 82-test increase from the 192-test baseline to 274. The seven focused E2E tests added during
review correction separate result equality, immutable input, process success, global/local rendering
and displayed UE gain from the smoke contract.

## Final local validation

Setup completed: `mise trust`, `mise install --locked` (all pinned tools already installed),
`mise run hooks:install`. No dependency, lockfile, tool pin, threshold or pipeline change was needed.
The environment's ordinary shell sandbox failed to start with a uid-map permission error;
commands ran through approved escalated execution in this same worktree.

After the final source/test edit: `mise run fmt`, then **complete `mise run ci` exited 0**.
No pipeline or coverage collectors overlapped. An earlier run stopped at `lint:spelling` on the
coordinator's opaque ID in a progress note; the wording was corrected and the whole gate rerun.
The first correction run stopped at `test:e2e`: a new literal UE angle text expectation incorrectly
assumed exact zero/90 despite trig roundoff. The observation now parses displayed degree values and
uses the already pinned 1e-10-degree tolerance; the next complete gate passed. No test was retried
without a corrective edit, and no scientific tolerance or pipeline gate was widened.

| Stage            | Final result                                |
| ---------------- | ------------------------------------------- |
| ci:preflight     | PASS                                        |
| fmt:check        | PASS                                        |
| check            | PASS                                        |
| test:smoke       | PASS: 10/10, 0 skipped                      |
| clippy           | PASS                                        |
| docs             | PASS                                        |
| lint:workflows   | PASS                                        |
| lint:shell       | PASS                                        |
| lint:spelling    | PASS                                        |
| machete          | PASS                                        |
| deny             | PASS                                        |
| lint:commits     | PASS; history before feature commit         |
| test:unit        | PASS: 23/23, 0 skipped                      |
| test:integration | PASS: 181/181, 0 skipped                    |
| test:e2e         | PASS: 60/60, 0 skipped                      |
| test:doc         | PASS: 0 doctests in each crate              |
| coverage         | PASS: 274/274 instrumented tests, 0 skipped |
| ci:artifacts     | PASS                                        |

Coverage: **1410/1468 lines = 96.0490%**, **157/161 functions = 97.5155%**,
**2307/2486 regions = 92.7997%**. Every measured file exceeds 90% lines (minimum 90.2439%).
New core orientation and server workload files each have 100% measured lines/functions/regions.
The unchanged limits remain 95% total lines/functions, 90% regions and per-file lines;
100 ms fast, 2 s smoke and 60 s E2E per-test limits, zero retries, all retained.

Local evidence: `target/ci/ticket04-accepted-final.log` (acceptance-status finalization run),
`target/ci/ticket04-rereview-final.log` (corrected implementation run),
`target/ci/ticket04-final.log` (pre-review run), `target/ci/stages.tsv`,
`target/nextest/smoke/junit.xml`, `target/nextest/ci/junit.xml`,
`target/coverage/summary.json`, `target/coverage/lcov.info`,
`target/coverage/cobertura.xml`, `target/coverage/html/index.html`.
The runtime serves the checked-in JSON artifact directly; a separate parse compared OpenAPI YAML
and JSON for exact document equality. `git diff --check` passed. Final report/progress edits are
prose-only and receive formatting/spelling checks after the full code gate.

## Separate manual standards audit

EO: reviewed every new type and changed behavior independently of Clippy/coverage. Core direction,
orientation, antenna and link represent immutable entities with private state. Primary constructors
only bind supplied values. Public core behavior is the one-method `EndpointResponse` trait;
server evaluation has three methods, pattern/endpoint traits two each, HTTP test observation four,
rendering one. No new object has five public behavioral methods. There are no public domain fields,
getters/setters, stateless utility namespaces, static domain behavior, mutable caches, sentinels,
downcasts, swallowed numerical failures or test-only production seams. `Parameters::Clone` preserves
encapsulation while reusing the unchanged element. Serialization-only records remain in the server.
Numerical core has no server/HTTP/TUI/serde dependency. Workload dispatch uses its two explicit
supported wire variants; defaults/pattern conversion are shared instead of duplicated job branches.

Angry Tests: new test bodies are verb-named and each contains one assertion expression, below twelve
nonblank body lines after rustfmt. The original implementation audit missed the combined oriented smoke assertions; Kimi identified
that violation. Corrected assertions now compare one endpoint response/failure, one completed gain,
one displayed spherical direction or one specific transport/process/rendering contract,
with direct expected/observed diagnostics and the existing numerical tolerances. Their internal local
bindings prepare named observations, not hidden test scripts. Independent scientific fixtures contain
analytic constants, while transport equivalence is labeled separately. New HTTP fixtures own private
project/runtime directories and joined servers via the existing RAII owner. New process fixtures reuse
owned runtime/project/process-group/service-handle cleanup; bounded readiness events and output-channel
completion propagate failures without arbitrary sleeps. Fixture constructors only bind. Endpoint
fixtures live separately from the old large scenario match. No existing regression was removed,
ignored, weakened or serialized to hide races. No known new EO/Angry Tests violation remains;
independent Kimi re-review subsequently accepted both Standards and Spec axes, with no open or new mandatory findings.

## Kimi issue-to-fix mapping and re-review handoff

Read the completed `/tmp/sls-ticket04-kimi-final.txt` and coordinator-preserved summary in full.
A local copy of the completed report, with its opaque coordinator identifier omitted for spelling checks,
is [04-kimi-review.txt](04-kimi-review.txt).
Kimi found **Standards: one Medium mandatory finding; Spec: zero mandatory findings**.
The initial review path temporarily contained only `(no output)`; the parent supplied the completed
report before this handoff. This first report preceded acceptance; the subsequent accepted re-review is recorded below.

| Finding                                                                                                                   | Correction                                                                                                                                                                                                                                                                                                | Regression evidence                                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `assert_oriented_workflow!` conjoined six independent contracts with aggregate diagnostics, contrary to Angry Tests 33–35 | Removed that macro. Smoke now observes only the completed compiled-job gNodeB gain and compares it to 5 dBi within the unchanged 1e-9 dB tolerance. Its fixture returns before HTTP comparison, TOML editing or monitor inspection.                                                                       | `completes_an_oriented_endpoint_job_with_an_off_boresight_gain`                                                                                                                                                                    |
| Preserve CLI/HTTP agreement separately                                                                                    | A focused E2E observation returns the actual full CLI result and full external HTTP result. The test directly compares those two responses, rather than verdict flags.                                                                                                                                    | `returns_the_same_oriented_result_through_cli_and_http`                                                                                                                                                                            |
| Preserve immutable input separately                                                                                       | A focused E2E observation edits TOML, rereads the job, and directly compares the entire resolved configuration with the pre-edit snapshot.                                                                                                                                                                | `preserves_the_complete_oriented_input_after_the_toml_file_changes`                                                                                                                                                                |
| Preserve process success separately                                                                                       | A focused E2E observation reports the actual wait-mode exit code, compared directly with zero. Existing detach and lifecycle tests remain.                                                                                                                                                                | `exits_successfully_after_waiting_for_an_oriented_job`                                                                                                                                                                             |
| Preserve real monitor rendering separately                                                                                | Individual E2E tests inspect global direction text, gNodeB local direction, UE local direction and UE gain. Degree/gain text is parsed as observations and checked with existing 1e-10-degree/1e-9-dB tolerances. The integration rendering tests retain complete deterministic result-text expectations. | `renders_the_oriented_global_direction_in_the_running_monitor`, `renders_the_gnodeb_local_direction_in_the_running_monitor`, `renders_the_ue_local_direction_in_the_running_monitor`, `renders_the_ue_gain_in_the_running_monitor` |

EO correction audit: `EndpointWorkflow` and new `LocalDirection` have private bound state;
constructors only bind, and their public behavior is behind one-method traits. The latter represents
one observed monitor direction with degree-unit parsing and preserves parse failures. Existing RAII
runtime/project/process/server ownership remains intact. Each focused test launches independent owned
resources. No production behavior, numerical source, model, dependency or gate changed in this fix.

Angry Tests correction audit: all corrected/new test bodies have one assertion expression and at most
11 nonblank lines after rustfmt. The smoke has a single scalar comparison with actual/expected units
and tolerance diagnostics. One spherical direction's two coordinates are checked as one geometric
observation, not as unrelated contracts. CLI/HTTP and snapshot equality compare one specific response
contract each; neither packs unrelated verdicts into a tuple or JSON equality. New helper macros bind
observations before one direct assertion and contain no resource scripts. Monitor failures expose
actual text or parsed observed values. Neither 5 nor 8 dBi is asserted with exact floating equality.

Optional review observations remain limitations, not expanded scope: tuple/array data clumps;
scenario-based test fixture selection (now selects focused observations); non-endpoint ResultTable
fallback to scalar rendering; and `invalid_element_input` naming for orientation errors.
Kimi's own verification limits remain in its report: no fresh primary PDF hash or pipeline rerun;
this implementation's final local rerun is separate evidence. The correction was subsequently accepted
by Kimi re-review; the original finding and its resolution are retained here for traceability.

## Accepted independent re-review and commit handoff

The parent confirmed independent Kimi re-review acceptance and explicitly authorized the feature
commit. Read the full [accepted report](04-kimi-accepted.txt): prior F1 is resolved, with **zero open
and zero new mandatory Standards or Spec findings**. Seven focused E2E checks preserve the old smoke
regression intent. Production source remained unchanged during the correction and acceptance rounds.
All checklist items are accepted; parent integration and main verification remain pending.

The final acceptance-status edits are followed by formatting, spelling and a complete `mise run ci`
rerun before committing. The table above records its 18 stages and unchanged 274-test/coverage
metrics; its raw log is `target/ci/ticket04-accepted-final.log`. The Conventional Commits hook remains
active for the authorized feature commit; final commit identity and clean-worktree observation are
reported to the parent after creation rather than embedded recursively in this report.

Optional observations remain intentionally unchanged: tuple/array groupings, scenario-string fixture
dispatch, scalar rendering fallback, orientation errors named `invalid_element_input`, and the
documented input-inclusive global seam. The reviewer did not rerun the pipeline or re-hash the PDF;
it inspected the corrected log and independent derivations. Sionna remains inspection-only.
Acceptance does not turn those verification limits into executed reference-tool evidence or imply
integration on main. No later ticket or thread was started.

Finalization-only files are the ticket status, index, this report, `docs/api/server-api.md` and the
new `.scratch/initial-sls/04-kimi-accepted.txt` acceptance evidence. No runtime/test/tooling change
was needed after re-review acceptance.

Files changed specifically for this correction (relative to the first ticket04 handoff):

- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-cli/tests/support/endpoints.rs`
- `docs/smoke-tests.md`
- `.scratch/initial-sls/04-implementation-report.md`
- `.scratch/initial-sls/04-kimi-review.txt` (new preserved review evidence)
- `.scratch/initial-sls/issues/04-evaluate-oriented-endpoint-antennas.md`
- `.scratch/initial-sls/tickets.md`

## Exact changed files

Production:

- `crates/sls-core/src/lib.rs`
- `crates/sls-core/src/orientation.rs` (new)
- `crates/sls-server/src/lib.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/workload.rs` (new)
- `crates/sls-server/src/service.rs`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`

Tests and owned fixtures:

- `crates/sls-core/tests/orientation.rs` (new)
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/support/mod.rs`
- `crates/sls-server/tests/support/endpoints.rs` (new)
- `crates/sls-cli/tests/monitor_contract.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-cli/tests/support/endpoints.rs` (new)

Contracts, evidence and progress:

- `docs/api/server-api.md`
- `docs/api/openapi.yaml`
- `docs/api/implemented-openapi.json`
- `docs/science/element-contract.md`
- `docs/science/orientation-contract.md` (new)
- `docs/development.md`
- `docs/smoke-tests.md`
- `.scratch/initial-sls/issues/04-evaluate-oriented-endpoint-antennas.md`
- `.scratch/initial-sls/tickets.md`
- `.scratch/initial-sls/04-implementation-report.md` (new)
- `.scratch/initial-sls/04-kimi-review.txt` (new)
- `.scratch/initial-sls/04-kimi-accepted.txt` (new)

## Limits and deferred work

Only ticket 04 is implemented. No automatic UE steering, cross polarization, electric-field transport,
array beamforming, path attenuation, sweeps, queue/cancel, durable results, export or PHY is added.
Results still have the existing boot-local lifetime. Local pole canonicalization is explicit and
intentionally separate from standalone explicit-angle pole evaluation. The tests validate analytical
endpoint gains, not an official full-channel calibration. Sionna has not supplied executed references.
Existing unrelated optional ticket03 review observations (query parsing, damaged-record panic,
listing ties, permissive Job record schema) were not expanded into extra feature work.
Independent acceptance and commit authorization are recorded above. No main modification or
integration is claimed; the parent owns both integration and subsequent work.
