# Ticket 06 implementation report

Status: **completed and accepted by independent Kimi review; parent authorized
the feature commit**. The initial antenna milestone is complete within the bounded
implemented scalar/orientation/normalized-array/angular-sweep scope. Main integration
and main verification remain the parent's responsibility. Tickets 07–16 were not
started. Commit subject: `feat(antenna): run validated angular sweeps`.

## Baseline and ownership

- Baseline: `0a762ec3e18d86cc74ccd2aa01c8795a31991e53` (reviewed, integrated ticket 05).
- Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_kbg6k8zx9x-1/system-level-simulator`.
- Environment: `env_wneichyxxg`; implementation thread: `thr_kbg6k8zx9x`.
- Parent: `thr_zx8cr4r57b`, notifications `auto`, verified with `bb status --json`.
- Initial working tree was clean. The parent-authorized feature commit contains
  ticket 06 only. No main modifications, other tickets, implementation-created
  independent reviews or new threads. Hook installed through the
  required task; locked tools already installed. The process sandbox could not
  initialize (`bwrap: setting up uid map: Permission denied`); repository commands
  ran through approved escalated execution in this same worktree.

## Independent acceptance and handoff

The parent supplied the accepted review from `/tmp/sls-ticket06-kimi-accepted.txt`.
Its exact text is preserved in [06-kimi-accepted.txt](06-kimi-accepted.txt).
One independent Kimi reviewer performed **two direct sequential passes**, Standards
and Spec, with **zero confirmed findings on either axis**. This is not evidence of
two reviewers or parallel review. The parent accepted the result and authorized
this worktree's feature commit through the installed Conventional Commits hook.

The reviewer independently ran 35 sweep-reference, 19 grid, 24 HTTP sweep,
7 renderer, 8 navigation/pagination and 12 smoke checks, plus the complete core
and server suites. They regenerated the Sionna fixture with exact parsed JSON
agreement, checked installed tool versions/source hashes against the pinned commit,
downloaded the official Release 19 reference, and hand-checked analytical anchors.
They explicitly did **not** rerun the full eighteen-stage pipeline; that gate is
run by the implementation agent again after these final acceptance edits.

Optional review observations remain optional: an unused GridError PartialEq derive,
a theoretical stale-frame marker risk in the navigation fixture, and the documented
shared monitor result-page offset across multiple displayed sweep jobs. None was
a confirmed defect or acceptance blocker. No gratuitous source changes were made.
The optional signed-zero rejection comment is not adopted as a bug: Rust float
equality treats -0.0 and 0.0 as equal, so `azimuth != [0.0]` does not establish the
claimed rejection. The original review is retained verbatim with this clarification.

## Acceptance mapping

| Requirement                                              | Implementation and evidence                                                                                                                                                                                                                                                                                                                                                                 |
| -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Explicit bounded grid, ends, ordering and unique samples | `docs/science/sweep-contract.md` fixed before numerical code; public `AngularAxis`, `AngularGrid`/`GridResolution`; indexed construction, 1–256 points, azimuth fastest, seam/pole rejection; `tests/grid.rs` has 19 focused public checks.                                                                                                                                                 |
| Fixed reproducible scenario and endpoint policies        | `AngularSweep`, immutable `SweepEndpoint` and `SweepPoint`; origin/radius/carrier, independently fixed orientations/patterns/panels/steering; UE default local-boresight; exact directions and complete defaults frozen in configuration. Every row retains actual center positions.                                                                                                        |
| Existing antenna contracts at each point                 | Core sweep composes unchanged ArrayLink calculations; element gains, normalized array factors, complex coefficient and direct phases. No server/serde/terminal dependencies in the core runtime. Core scalar/sweep consistency is exact at retained positions; repeat evaluation is deterministic on the same engine/build.                                                                 |
| One admitted job, ordered interpretable table            | `antenna.array.sweep` advertised through HTTP; progress 0/N then N/N after complete atomic publication. Units in field names/schema/prose; model/grid/coordinate/array/phase versions in immutable provenance. All rows retained/retrieved together. Real HTTP tests cover 65 rows, exact order/positions, snapshot replay, units/provenance and failures.                                  |
| Point failure / publication                              | Invalid grids and sizing return 422 before admission. Physical failure becomes `invalid_sweep_input` with zero-based failing index and original numerical cause. Failed jobs publish no partial result; result retrieval returns 409. Existing atomic record publication/storage-cause behavior retained.                                                                                   |
| CLI wait / detach                                        | Actual TOML process tests verify whole JSON result equality to HTTP and detached UUID. Existing scalar/array wait, unsupported behavior and lifecycle tests remain passing. Runnable `tiny.toml` included.                                                                                                                                                                                  |
| Actual monitor navigation                                | Eight rows per sweep page; n/p + Enter, explicit row/page counts, stable boundaries. Actual process tests navigate 33 rows, return to the first page and move backward after reaching the end. All job-list pages are retrieved; controlled peer tests cover continuation, cycles and follow-up failure. Public renderer tests reject empty/truncated/reordered/unversioned/corrupt tables. |
| Analytical + executed independent reference              | Independent closed-form half-wave angular powers, existing radical/orientation/phase references, and executed Sionna 1.2.1 fixture comparisons, including a complete ordered three-point tool-referenced cut. Tool data are distinct from scalar/HTTP consistency checks.                                                                                                                   |
| Small smoke and strict quality gates                     | One real three-point TOML/server/monitor smoke. Complete final `mise run ci` passed all eighteen stages with unchanged gates and no retries/ignored tests.                                                                                                                                                                                                                                  |

## Numerical and reference evidence

The [sweep contract](../../docs/science/sweep-contract.md) pins grid construction,
physical/model conventions, supported bounds, exact endpoints, pole/seam policy,
and acceptance budgets before implementation. Existing scalar/array envelopes and
tolerances are retained; no contract widening. At most 65536 total direct-phase
entries bounds the full table as well as 256 rows. Boundary tests admit exactly
256 rows and exactly 65536 entries, and reject oversize inputs.

Primary baseline verified online: ETSI TR 138 901 V19.1.0 / 3GPP Release 19,
clauses 7.1.1–7.1.3, 7.3.0 Figure 7.3-1/Table 7.3-1, 7.3.1 equation (7.3-1),
7.5 equation (7.5-29). Clauses 7.8.1/Table 7.8-1 and 7.8.2/Table 7.8-2
identify calibration context. The contract records the 4x4 panel comparison and
adaptations from official full-channel conditions: one panel, scalar matched
polarization, fixed LOS rays, analytical UE pattern, wavelength-normalized
reference carrier, no stochastic topology/fading/path attenuation/network CDFs.
No Release 20 adoption, latest-version or full-calibration/conformance claim.

Executed independent tool: **Sionna 1.2.1**, commit
`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`, Apache-2.0; TensorFlow 2.19.1,
NumPy 1.26.4, CPython 3.11.15 on CPU in `/tmp/sls06-reference`.
[Reference provenance](../../docs/science/reference/sweep/README.md) includes
complete frozen versions, exact generation/reproduction commands, installed-source
SHA-256 hashes verified against that commit, all inputs and comparison scope.
The checked-in generator calls real Sionna transforms, fields, rotated panel
positions and step-11 spatial phases; NumPy performs the beam contraction.
It neither calls production Rust nor copies its element/rotation equation as an
oracle. Panel indices are aligned explicitly; only spatial phases are compared
after removing the incompatible center-distance phase. Pole canonicalization is
an explicit adapter. No whole polarized-channel or full coefficient equivalence.

Five cases / 29 directions cover angular variation, rear attenuation, nulls,
vertical poles, unequal panels, compound endpoint orientations, geometric and
fixed global steering. Independent analytical multirow checks also cover fixed
conducted-power normalization and the 0/30/60/90 degree half-wave cut.
A second offline generation produced **exactly equal parsed JSON** for every
reference case. Rust tests read versioned JSON without Python/GPU/Internet.

| Quantity                 | Observed maximum absolute difference | Fixed budget |
| ------------------------ | ------------------------------------ | ------------ |
| Local angles             | 2.842170943040401e-14 deg            | 1e-10 deg    |
| Element gain             | 1.0658141036401503e-14 dB            | 1e-9 dB      |
| Array complex component  | 1.6653345369377348e-15               | 1e-11        |
| Array power              | 4.440892098500626e-15 linear         | 1e-9 linear  |
| Spatial phasor component | 3.0253577421035516e-15               | 2e-7         |

Grid independent decimal comparison uses 1e-12 deg; exact deterministic indexed
construction and snapshot/scalar consistency are separately checked. Nulls use
absolute complex/power error; no relative-null or undefined phase-angle metric.
Previous independent center phase/coefficient budgets remain 2e-7 absolute for
default gains, scaled by configured element amplitude where applicable.
Final reference command: `mise exec -- cargo test -p sls-core --test sweep -- --nocapture`
(35 passed, 0 failed). The full scientific suite also includes the retained
single-element/orientation/array tests.

## Final pipeline evidence

After the final source/test/build edits, ran formatting then **complete
`mise run ci`**. All eighteen stages passed, without concurrent coverage/pipeline
runs, weakened thresholds, timeout changes, test suppression or retries:

1. ci:preflight
2. fmt:check
3. check
4. test:smoke
5. clippy
6. docs
7. lint:workflows
8. lint:shell
9. lint:spelling
10. machete
11. deny
12. lint:commits
13. test:unit
14. test:integration
15. test:e2e
16. test:doc
17. coverage
18. ci:artifacts

Results: **12 smoke + 23 unit + 328 integration + 72 E2E = 435 tests**, all
passed; 435 instrumented tests passed again in coverage. Doctest stage passed
(zero current doctests). Required durations and per-test timeout gates passed.
Successful full-run coverage readings are **97.08–97.13% lines
(2164–2165/2229), 97.94% functions (238/243), 93.96–93.98% regions
(3498–3499/3723)**; every measured file >=90% lines. New core sweep
100% lines, server sweep 95%, CLI sweep table 96.77%, monitor 96.28–96.69%.
The one-line/region difference is an exercised process-error path across runs;
no gate changed. The final handoff reports the last run's exact metrics, also
retained in `target/coverage/summary.json`.

Artifacts: `target/ci/stages.tsv`, smoke/full JUnit, HTML/LCOV/Cobertura and
`target/coverage/summary.json`. OpenAPI YAML and runtime JSON compare equal as
parsed documents. `git diff --check` passed. Final acceptance/report/status prose
and the preserved independent review are included in the complete gate rerun.
No source/fixture/build/tooling edits follow that final run. The commit hook
validates the feature commit message without bypass.

## Manual EO / Angry Tests audit

- Core entities have private immutable fields, bind-only constructors, behavioral
  traits and fewer than five public methods (PointResponse has four). Geometry is
  calculated from immutable point inputs; no output getters, mutable caches,
  stateless utility namespaces, hidden constructor work or future seams.
- Shared server antenna defaults use unpositioned boundary records and a model
  reference. No fabricated coincident scalar link is used for sweep resolution.
  Wire records remain serialization adapters; numerical decisions stay in core.
  Recoverable numerical causes remain typed through SweepError/source and boxed
  boundary failures. No point is dropped, reordered or replaced by success.
- The monitor page offset represents terminal interaction; record changes retain
  the existing owned OS-resource boundary. There is no domain interior mutability
  or mutable registry. Successful fixture monitor shutdown flushes normal process
  exit; owned RAII cleanup remains the failure fallback.
- New test bodies are verb-led, under twelve nonblank lines after rustfmt, and
  one assertion expression. Vector assertions check one scientific/ordering
  contract with expected/actual diagnostics; macros do not hide unrelated bags.
  Independent Sionna/analytic evidence is separated from roundtrip consistency.
- Tests use public core, real HTTP, received-payload rendering and actual process
  boundaries. Owned temporary directories, ephemeral ports, process cleanup,
  bounded event/channel waits and no arbitrary sleeps. New fixtures have
  bind-only constructors and meaningful optional edits rather than sentinels.
- No known unresolved EO/Angry Tests issue from this manual audit. The subsequent
  independent Kimi Standards and Spec passes accepted the implementation with
  zero confirmed findings, as recorded above; optional observations remain scoped
  and do not constitute additional implemented guarantees.

## Decisions and limits

The table is bounded and returned whole by HTTP/CLI; there is no result-row
pagination or silent truncation. Monitor n/p controls the result page offset,
clamped for each rendered table. Job-list cursors are independent. Processing
retains baseline serial execution after admission; no general queue, live
mid-computation progress, cancellation, restart persistence, export, path loss,
PHY, plots, TUI submission or parameter editing is implemented or promised.
The spelling dictionary recognizes the two exact opaque BB thread identifiers in
this handoff, consistent with its existing opaque review identifier entry; no
English word, scientific tolerance, coverage or timeout gate was relaxed.
Exact repeatability is scoped to the same engine/build, with scientific tolerances
for independent numerical comparison. The optional reference environment can be
removed after review; normal Rust runtime/test execution does not depend on it.

## Exact changed files

- `.scratch/initial-sls/06-implementation-report.md`
- `.scratch/initial-sls/06-kimi-accepted.txt`
- `.scratch/initial-sls/issues/06-run-validated-antenna-angular-sweeps.md`
- `.scratch/initial-sls/tickets.md`
- `_typos.toml`
- `Cargo.lock`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/src/sweep.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/e2e/monitor.rs`
- `crates/sls-cli/tests/e2e/pages.rs`
- `crates/sls-cli/tests/e2e/sweeps.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-cli/tests/support/sweeps.rs`
- `crates/sls-cli/tests/sweep_table.rs`
- `crates/sls-core/Cargo.toml`
- `crates/sls-core/src/array.rs`
- `crates/sls-core/src/array/sweep.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/src/orientation.rs`
- `crates/sls-core/tests/grid.rs`
- `crates/sls-core/tests/sweep.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/src/workload.rs`
- `crates/sls-server/src/workload/array.rs`
- `crates/sls-server/src/workload/array/sweep.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/http/sweeps.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/science/reference/sweep/README.md`
- `docs/science/reference/sweep/environment.txt`
- `docs/science/reference/sweep/generate.py`
- `docs/science/reference/sweep/inputs.json`
- `docs/science/reference/sweep/sionna-1.2.1.json`
- `docs/science/reference/sweep/tiny.toml`
- `docs/science/sweep-contract.md`
- `docs/smoke-tests.md`
