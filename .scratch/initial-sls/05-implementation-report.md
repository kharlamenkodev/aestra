# Ticket 05 implementation report

Status: **completed, locally verified and accepted by independent Kimi review; parent integration pending**.
The parent authorized the Conventional Commits feature commit after acceptance.
The coordinator owns integration, verification on main and subsequent tickets.
No other ticket, review, child thread, main checkout or branch was modified.
`bb status --json` confirms the original parent and automatic completion notifications remain active.

Baseline: `eeaa54b78b797ae26d624e0a0956a243475348bc`, accepted/integrated ticket 04.
Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_eijqxubpge-1/system-level-simulator`.

## Acceptance mapping

| Ticket requirement                                 | Delivered behavior and evidence                                                                                                                                                                                                                                                                                                                                |
| -------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Configurable rectangular arrays at both endpoints  | Public `Panel`, `PositionedArray`, `ArrayLink` and `ArrayResponse`; independently configurable dimensions, wavelength spacing, center positions, existing orientation and scalar element parameters. Defaults resolve to 4x4 gNodeB / 1-element UE. Core and HTTP cases cover distinct endpoint panels.                                                        |
| Explicit steering and phase; fixed conducted power | Centered y–z panels, columns fastest; positive-time, negative-distance center phase; unit-norm Tx weights and Rx combining. Default gNodeB geometric steering, UE local-boresight. Explicit geometric/local-boresight/global-direction choices survive snapshots. Independent amplitude/power/phase/null fixtures distinguish N power from an N-squared error. |
| Complete public runtime slice                      | `antenna.array.evaluate`, schema 1, model `3gpp-array`, revision `tr38901-19.1.0-array-v1`; strict admission, immutable resolved inputs and convention provenance, meaningful structured failures, existing HTTP lifecycle, TOML CLI wait/detach and actual monitor inspection.                                                                                |
| Separate element/array/phase observations          | Endpoint local scalar angles/gain, complex array factors, linear array power gains, wavelength and physical spacing, direct-path phase matrix [UE][gNodeB], complex antenna-only coefficient. No fabricated combined phase angle at a null.                                                                                                                    |
| Independent numerical evidence                     | 37 public-core tests, with analytic/radical constants independent of production calculations; pinned mpmath expression evaluations executed. Transport comparisons are a separate suite and are not scientific oracles.                                                                                                                                        |
| References and complete pipeline                   | Official Release 19 PDF inspected and hashed; Sionna pinned with exact overlap, ordering mapping, license and distance-phase discrepancy documented. All 18 final CI stages passed.                                                                                                                                                                            |

## Scientific contract and reference provenance

[Array contract](../../docs/science/array-contract.md) was pinned before numerical implementation.
It incorporates the accepted element/orientation contracts without changing their equations,
standalone pole policy, angle ranges or revision identifiers.

Primary source: [ETSI TR 138 901 V19.1.0 (2025-10), Release 19](https://www.etsi.org/deliver/etsi_tr/138900_138999/138901/19.01.00_60/tr_138901v190100p.pdf).
Downloaded PDF SHA-256:
`9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
Clauses 7.1.1–7.1.3 supply the existing coordinates/rotations; 7.3.0/Figure 7.3-1
and Table 7.3-1 supply rectangular panels and the scalar pattern; 7.3.1 equation
(7.3-1) supplies the normalized steering precedent; 7.5 equation (7.5-29)
supplies LOS distance/spatial phases. The official LOS equation was visually inspected.
No Release 20 material or complete-channel conformance claim is adopted.

The scalar plane-wave adaptation uses exact SI c = 299792458 m/s and lambda=c/f.
Positions are panel centers in global metres. Rows increase local z; columns increase local y;
local +x is boresight. Geometry uses opposite endpoint look vectors and the existing intrinsic
z-y-x transform. The negative distance phase is computed separately from element offsets,
with cycle reduction before trigonometry; no subtraction of nearly equal element-path distances
is used. Centering fixes reference origin. Origin changes can introduce a common phase;
relative element phases remain observable, and joint translation preserves these results.

