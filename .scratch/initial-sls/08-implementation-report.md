# Ticket 08 implementation report

Status: **completed and accepted by independent Kimi re-review; parent authorized
the feature commit**. The mandatory stored-getter finding is genuinely resolved;
no mandatory Standards or Spec findings remain. Main integration and verification
remain the parent's responsibility. No later ticket, new review, other-thread or
main modification was performed here. Feature commit subject:
`feat(link): evaluate UMa LOS received power noise and SNR`.

Independent evidence: [accepted Kimi re-review](08-kimi-accepted.txt), copied
verbatim from the parent's supplied `/tmp/sls-ticket08-kimi-accepted.txt`. The
review included parallel Standards/Spec passes and independent targeted execution;
its limits and optional observations are recorded below.

## Baseline and location

- Baseline and pre-commit HEAD: `848f4d34c152931897f00c8fba1c705ad14c2ff1`.
- Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_x4ksgb5k8p-1/system-level-simulator`.
- Coordinator: `thr_zx8cr4r57b`, responsible for sequential tickets 08–16.
- User supplied ticket-07 acceptance, integration and pre-launch full main CI.
- Read AGENTS, CONTRIBUTING, EO/Angry standards, initial specification, ticket 08,
  development/pipeline/smoke guides, accepted element/orientation/array/sweep/UMa
  contracts and reference provenance, current API and separately deferred proposals.
- Ran `mise trust`, `mise install --locked`, `mise run hooks:install`; tools already
  installed. No dependency, timeout, coverage, lint or pipeline policy changed.
- The host sandbox could not initialize its UID map. Repository commands ran with
  approved escalation; this did not block implementation or verification.

## Delivered runtime slice

Public standalone Rust `LinkBudget` composes an accepted `ArrayLink` and immutable
`BudgetRadio`. Antenna and propagation share the same endpoint centers and carrier;
there is no second independently configurable geometry. The UMa path derives
horizontal separation and physical heights above common ground z=0. The private
`ArrayLink::outdoor_path` behavior owns path construction from its own geometry.
`BudgetEvaluation` has one generic evaluation method; `BudgetReport` has one
representation method and a caller-selected associated output type. The core
calculates and validates the complete budget once, then calls the report once.
There is no stored core result object or getter API. The server owns the JSON
representation, while the core remains free of serde, HTTP, job-storage and
terminal dependencies.

`link.uma-los.evaluate`, schema 1, model `uma-los-link-budget`, revision
`uma-los-budget-v1`, is admitted through the existing public HTTP job workflow and
TOML CLI wait/detach. Complete endpoint/radio defaults and provenance are frozen
before execution. The TUI renders aggregate received signal and noise in dBm/W,
SNR dB, separate attenuation/geometry/breakpoint, and each endpoint's element dBi,
array linear power and total dBi. Default UE steering remains explicitly
`local-boresight`; it is not silently aimed at the transmitter.

The server advertises the added workload/revision; runtime OpenAPI JSON and YAML
are semantically identical. Existing workload identifiers, reference versions,
numerical behavior and lifecycle paths remain covered by the full regression run.
No queue, cancel, durability, export, distance sweep or PHY feature is introduced.

## Scientific contract and primary references

[The budget contract](../../docs/science/link-budget-contract.md) was written before
production equations. The independent twenty-case dataset was generated before
those equations. The final null-resolution restriction was added during the
pre-acceptance numerical audit and tested without modifying prior antenna outputs.

Primary sources consulted online on 2026-11-15:

- Accepted TR 38.901 V19.1.0: antenna clauses 7.1/7.3/7.5; UMa Table 7.4.1-1,
  notes 1, 2, 6, 7. Previous accepted version/hash and Sionna evidence retained.
- [ETSI TS 138 104 V19.4.0, 2026-04](https://www.etsi.org/deliver/etsi_ts/138100_138199/138104/19.04.00_60/ts_138104v190400p.pdf),
  5.3.1 Figure 5.3.1-1 and 5.3.2 Table 5.3.2-1.
- [ETSI TS 138 211 V19.3.0, 2026-04](https://www.etsi.org/deliver/etsi_ts/138200_138299/138211/19.03.00_60/ts_138211v190300p.pdf),
  4.2 Table 4.2-1 and 4.4.4.1. These NR documents establish the distinction between
  nominal bandwidth, SCS and RB span; no resource allocation is implemented.
- [BIPM SI defining constants](https://www.bipm.org/en/measurement-units/si-defining-constants):
  k=1.380649e-23 J/K exactly.
- [Analog Devices, System Noise-Figure Analysis for Modern Radio Receivers,
  2013-06-14](https://www.analog.com/en/resources/technical-articles/system-noisefigure-analysis-for-modern-radio-receivers.html):
  fixed 290 K NF reference and equivalent receiver noise temperature.

The reference uses the same explicit rectangular 20 MHz signal integration and
receiver equivalent noise bandwidth. It does not mix nominal 20 MHz signal with
18.36 MHz grid-span noise, or invent PDSCH occupancy. SCS is validated metadata.
Total conducted 46 dBm is across transmit elements before accepted unit-norm
beamforming, not per-element power. Received power adds each endpoint gain and
subtracts UMa attenuation once. Center-path complex phase has unit magnitude and
is absent from this power equation; no duplicated coefficient or N factor occurs.

Noise is input-referred `k*B*(Tsource + 290*(10^(NF/10)-1))`. Configurable source
noise temperature is distinct from receiver physical temperature; fixed NF denotes
fixed receiver-added noise at T0=290 K. Only at reference source temperature does
this simplify to k*T0*B*F. Matched white classical source noise, independent equal
receiver-element noise and unit-norm combining are explicit engineering assumptions.
No universal receiver-physics or NR allocation conformance claim follows.

Support intersects accepted antenna/UMa geometry and frequency bounds. Additional
finite engineering bounds: total conducted [-100,100] dBm, bandwidth [1e6,400e6] Hz,
source [1,2000] K, NF [0,40] dB; SCS 15/30/60/120/240 kHz. The model assumes flat
response at the carrier across the rectangular passband; it does not calculate a
frequency-selective waveform. Antenna exact SI c=299792458 and empirical UMa
rounded c=300000000 remain separately identified in provenance.

Exact numeric zero fails as `zero_array_response`. Nonzero array power <=1e-22
fails as `unresolved_array_response`, using the accepted factor's 1e-11 absolute
resolution instead of reporting roundoff at an analytic null as credible signal.
Resolved near-nulls remain positive without clipping. Underflow/overflow guards
fail explicitly; there is no epsilon gain, fake noise floor, NaN/Infinity or partial
budget JSON. Typed component causes survive in structured public errors, including
unsupported propagation versus invalid input and nested original cause messages.

## Independent numerical evidence

[Reference notes and reproduction](../../docs/science/reference/link-budget/README.md)
record the original analytic generator, CPython 3.12, mpmath 1.3.0 (BSD-3-Clause),
70-digit Decimal propagation and private arbitrary-precision context. No production
formula wrapper supplies expected results. The independent separable Dirichlet
array calculation differs from runtime summation. Existing compatible executed
Sionna 1.2.1 evidence supports overlapping ingredients; no new Sionna budget run
is claimed. No external implementation was copied. Normal Rust runtime/tests are
offline; optional reference tools were isolated in `/tmp/ticket08-reference-env` before the host restart cleared temporary files.
Byte-for-byte fixture reproduction passed before that restart; normal Rust tests
need no external reference environment.

| Scenario                             | Received signal dBm | Noise dBm        | SNR dB          |
| ------------------------------------ | ------------------- | ---------------- | --------------- |
| Reference 35 m, default 4x4/1x1      | -33.847291974933    | -93.964887237588 | 60.117595262655 |
| 1000 m, PL2                          | -65.375842202940    | -93.964887237588 | 28.589045034648 |
| Single transmit element, fixed power | -45.888491801492    | -93.964887237588 | 48.076395436096 |
| +3 dB conducted power                | -30.847291974933    | -93.964887237588 | 63.117595262655 |
| Doubled common bandwidth             | -33.847291974933    | -90.954587280948 | 57.107295306015 |
| Doubled source temperature, NF 7     | -33.847291974933    | -93.174789741063 | 59.327497766129 |
| Explicit UE bearing 180 degrees      | -7.107189137517     | -93.964887237588 | 86.857698100071 |

The default UE's rear element response explains the reference's larger loss.
Other fixed cases cover 559.999/560/560.001 m, pattern rotation, off-steering,
UE arrays, NF=0 and doubled temperature, NF=10, SCS metadata variation, radio
support endpoints and translation. Separate public-core/HTTP tests exercise
invalid bounds, nonfinite inputs, exact zero, unresolved residuals and a finite
resolved near-null.

Measured against all twenty independent cases using the compiled public Rust core:

- Maximum absolute error across attenuation, endpoint element/total gains,
  received dBm, noise dBm and SNR: **1.4210854715202004e-14 dB**; limit 1e-8 dB.
- Maximum relative watt-power error: **2.5421300370744803e-15**; limit 1e-12.
- Maximum absolute endpoint array-power error: **2.220446049250313e-16**; limit 1e-9.
- Actual reference signal: **4.1235456091109615e-7 W**; noise:
  **4.013389186937507e-13 W**; SNR **60.117595262655136 dB**.

The measurement was repeated after the correction and its passing full CI, using
a temporary standalone probe built from the migrated public-core report fixture
and the same immutable reference artifact. All three maxima and the reference
quantities above are unchanged from the reviewed handoff. Probe output is retained
in `target/ticket08-revision-metrics.txt`; repository source was not changed for it. Tolerance rationale is fixed in the scientific contract. These
are adapted deterministic one-link ingredient checks, not official full TR 38.901
clause 7.8 calibration or blanket Release 19 conformance. No Release 20 adoption.

## Acceptance mapping

| Ticket criterion                                                      | Implementation and verification                                                                                                         |
| --------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Compose antenna and propagation once at fixed total power             | Core link derives propagation geometry from the accepted array link; independent single/4x4, off-steering, UE and +3 dB cases           |
| Resolve compatible bandwidth, temperature, NF, units and bounds       | Scientific contract before equations; pinned NR/SI/noise sources; independent bandwidth, source/NF, W/dBm and invalid-range cases       |
| Separate attenuation, endpoint gains, aggregate signal, noise and SNR | Core report contract, server-owned HTTP fields and TUI text with explicit units and conventions                                         |
| Configurable 46 dBm, 20 MHz, 30 kHz, 290 K and 7 dB                   | Resolved defaults and radio input; HTTP variation tests and explicit tiny TOML                                                          |
| No RSRP/SINR claim or double counting                                 | Scientific/prose/OpenAPI definitions and independently derived power budgets                                                            |
| Equivalent core/API/CLI/TUI observations                              | Independent core/HTTP constants; real CLI wait/HTTP envelope equality, detach ID, file snapshot, failed-job monitor and numerical table |
| Tiny coherent smoke                                                   | Actual 35 m TOML/CLI/server result and bounded monitor SNR readiness                                                                    |

Independent Kimi re-review accepted the implementation and substantiated the
criteria above. The ticket's acceptance checkboxes are now checked; main
integration and its verification remain separate parent responsibilities.

## Full final local pipeline

Ran `mise run fmt`, then **complete `mise run ci` after the final correction source,
test and fixture edits**. All eighteen stages passed after the accepted-status edits on 2026-11-15.
The table records `target/ticket08-accepted-ci.log`; following final report
formatting, the same complete pipeline is the commit gate, recorded separately
at `target/ticket08-commit-ci.log`. The feature commit is created only after that
gate succeeds. Neither run overlaps another pipeline or coverage collector.
The earlier infrastructure-interrupted attempt was inspected before a replacement
run: its saved table showed `lint:spelling` failed on a thread-ID prefix in report
prose. Corrected that prose and reran the entire gate without weakening policy.
No failed stage remains.

| Stage            | Result | Seconds |
| ---------------- | ------ | ------- |
| ci:preflight     | PASS   | 0       |
| fmt:check        | PASS   | 0       |
| check            | PASS   | 1       |
| test:smoke       | PASS   | 0       |
| clippy           | PASS   | 0       |
| docs             | PASS   | 0       |
| lint:workflows   | PASS   | 0       |
| lint:shell       | PASS   | 1       |
| lint:spelling    | PASS   | 0       |
| machete          | PASS   | 0       |
| deny             | PASS   | 1       |
| lint:commits     | PASS   | 0       |
| test:unit        | PASS   | 0       |
| test:integration | PASS   | 2       |
| test:e2e         | PASS   | 3       |
| test:doc         | PASS   | 1       |
| coverage         | PASS   | 14      |
| ci:artifacts     | PASS   | 0       |

Tests: **14 smoke, 23 unit, 512 integration, 82 E2E**; all **631** passed again in
the instrumented full run, zero retries/skips. Zero doctests. Focused budget run:
**126 tests passed**, including all **77 public-core budget tests** (the 76
reviewed regressions retained plus the new report-contract regression). Existing
HTTP, CLI wait/detach, snapshots, errors, TUI and smoke regressions all passed.
Thresholds, timeouts and numerical tolerances are unchanged.

Coverage: **2620/2690 lines = 97.3978%**, **279/284 functions = 98.2394%**,
**4148/4392 regions = 94.4444%**; every measured file >=90% lines.
Revised core budget: 90/94 lines (95.7447%), 6/6 functions; server budget: 109/109
lines, 11/11 functions; CLI budget: 29/29 lines, 2/2 functions.
Reports: `target/ci/stages.tsv`, `target/ticket08-accepted-ci.log`,
`target/ticket08-commit-ci.log`,
`target/nextest/{smoke,ci}/junit.xml`, and
`target/coverage/{html/index.html,lcov.info,cobertura.xml,summary.json}`.

## Manual EO and Angry Tests audit

Reviewed separately from automated success:

- Domain objects have private immutable state; constructors bind supplied values
  only. Validation, calculation, serialization and process launch occur in behavior.
- Public core behavior is behind narrow traits, fewer than five methods per object.
  The report port receives validated quantities directly; representation lives at
  the caller boundary and performs no simulation decisions. No setters,
  public mutable domain fields, static utility namespace, registry or cache.
- New server/TUI input/result records are serialization boundaries. Core remains
  free of serde/server/client details. Original typed errors and nested public
  causes remain observable; no swallowed numerical failure or success sentinel.
- Each new test has one assertion expression, a verb-led name and fewer than twelve
  nonblank body lines after rustfmt. Equality assertions expose expected/observed;
  tolerance matchers name expected, observed, units/quantity and tolerance on failure.
  Audited maxima: core budget tests 7 nonblank lines, HTTP budget tests 11,
  E2E budget tests 7. The alternate-report regression uses one direct equality
  assertion with expected and observed output diagnostics.
  Matcher macros contain only observation/assertion mechanics, no hidden process script.
- Independent fixtures do not call production for expected values. Scientific
  quantities are asserted separately; no unrelated Boolean/tuple/JSON assertion bag.
- New process scenarios have a dedicated budget fixture rather than expanding a
  giant scientific switch. Existing owned temporary directories, ephemeral ports,
  validated service handles, RAII cleanup and bounded event readiness are reused.
  No fixed port, arbitrary sleep, unsafe PID cleanup or shared fixture output.
- Removed a duplicate unused array-table branch during audit. Numerical-null
  support rejects unresolved responses rather than clamping accepted antenna output.

The first manual audit missed the stored-result getter violation. Independent Kimi
review identified it; the revision below removes the object and API rather than
renaming getters or wrapping their stored arrays. No exception to EO is claimed.
Independent Kimi re-review verified the correction and accepted it without new
mandatory Standards or Spec findings.

## Independent Kimi finding and revision

Read the complete review supplied by the parent at
`/tmp/sls-ticket08-kimi-review.txt` before the host restart cleared temporary files.
The Spec/scientific pass found no requirement
failure; one mandatory Medium Standards finding identified stored-field getters
on core `BudgetObservation` in violation of EO policy lines 31 and 46–47.

| Review item                                      | Resolution or precise deferral                                                                                                                                                                                                                                                                                                                                                             |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Mandatory stored domain result/getters           | Deleted `BudgetObservation` and `BudgetValues`. `LinkBudget::budget` now evaluates its bound collaborators and passes the validated result once to caller-owned `BudgetReport`. No domain result data bag, getter renaming, array wrapper or standards exemption remains. Server `JsonBudget` constructs actual boundary JSON directly from the report invocation.                         |
| Optional sibling field access/geometry ownership | Path construction now belongs to private `ArrayLink::outdoor_path`, which owns the carrier/positions; the budget no longer accesses those private fields. This does not add a fifth public array method or change accepted validation order. Horizontal/spatial distances are requested once per budget instead of twice.                                                                  |
| Optional positional radio/default clump          | Replaced `values() -> [f64;5]` with named `ResolvedRadio` fields at the actual serde boundary. Each default is defined once; execution resolves once and shares the record with core construction and JSON bandwidth representation.                                                                                                                                                       |
| Optional dead negative array guard               | Removed impossible negative sum-of-squares test. Zero/unresolved checks remain; the remaining array representation guard handles nonfinite values explicitly. Removed the similarly redundant negative test on exponential watt conversion. No support bound or error policy weakened.                                                                                                     |
| Optional shared process-fixture duplication      | Deferred. The getter correction changes no process behavior. Factoring the accepted LOS workflow together with the budget workflow would expand into ticket-07 process fixtures and lifecycle/resource orchestration. Preserve the already-reviewed owned-resource implementation and regressions during this bounded core-interface correction. No new duplication added by the revision. |

Existing accepted antenna/propagation traits still perform their established
validation internally. Cross-model caching or a wider combined array observation
API is deferred because it would expand the accepted workload contracts. This
revision eliminates repeated result computation for multiple result reads by
having a single report call; it does not introduce result caches or interior
mutability. Fixed-sized positional quantity groups remain only as unit-documented
arguments at the core report port, not stored state exposed through getters.

All twenty independent cases, generator, tolerances, model revisions and
public HTTP schema are unchanged. The 76 original core budget tests are retained
and migrated to a test-owned JSON report. Added one public-core regression for an
alternate caller-owned SNR-margin report; its expected value comes from the fixed
independent SNR and a 10 dB requirement. The core's public Rust signature changes
before ticket acceptance; runtime scientific and HTTP/CLI/TUI behavior remains
invariant. The complete post-revision gate above passed all 631 tests.

The reviewed independent fixture content remains unchanged:

- `independent.json` SHA-256: `24d38b6aacf95f16b96637f16de958c328cc4eb4e78bb8795650aac172cfae14`.
- `generate.py` SHA-256: `904ff171680d2392cf31fd45462e271fcb0163f6e62f76c7f47d77aafd66095f`.
- Current YAML/runtime JSON schema equality was checked again; neither schema was
  edited during this correction. Report-field numerical equations, model provenance,
  error categories and server lifecycle code are unchanged by the correction.

The parent subsequently supplied the [accepted re-review](08-kimi-accepted.txt).
The reviewer explicitly confirmed the new design is genuinely EO-compliant:
`LinkBudget` stores bound inputs, computes and validates once, then calls the
caller report once. `JsonBudget` performs mechanical boundary assembly without
scientific recomputation. The report port is not a stored-result collector; core
constructors still bind only, public traits each have one method, and typed causes
remain preserved.

Independent reviewer evidence: 77/77 core budget tests rerun in an isolated target;
the Spec pass also reran 42/42 HTTP budget tests. Both fixture SHA-256 hashes and
OpenAPI YAML/JSON equality were verified, and the 631-test/full-stage artifacts
were inspected. The reviewer did not rerun full `mise run ci` or process E2E/smoke
under its read-only mandate; our complete local gate above supplies that evidence.

No hard new finding remains. The optional once-consumed `EndpointBudget` adapter
is getter-free and local to the server serialization boundary; the reviewer found
it acceptable. Retain it because it names the endpoint JSON assembly and introduces
no numerical state/accessor API in the core. The process-fixture duplication
remains deferred for the scope/resource-ownership reasons recorded above. There
is no standards exemption or weakened scientific gate.

Revision source/test files (relative to the reviewed handoff):

- `crates/sls-core/src/array/budget.rs`
- `crates/sls-core/src/array.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/tests/budget.rs`
- `crates/sls-server/src/workload/array/budget.rs`

Revision prose: this report, ticket/index status, the scientific budget contract,
and the link-budget reference README. The full baseline-to-ticket inventory below
remains accurate. No API-schema, numerical-reference, generator, CLI/TUI, lifecycle,
other-ticket, other-thread or main edits are part of this correction.

## Limits and handoff

One static deterministic outdoor LOS path with the accepted flat-at-carrier scalar
antenna model and fixed polarization. Noise assumptions above are engineering
choices, not waveform receiver simulation. Precision near the explicit null
resolution boundary does not inherit the nominal-case logarithmic error budget.
No distance sweep, interference, fading, PDSCH allocation/TBS/BLER/goodput, queue,
cancel, restart durability or export. No new lifecycle/concurrency/abort/shutdown
semantics. Existing complete regression suites passed.

All files below belong to the accepted ticket-08 feature commit authorized by the
parent. The parent owns main integration and its verification. No genuine blocker
remains; no later ticket is started here.

## Exact changed files

- `.scratch/initial-sls/08-implementation-report.md`
- `.scratch/initial-sls/08-kimi-accepted.txt`
- `.scratch/initial-sls/issues/08-evaluate-received-power-noise-and-snr.md`
- `.scratch/initial-sls/tickets.md`
- `crates/sls-cli/src/budget.rs`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/tests/e2e/budget.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/budget.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-core/src/array.rs`
- `crates/sls-core/src/array/budget.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/tests/budget.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/src/workload.rs`
- `crates/sls-server/src/workload/array.rs`
- `crates/sls-server/src/workload/array/budget.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/http/budget.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/science/link-budget-contract.md`
- `docs/science/reference/link-budget/README.md`
- `docs/science/reference/link-budget/generate.py`
- `docs/science/reference/link-budget/independent.json`
- `docs/science/reference/link-budget/tiny.toml`
- `docs/smoke-tests.md`
