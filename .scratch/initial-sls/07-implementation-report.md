# Ticket 07 implementation report

Status: **completed and accepted by independent Kimi re-review; parent authorized
the feature commit**. Main integration and verification remain the parent's
responsibility. No ticket 08–16 implementation, other-thread work, main edit or
commit was performed here. Commit subject:
`feat(propagation): evaluate deterministic UMa LOS path loss`.

Independent evidence: [initial Kimi review](07-kimi-review.txt) and
[accepted Kimi re-review](07-kimi-accepted.txt). The sole mandatory diagnostic
finding is resolved; no mandatory Standards or Spec items remain open.

## Baseline and location

- Baseline and pre-commit HEAD: `32775e36925cd8fe727c10095981ef02a77c0ba6`.
- Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_v5va5f8ftr-1/system-level-simulator`.
- User supplied ticket-06 acceptance/integration and pre-launch full main CI evidence.
- Read AGENTS, CONTRIBUTING, both design/test standards, initial specification,
  development/pipeline/smoke guides, ticket 07, accepted element/orientation/array/
  sweep science, pinned reference provenance and current versus future API documents.
- Ran `mise trust`, `mise install --locked`, `mise run hooks:install`. All pinned
  tools were installed already. No dependencies, checks, thresholds or timeouts changed.

## Delivered behavior and scientific decisions

Public Rust core `UmaLos` composes immutable `LosGeometry` and explicit `Carrier`.
`Propagation` has four behavioral methods: attenuation, resolved distances,
breakpoint and branch. The core imports no serde, HTTP, server or client detail.
Horizontal versus spatial distance and Hz versus GHz are explicit enum choices.
Constructors bind only; validation occurs on evaluation. Invalid physical inputs
and unsupported model-domain inputs have distinct typed causes.

Server workload `propagation.uma-los.evaluate`, schema 1, model `3gpp-uma-los`,
revision `tr38901-19.1.0-uma-los-v1`, retains explicit input units/geometry and
resolves the revision before immutable admission. Provenance retains clauses,
effective environment height, speed convention, deterministic outdoor LOS and
shadow-fading policy. HTTP results, CLI wait/detach and TUI scalar inspection all
use the existing job lifecycle. The TUI labels propagation attenuation separately
from antenna gains. Existing antenna/angular jobs and lifecycle mechanisms remain
covered by the complete regression suites.

The primary [scientific contract](../../docs/science/uma-los-contract.md) was
written before production equations. Official ETSI TR 138 901 **V19.1.0**
(2025-10), Release 19, was downloaded and visually checked at printed pages 36/38:
clause 7.4.1, Table 7.4.1-1 UMa LOS row, notes 1/2/6/7. Its SHA-256 matches the
accepted baseline: `9de0323bb18c0efafbb30e9f3e96292534e3b6c23cc6913e68c1bf05ce9b5c72`.
No latest-version, Release 20 adoption or full-conformance claim is made.

The model uses the source's rounded c=300000000 m/s, separately from antenna
phase/wavelength exact SI c. This gives b=560 m for 3.5 GHz and 25/1.5 m heights.
PL1 includes equality; PL2 applies strictly above b. Both equations meet
algebraically at b. Geometry uses the actual height difference and 3D distance;
there is no free-space substitution or antenna gain subtraction.

Support is horizontal distance [10,5000] m, BS exactly 25 m, UT [1.5,13) m,
frequency strictly (0.5,100) GHz. The table's broader UT range ends at 22.5 m;
this product rejects the high-UT environment-selection domain instead of silently
fixing its stochastic effective height to 1 m. Restricting even the 13 m endpoint
is a documented conservative project choice. Inputs are binary64; applicability
is checked after geometry conversion without clamping. There is no fabricated
breakpoint branch if a given breakpoint lies beyond the horizontal support range.

No shadow loss, stochastic LOS selection, NLOS, penetration, multipath, received
power, noise, SNR, distance sweep, queue/cancellation, durability, export or PHY
behavior was added. Structured failures preserve numerical cause and expose no
result. The existing antenna/scalar/angular scientific conventions are unchanged.

## Independent numerical evidence

[Reference provenance and reproduction](../../docs/science/reference/uma-los/README.md)
records the 70-digit Decimal route and executed Sionna 1.2.1 CPU environment.
Expected loss literals in core tests were taken from the separate versioned
`independent.json` primary records, never production output. The independent
route uses squared-distance logarithms; runtime uses hypot and spatial log10.
Preselected absolute tolerances are 1e-9 dB and 1e-9 m, justified in the contract.

| Horizontal m | Condition                       | Independent loss dB |
| ------------ | ------------------------------- | ------------------- |
| 10           | Minimum range                   | 69.83991585250035   |
| 35           | Agreed lower reference distance | 74.62859463890854   |
| 559.999      | Below breakpoint                | 99.34988577532837   |
| 560          | At breakpoint, PL1 inclusive    | 99.34990280691983   |
| 560.001      | Above breakpoint                | 99.34993377339465   |
| 1000         | Agreed upper reference distance | 109.411894774695    |
| 5000         | Maximum range                   | 137.3660913587902   |

All rows use 3.5 GHz and 25/1.5 m physical heights. The 35 m spatial distance is
42.15744299646268 m. Additional fixtures exercise 100 m, alternative UT heights,
a near-13 m deterministic UT and frequencies just inside the strict endpoints.
All 37 focused public-core tests passed, including unsupported/invalid geometry,
frequency/heights, unit conversion, branch identity and diagnostic causes.

Sionna source files were verified against commit
`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`; hashes and Apache-2.0 licensing are
recorded in the reference README. Its unmodified `distance_3d` property returns
horizontal distance in this pinned release. Original observations are retained
and explicitly rejected as a compatible oracle (maximum discrepancy about
8.95855 dB). A labelled external geometry adapter computes the Euclidean norm
and executes unchanged Sionna LOS equations. Against independent exact-SI Decimal
values, maximum error is 1.4210854715202004e-14 dB over all 12 cases.
Sionna's exact-SI breakpoint is 560.3876799328955 m; the rounded-source versus
exact-SI difference is about 0.005400428668 dB at 1 km and is not hidden inside a
relaxed tolerance. Both conventions remain in the artifact. A second offline
execution reproduced identical parsed JSON. No upstream source was copied.
These are adapted single-link equation checks, not official clause 7.8 channel
calibration. Normal tests invoke no Python, GPU, network or external reference.

## Acceptance mapping

| Ticket requirement                     | Evidence                                                                     |
| -------------------------------------- | ---------------------------------------------------------------------------- |
| Pin baseline, equations, applicability | Scientific contract, official PDF/hash/visual inspection, reference README   |
| Explicit geometry/carrier/heights      | Core enums/contracts, 37 focused core tests, HTTP Hz/GHz and spatial checks  |
| Below/at/above b and range boundaries  | Independent decimal constants, PL1 equality and PL2 branch tests             |
| Agreed 35 m–1 km at 3.5 GHz            | Independent scalar endpoint cases plus runnable `tiny.toml`                  |
| Deterministic loss only                | No RNG/core antenna coupling; provenance; no-shadow numerical fixture        |
| Immutable input and model snapshots    | HTTP snapshot/replay/provenance tests; actual TOML-edit workflow             |
| Structured invalid/unsupported errors  | Typed core errors, HTTP admission/execution/result-unavailable cases         |
| Public runtime slice                   | 25 LOS HTTP tests; 5 real CLI/TUI E2E tests; 3 rendering integration tests   |
| Tiny LOS readiness                     | Real scalar TOML/CLI/server/TUI smoke under unchanged 2-second gate          |
| Existing behavior survives             | Full smoke/unit/integration/E2E and instrumented regression suites           |
| Independent acceptance                 | Accepted Kimi re-review; sole mandatory finding resolved; checklist complete |

## Final local validation

After the final source/test/schema edit, ran formatting and the **complete**
`mise run ci`. All eighteen stages passed, no failed stage, retries, exclusions,
threshold reductions or overlapping coverage collectors. An earlier complete run
also passed; it was superseded after improving assertion diagnostics and adding
explicit rejection of stochastic input. The final run is the evidence below.
After the diagnostic follow-up described below, the complete gate passed again.
The table below records that diagnostic follow-up run. Only prose status/report edits followed;
applicable formatting/spelling checks
were rerun afterward.

| Stage            | Result | Seconds |
| ---------------- | ------ | ------- |
| ci:preflight     | PASS   | 0       |
| fmt:check        | PASS   | 1       |
| check            | PASS   | 0       |
| test:smoke       | PASS   | 1       |
| clippy           | PASS   | 0       |
| docs             | PASS   | 2       |
| lint:workflows   | PASS   | 0       |
| lint:shell       | PASS   | 0       |
| lint:spelling    | PASS   | 0       |
| machete          | PASS   | 0       |
| deny             | PASS   | 1       |
| lint:commits     | PASS   | 1       |
| test:unit        | PASS   | 1       |
| test:integration | PASS   | 1       |
| test:e2e         | PASS   | 3       |
| test:doc         | PASS   | 1       |
| coverage         | PASS   | 14      |
| ci:artifacts     | PASS   | 0       |

Dedicated suite counts: smoke **13**, unit **23**, integration **393**, E2E **77**;
all passed. Doctests: zero currently available, permitted by policy. Instrumented
full run: **506 passed**, zero skipped. The final coverage is:

- Lines: **2356/2421 = 97.315159%** (gate 95%).
- Functions: **259/264 = 98.106061%** (gate 95%).
- Regions: **3787/4019 = 94.227420%** (gate 90%).
- Minimum measured file lines: **90.243902%** (gate 90%).
- New core/server/TUI propagation files: **100% measured lines and functions**.

All seven required reports exist under `target`, including `target/ci/stages.tsv`,
smoke/full JUnit and HTML/LCOV/Cobertura/JSON coverage. API YAML and served JSON
parse to equal documents. `git diff --check` passes. No pipeline policy changed.

## Separate EO and Angry Tests audit

Reviewed changed production types and fixtures independently of automated CI.
Constructors bind private immutable state, public numerical behavior uses a narrow
four-method trait, server evaluation uses the existing three-method contract, and
rendering uses `Table`. No utility namespace, new getter/setter API, global cache,
downcast, test-only production seam, success sentinel or swallowed numerical cause
was introduced. Typed propagation errors cross the workload boundary explicitly;
existing antenna/sweep boxed causes remain preserved. Serialization records stay
at the server/client boundary.

The offline Python adapter's property override is an external Sionna interface
adapter computing geometry, not a stored-state getter or production Rust seam.
Reference constructors bind supplied inputs; arithmetic and external scenario
acquisition occur in explicit behavior. Third-party implementation remains outside
the runtime and is neither copied nor treated as a project-style exemption.

Changed tests are verb-led, one assertion expression, with explicit diagnostics.
Focused test bodies have at most ten nonblank lines after rustfmt. Assertion
matchers bind operands and report expected/observed values; they do not hide
resource scripts. Scientific constants remain separate from core/HTTP equality.
Each process/HTTP fixture reuses private runtime/project ownership, ephemeral
listener discovery, bounded readiness events and RAII cleanup on failure. No new
shared setup, arbitrary sleeps or test framework seam was introduced.
The initial manual audit missed two assertion-diagnostic omissions subsequently
identified by Kimi. Both are corrected below. The focused follow-up audit found no
unresolved violation in those changes. The independent re-review subsequently
accepted the corrections, as recorded below.

## Diagnostic correction history before acceptance

Read the complete [initial independent Kimi report](07-kimi-review.txt)
supplied by the parent. Spec/science had no findings; Standards had
one Low finding covering two test assertions. The parent required fixing both
before acceptance. The earlier manual audit missed these diagnostic omissions.

| Review issue                                                                                        | Exact fix                                                                                                                                                                                            | Preserved threatened contract                                                      |
| --------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| Standards 1: `crates/sls-server/tests/http/propagation.rs`, `preserves_the_numerical_failure_cause` | A narrow `assert_contains!` binds the observed causal message and expected substring once, then reports both in its assertion diagnostic. The message is owned to outlive the temporary HTTP result. | The failed HTTP job retains the original expected unsupported-height cause detail. |
| Standards 1: `crates/sls-cli/tests/propagation_table.rs`, `renders_the_second_breakpoint_branch`    | The same transparent assertion shape binds the rendered text and expected `(PL2)` substring, displaying both on failure.                                                                             | A received post-breakpoint result identifies the PL2 equation in the monitor.      |

Only the two identified assertions and their local assertion matchers changed in
Rust. No production behavior, scientific assumptions, inputs, expected substrings,
numerical tolerances, resource fixtures, dependencies or gates changed. No unrelated
baseline assertions or optional reviewer observations were refactored.

The separate EO/Angry audit of this follow-up confirms that each test remains one
assertion expression. After rustfmt their bodies contain respectively **10** and
**1** nonblank lines, both below twelve. Each matcher contains only two immutable
operand bindings and one assertion; no hidden acquisition, procedural workflow,
branching, loop, mutation or assertion bag. Failure diagnostics now expose the
expected substring and complete observed output. The original HTTP ownership,
isolation and bounded execution remain intact; the renderer still uses its public
`ResultTable` contract. No production seam or object interface was added.

Ran `mise run fmt`, then the complete `mise run ci` after the final test edit:
**18/18 PASS**, **506/506 instrumented tests passed**, zero skipped. Dedicated
suite counts remain smoke 13, unit 23, integration 393 and E2E 77; zero available
doctests remains allowed. Coverage remains lines **97.315159%**, functions
**98.106061%**, regions **94.227420%**, minimum measured file lines **90.243902%**.
The stage table above and `target/ci/stages.tsv` record this follow-up run.

Exact files edited for this follow-up (the full ticket inventory follows below):

- `crates/sls-server/tests/http/propagation.rs`
- `crates/sls-cli/tests/propagation_table.rs`
- `.scratch/initial-sls/07-implementation-report.md`
- `.scratch/initial-sls/issues/07-evaluate-uma-los-path-loss.md`

At the diagnostic handoff, both locations in Standards finding 1 were fixed
locally and awaiting Kimi verification. The audit above was an implementer audit,
not a new independent review. Kimi later accepted both fixes. The original review ran its two axes
sequentially because reviewer model identity could not be guaranteed for child
agents, and inspected the then-current CI artifacts rather than running CI itself.
This follow-up supplies a fresh complete local run; no new independent review was
launched here. The review's optional observations remain outside this diagnostic
fix. Scientific reference generation was not rerun because no scientific source or
fixture changed; its earlier independent evidence and stated limits remain valid.

At that handoff, HEAD remained `32775e36925cd8fe727c10095981ef02a77c0ba6`
and all changes were uncommitted in the ticket-07 worktree. No main/later-ticket edits, other-thread
work or reviews were performed. The parent subsequently supplied acceptance and feature-commit authorization;
main integration remains its responsibility.

## Accepted review and final commit handoff

The parent supplied the [accepted Kimi re-review](07-kimi-accepted.txt) and
explicitly authorized the feature commit. Review provenance is two rounds by one
independent Kimi reviewer: the initial review and the correction re-review.
In each round, that reviewer performed the **Standards** and **Spec** passes
directly and sequentially. These are two direct axes per round, not parallel
sub-agents or two independent reviewers; child-agent Kimi identity could not be
guaranteed. The reviewer remained read-only and made no implementation edits.

The initial review found one Low Standards issue at two assertion sites and no
Spec/science issues. Re-review confirmed both corrections, found no new or open
mandatory Standards/Spec findings and accepted the ticket. It reran **70 targeted
tests**: core 37, HTTP 25, rendering 3 and E2E 5, all passed. It inspected the
complete CI/coverage artifacts; it did **not** independently rerun `mise run ci`.
This limit is separate from the implementer's complete local pipeline evidence.

Optional observations remain optional and unchanged: duplicated inline effective
height, anonymous internal resolved tuple and scenario-string workflow cascade.
They are not waived mandatory findings and were not expanded into production
refactoring during a diagnostic-only fix. The deterministic low-UT support,
source-rounded speed convention, reference-tool geometry adaptation and absence
of full-channel calibration remain the scientific/product limits stated above.

Finalization changes only tracking and evidence: checked the accepted ticket
criteria, updated the index/handoff and preserved both complete review reports
locally. No source, tests, fixtures, numerical tolerances, tool configuration or
pipeline criteria changed after independent acceptance. The separate design audit
therefore retains its accepted conclusions. Format and spelling checks and a
complete `mise run ci` are required after these final documentation edits and
before the authorized feature commit. The commit response supplies the actual
final gate result, coverage, hash and clean-worktree check; `target/ci/stages.tsv`
retains that final run's machine-local timing evidence. The table above preserves
the earlier diagnostic run's timings rather than predicting final durations.

Only ticket 07 is committed here. The parent owns integration and full verification
on main and the later launch of ticket 08. No later tickets or review threads
were created or modified by this implementation thread.

## Exact changed-file inventory

- `.scratch/initial-sls/07-implementation-report.md`
- `.scratch/initial-sls/07-kimi-accepted.txt`
- `.scratch/initial-sls/07-kimi-review.txt`
- `.scratch/initial-sls/issues/07-evaluate-uma-los-path-loss.md`
- `.scratch/initial-sls/tickets.md`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/src/propagation.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/e2e/propagation.rs`
- `crates/sls-cli/tests/propagation_table.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-cli/tests/support/propagation.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/src/propagation.rs`
- `crates/sls-core/tests/propagation.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/src/workload.rs`
- `crates/sls-server/src/workload/array.rs`
- `crates/sls-server/src/workload/array/sweep.rs`
- `crates/sls-server/src/workload/propagation.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/http/propagation.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/science/reference/uma-los/README.md`
- `docs/science/reference/uma-los/generate.py`
- `docs/science/reference/uma-los/independent.json`
- `docs/science/reference/uma-los/tiny.toml`
- `docs/science/uma-los-contract.md`
- `docs/smoke-tests.md`