Total conducted transmit power is external to this antenna-only coefficient. Unit-norm Tx
weights keep its input fixed as N changes; coherent amplitude is sqrt(N), power N. Rx combining
also has unit norm and coherent N power gain. Element dBi values convert to amplitude with
10^(gain/20), while array power is squared complex magnitude. No distance attenuation is
invented. The coefficient must not be interpreted as received power or SNR.

Engineering support bounds are labeled explicitly: dimensions 1–8 each, spacing [0.1,1]
wavelengths, carrier [0.5e9,100e9] Hz, each global coordinate [-10000,10000] m,
center distance [1,20000] m, plus distance >= 2*(sum of panel diagonal apertures)^2/lambda.
These are finite computational/far-field support choices, not additional 3GPP applicability claims.
Coincident/nonfinite/out-of-range inputs fail clearly. Only matched scalar single polarization
exists; orientation slant rotates geometry without polarized-field projection.

Sionna v1.2.1, commit `20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`, Apache-2.0,
was inspected online, **not executed**. Its scalar element and endpoint spatial-offset terms
overlap. Its panel order is columns first with rows toward -z: our (r,c) maps to its
(R-1-r)+c*R. Its LOS implementation uses positive distance phase, differing from the official
negative sign. Spatial comparisons must remove center phase and align indexing; whole-coefficient
agreement is not claimed. Its polarized field calculation is outside our scalar overlap.
No Sionna code or dataset was copied. Links to exact source/license versions are in the contract.

## Independent numerical evidence

Expected scientific values do not call the Rust engine or its transforms. Analytic limits include
single-element factor 1, coherent 4x4 amplitude 4/power 16, centered half-wave pair nulls,
quarter-wave distance phase -pi/2, and opposite receive offset sign. A half-direction-cosine pair
has factor 1; the existing independently multiplied compound (30,30,30) matrix has local
vector (3/4,-sqrt(3)/8,5/8). From that radical vector:

- Two-column factor sqrt(2)*cos(pi*sqrt(3)/16) = 1.3332152181887326.
- Positive-y element phase -pi*sqrt(3)/16 = -0.34008738079391585 rad.
- Two boresight element coefficient power 10^(16/10) = 39.81071705534973.
- Both coherent 4x4 endpoint panels multiply that power by 256: 10191.54356616953.
- At the maximum 20000 m / 100 GHz, principal center phase is 0.603418009788343 rad.

mpmath 1.3.0 (BSD-3-Clause), 70 decimal digits, was executed through external
`uv run --with mpmath==1.3.0 python` for these independent expressions. The contract records
expressions, precision, rounded constants and provenance. It introduces no runtime or offline-test
Python requirement. An early compound fixture decimal typo was corrected from that independent
expression evaluation, without changing tolerances.

Acceptance tolerances were fixed before equations: 1e-10 degrees, 1e-9 dB for oriented elements;
1e-11 for local complex array components; 1e-9 absolute endpoint array power; 2e-7 for default-element
full coefficients and phase phasors across supported center distances, with amplitude scaling
specified for other element gains. Coefficient-power fixtures use absolute 2e-7 for squaring error.
No relative-error rule is used at zeros. The bounded cycle count motivates the center-phase budget.
Cases exercise nulls, off-boresight steering, compound orientation, ordering, receive sign, common
translation, common-phase power invariance and maximum distance/carrier. HTTP comparisons establish
consistency with the core separately from independent physics fixtures.

## Runtime and failure behavior

The new workload adapter is separate from existing element/endpoint adapters. Every admitted job
freezes complete patterns, orientations, panel dimensions/spacing ratios, steering modes/explicit
angles, positions, carrier and revision. Successful observations add wavelength and physical spacing.
No invalid geometry gets invented derived results. Replayed snapshots reproduce configuration,
provenance and observations in three focused HTTP checks.

Unsupported schema/model/revision/polarization, malformed dimensions, incomplete steering,
nonfinite wire numbers and unknown steering fields fail admission with existing structured 422
`invalid_configuration`. Finite invalid physical inputs become failed `invalid_array_input` jobs
with field/value/range and no result. Existing element/endpoint error categories remain intact.
The serde_json `float_roundtrip` feature preserves exact binary64 values through records and HTTP;
without it the new phase-matrix consistency checks revealed last-bit parsing drift. No dependency
version, lockfile, runtime Python, numerical default workaround or tolerance relaxation was added.

The actual CLI exercises wait, detached ID return, HTTP result equivalence and post-TOML-edit
snapshot preservation. The actual monitor displays array dimensions, electrical steering, linear
array power, local element gain/angles, antenna-only complex coefficient and phase matrix.
The one new smoke observation uses a real 2x2 / 1-element link with quarter-wave center phase,
checking imaginary coefficient -12.619146889603866 within 2e-7. Workflow assertions remain separate.
Existing lifecycle/discovery/concurrency/client-abort regressions remain enabled and passed.

## Final local validation

Setup: `mise trust` and `mise run hooks:install`; pinned tools were already available.
Ordinary sandbox launch failed with a bwrap uid-map permission error, so authorized commands used
escalated execution in this worktree. A later automatic approval-service usage-limit failure
briefly blocked a read-only evidence command; after continuation the command succeeded.
No approval bypass was used.

After the final test edit: `mise run fmt`, then complete **`mise run ci` passed all 18 stages**.
No pipeline/coverage collectors overlapped. Earlier runs stopped at rustdoc notation and Clippy's
excessive-precision literal check; both were corrected and the entire pipeline rerun. A subsequent
manual test-body audit shortened one test and was followed by this final full run. No checks,
coverage requirements, timeouts or dependencies gates were weakened. Only reporting prose changed
following the final run; applicable formatting/spelling checks cover that prose.

| Stage                                                   | Final result               |
| ------------------------------------------------------- | -------------------------- |
| ci:preflight, fmt:check, check                          | PASS                       |
| test:smoke                                              | PASS: 11 tests, 0 skipped  |
| clippy, docs, lint:workflows, lint:shell, lint:spelling | PASS                       |
| machete, deny, lint:commits                             | PASS                       |
| test:unit                                               | PASS: 23 tests, 0 skipped  |
| test:integration                                        | PASS: 243 tests, 0 skipped |
| test:e2e                                                | PASS: 64 tests, 0 skipped  |
| test:doc                                                | PASS                       |
| coverage                                                | PASS: 341 tests, 0 skipped |
| ci:artifacts                                            | PASS                       |

Coverage: **1750/1808 lines = 96.7920%; 195/199 functions = 97.9899%;
2856/3064 regions = 93.2115%**. Minimum per-file lines: **90.2439%**.
New core array file: 100% lines/functions, 94.1392% regions. New server array adapter:
100% lines/functions, 98.4848% regions. Thresholds remain 95/95/90 and 90% per-file lines;
100 ms fast / 2 s smoke / 60 s E2E timeouts remain unchanged.

Artifacts: `target/ci/stages.tsv`, dedicated smoke and instrumented CI JUnit XML,
`target/coverage/summary.json`, LCOV, Cobertura and HTML reports. Final full log:
`/tmp/t05-ci-final.log` (pre-review); post-acceptance full rerun: `/tmp/t05-ci-accepted.log`. Stage durations are recorded in the TSV; all stages are PASS.

## Manual EO / Angry Tests audit

Core constructors bind only; entities keep private immutable state. The core is independent of
serde, HTTP, server, CLI and terminal details. `ArrayResponse` has four behavioral methods;
public inherent methods are constructors. No mutable domain registry/cache, getter/setter API,
utility namespace, sentinel absence, swallowed numerical failure, downcast or test seam was added.
Private helpers compute behavior on their encapsulated panel/link/antenna collaborators. Existing
coordinate computation is reused directly rather than copied as a second transform.
Transport records/serialization remain at the server boundary. Numerical integer conversions use
bounded u32-to-f64 conversion, and validation precedes dimension multiplication/evaluation.

New tests use one assertion expression per verb-led test with meaningful expected/observed diagnostics.
Scientific fixtures and HTTP consistency fixtures remain separate. Scalar measurement fixtures own
observations; tests do not hide procedural setup scripts. No unrelated tuple/conjunction/JSON bags
were added to satisfy assertion count. Source-body size audit found no new test at or above twelve
nonblank body lines after formatting; generated test templates are also short. Existing owned
server/process fixtures retain private temporary directories, ephemeral ports, bounded event waits
and RAII cleanup on failure; no arbitrary sleeps were introduced. This is the implementer's manual
audit, separate from the accepted independent Kimi review recorded below.

## Limits and deferred scope

The supported model is one static, far-field, matched scalar-polarization antenna response.
Near-field geometric element distances, propagation path loss, signal/noise/SNR, PDSCH, sweeps,
queue/cancel, durability and exports are not implemented. UE steering defaults remain explicit
local-boresight; ideal gNodeB steering never implies automatic UE mechanical or scalar-pattern steering.
Results remain boot-local under the accepted lifecycle. No full TR 38.901 calibration claim follows.
Ticket/index acceptance checkboxes are now complete following independent acceptance.
The parent authorized the feature commit through the installed hook.

## Independent review and verification limits

Accepted review: [05-kimi-accepted.txt](05-kimi-accepted.txt), originating from
`/tmp/sls-ticket05-kimi-accepted.txt`, supplied by the coordinating parent.
The parent confirmed acceptance with no mandatory Standards or Spec findings.
The reviewer performed two direct passes, not two separate parallel reviewers.
The reviewer inspected the full diff/untracked files, official PDF hash and array equations,
pinned Sionna source, analytic fixtures, CI log, stage TSV and coverage artifacts.
CI was not rerun by that reviewer. Sionna was inspected, not executed; 70-digit mpmath
provenance was not re-executed by the reviewer, who independently re-derived the constants
in double precision. Historical process claims cannot be verified from the source tree.

Optional observations remain documented limits, not required feature expansion:
JSON job-record boundary error selection compares the kind string; coefficient evaluation
recomputes geometry/factors; and there is no dedicated HTTP assertion of the omitted UE
panel's 1x1 default (the real smoke coefficient exercises that default). None is a confirmed
Standards or Spec violation. No implementation changes followed acceptance.

After the final acceptance/status edits, formatting, spelling and the complete local CI
pipeline are rerun before the authorized commit. The final handoff records its result and
commit hash; the current metrics above are the verified pre-review full-run evidence.

## Exact changed files

Paths below are relative to the worktree stated above.

- `.scratch/initial-sls/05-implementation-report.md`

- `.scratch/initial-sls/05-kimi-accepted.txt`

- `.scratch/initial-sls/issues/05-evaluate-normalized-array-beamforming.md`

- `.scratch/initial-sls/tickets.md`

- `Cargo.toml`

- `crates/sls-cli/src/monitor.rs`

- `crates/sls-cli/tests/e2e/arrays.rs`

- `crates/sls-cli/tests/e2e/main.rs`

- `crates/sls-cli/tests/smoke/main.rs`

- `crates/sls-cli/tests/support/arrays.rs`

- `crates/sls-cli/tests/support/mod.rs`

- `crates/sls-core/src/array.rs`

- `crates/sls-core/src/lib.rs`

- `crates/sls-core/src/orientation.rs`

- `crates/sls-core/tests/array.rs`

- `crates/sls-server/src/jobs.rs`

- `crates/sls-server/src/service.rs`

- `crates/sls-server/src/workload.rs`

- `crates/sls-server/src/workload/array.rs`

- `crates/sls-server/tests/http.rs`

- `crates/sls-server/tests/http/arrays.rs`

- `docs/api/implemented-openapi.json`

- `docs/api/openapi.yaml`

- `docs/api/server-api.md`

- `docs/development.md`

- `docs/science/array-contract.md`

- `docs/smoke-tests.md`
