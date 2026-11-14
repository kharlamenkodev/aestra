# Ticket 03 implementation report

Status: **completed and accepted by independent Kimi review**; parent integration is pending.
The coordinator authorized the feature commit after review acceptance. No other ticket or child thread
was started, and main was not modified.

Baseline: `bf45ba92954d7c305a8ef71a662bf9c4dec718f5` (ticket 02).
Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_ix6sunwqtx-1/system-level-simulator`.
The parent notification relationship was verified as automatic before handoff.

## Delivered behavior

The dependency-free Rust core evaluates one scalar analytical antenna element through
`Element`/`Parameters` and the public `Response` contract, with local degree inputs and dBi output.
It has no HTTP, server, terminal, serialization or Python dependency.

`sls run --config sls.toml` uses the public v1 API and waits for a JSON result; `--detach`
prints only the admitted UUID. HTTP clients have the same submission, job listing/status and result
operations. Admission freezes fully resolved element parameters, direction, schema and model revision
plus scientific provenance. The running admission response has progress 0/1. The service completes
that admitted ID before handling its next request, independently of response-delivery success.
Success records progress 1/1, finished_at and the scalar observation. Scientific range failures
record failed, finished_at and a structured invalid_element_input error without a fabricated gain.

Malformed configuration shapes, unknown fields, unsupported workload/schema/model/revision fail
before admission with 422 invalid_configuration. Actual admission/list storage failures are 500
job_storage_error. Unknown or foreign jobs are 404 job_not_found; unavailable results are 409
result_not_available. Existing media, size, route, project, discovery and error-correlation contracts
remain protected. Job listing handles project isolation, state filters, limits and continuation.
Chronological ordering parses timestamps rather than comparing variable-precision RFC 3339 strings.
Canonical project UUID identity is preserved even when the route UUID uses uppercase spelling.

The monitor retrieves actual successful results over the public API and displays gain in dBi and
local angles in degrees. It displays named failures. It only monitors; it does not submit or edit.
CLI/file changes after admission do not change the stored resolved inputs or model provenance.
The current Markdown/OpenAPI/runtime JSON contracts describe this implemented slice; future proposals
were read separately and remain unchanged.

## Scientific acceptance

[The scientific contract](../../docs/science/element-contract.md) was written before the equation.
Official ETSI online research pinned 3GPP TR 38.901 **V19.1.0, Release 19**, clause 7.1 and clause
7.3.0/Table 7.3-1. It records local angle conventions, inclusive seam/pole ranges, units, defaults,
finite configurable bounds and the distinction between engineering bounds and standard parameters.
No latest-version, Release 20 adoption or complete-channel conformance claim is made.

There are **27 standalone public-core tests**: 16 independent analytical reference cases and 11
invalid-input cases. The hand-derived reference constants are explained in the contract without
calling production Rust to calculate expectations. Their absolute tolerance is **1e-12 dB**,
justified for bounded binary64 arithmetic with no transcendental operations. All reference cases
passed that tolerance. Coverage of core production code is 100% lines/functions/regions.

References cover 8 dBi boresight; 5 dBi at either horizontal half beamwidth; 2 dBi for two half
beamwidth deviations; -4 dBi at either full beamwidth; -15.005917159763314 dBi at either pole;
-22 dBi at either rear seam and the combined cap. Configured cases check just below, exactly at
and above the attenuation boundary, the separate vertical sidelobe cap, and zero combined cap.
Invalid cases cover nonfinite values, both angle range directions, zero/unsupported beamwidths,
nonfinite peak gain and negative attenuation parameters. Tests invoke the public engine boundary
from a Cargo integration target, consistent with the confirmed testing boundaries.

Sionna v1.2.1 was assessed against its primary source and Apache-2.0 license; the exact tag resolves
to commit `20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`. Its default element is compatible for an optional
field-to-power cross-check. **Sionna was not executed**: the acceptance oracle is independent rational
arithmetic, and this slice does not install TensorFlow for a handful of scalar cases. No third-party
production equation was copied and called independent validation. The fixtures are adapted
single-element checks, not official full-channel calibration. No Python runtime was added.

## Public-boundary evidence

- Core references and rejection cases: `crates/sls-core/tests/element.rs`.
- Real HTTP admission/running state, scalar result, direct public-core equality, fully resolved default
  snapshot, exact resubmission reproduction, explicit parameter preservation, numerical failure and
  result conflict: `crates/sls-server/tests/http.rs` and its owned server fixtures.
- HTTP rejection of unsupported schema/model/revision/sweep/array; cross-project protection,
  canonical identity, pagination/filtering, partial publication and real storage-failure contracts.
- HTTP submission waits for the actual 202 admission response before client socket abort and still produces the actual successful
  2 dBi job. The ticket 02 aborted-body/health/reuse regression also remains.
- Real executable wait, detach UUID, external HTTP equivalence, missing/malformed/nonfinite/rejected
  TOML and numerical failure: CLI E2E fixtures. A later TOML edit leaves the admitted snapshot intact.
- Real monitor inspection of successful gain/angles and failed numerical work, plus all retained
  lifecycle/discovery, PTY and peer-payload rendering regressions.
- Dedicated smoke adds one actual two-half-beamwidth element job through CLI/server to a monitor
  displaying 2 dBi. There are no invented infrastructure-only numerical workloads.

Tests own private runtime/project directories, ephemeral listeners, joined server threads or owned
process handles/groups. Successful result monitors close normally; cleanup still releases resources
on errors/unwinding. Socket/readiness/channel events bound execution. Installed test dependencies
and fixtures require no Internet during execution. Contractual HTTP peers exercise client failures;
they do not supply scientific numerical expectations.

## Recorded implementation pipeline and completion gate

After the final runtime/test/schema edits and formatting, **`mise run ci` passed all 18 stages**.
The measurements below record that implementation run. Following review acceptance and these final
prose edits, the feature commit is additionally gated on a fresh full `mise run ci`. The latest
completion-run measurements are written to `target/ci/stages.tsv` and the coverage/JUnit artifacts;
the handoff reports its result. The completion log is `/tmp/sls03-final-ci.log`.
No pipeline or coverage collectors overlapped. Tools were already installed; `mise trust` reported
no untrusted files, and `mise run hooks:install` succeeded. The shell sandbox initially failed before
execution with `bwrap: setting up uid map: Permission denied`; approved escalated execution allowed
all work and the complete local gate. This is resolved execution access, not an omitted check.

Earlier diagnostic coverage failed at 93.83% lines/89.48% regions; public client failure coverage and
normal owned-monitor closure corrected it. An earlier full gate failed dependency bans because TOML
0.9 pulled two winnow versions; TOML 1.2.1 resolves that without changing policy. The last cleanup run
caught four Boolean-assertion Clippy findings; assertions were corrected and the full gate rerun.
No test, coverage, runtime or dependency threshold was relaxed and no failure was retried unchanged.

| Stage            | Result | Seconds |
| ---------------- | ------ | ------: |
| ci:preflight     | PASS   |       0 |
| fmt:check        | PASS   |       0 |
| check            | PASS   |       1 |
| test:smoke       | PASS   |       0 |
| clippy           | PASS   |       0 |
| docs             | PASS   |       1 |
| lint:workflows   | PASS   |       0 |
| lint:shell       | PASS   |       0 |
| lint:spelling    | PASS   |       1 |
| machete          | PASS   |       0 |
| deny             | PASS   |       1 |
| lint:commits     | PASS   |       0 |
| test:unit        | PASS   |       1 |
| test:integration | PASS   |       0 |
| test:e2e         | PASS   |       3 |
| test:doc         | PASS   |       0 |
| coverage         | PASS   |      11 |
| ci:artifacts     | PASS   |       1 |

Final suites: **9 smoke, 23 unit, 108 integration, 52 E2E**; the instrumented run executes
**192 tests**, with zero failures, errors, skips or retries. Doctests pass (zero current examples).
Dedicated smoke execution: 0.071 s, longest smoke 0.070 s. Instrumented full execution: 2.704 s;
longest test 2.097 s is the deliberately bounded discovery-timeout E2E regression.
Fast tests satisfy the 100 ms gate; smoke and E2E retain their existing bounds.
These are test execution measurements, not numerical throughput claims.

Final coverage: **1234/1292 lines (95.5108%), 132/136 functions (97.0588%),
1942/2120 regions (91.6038%)**. Lowest file line coverage is 90.2439%; all files pass the 90% gate.
Branch coverage is not instrumented and no branch-coverage claim is made.
All seven required artifacts exist under `target/`: smoke/full JUnit, HTML, LCOV, Cobertura,
JSON summary and stage-duration TSV. The raw complete execution log is `/tmp/sls03-ci.log`.
Stage seconds are measured whole-second durations and depend on caches/environment.

## Separate manual standards audit

EO: reviewed all changed production types and fixture types separately from CI. Constructors only
bind supplied values/collaborators or delegate; filesystem acquisition, process launch, decoding,
validation, evaluation and publication occur in explicit behavioral operations. Fields are private;
core observations and parameters are immutable, and OS effects live behind narrow resource contracts.
Each object has fewer than five public behavioral methods; core response is reused directly by the
service. Serialization records remain boundary records. No numerical/server/client coupling,
utilities, singleton, mutable cache, downcast, fake sentinel success, test-only production seam,
unchecked numerical conversion or swallowed operational cause was introduced. Typed parser/storage
causes are retained until the executable/HTTP reporting boundary; numerical errors retain the field,
observed value and required range. Drop performs best-effort resource cleanup, as in ticket 02.

Angry Tests: all 192 rustfmt-formatted test bodies were checked; maximum **11 nonblank lines**,
with one assertion expression and verb-led names. Reference assertions show expected/observed dBi
and tolerance. HTTP numerical equality compares actual/reference values explicitly; the matcher
requires both named values to avoid absent-field equality. Fixtures acquire their own resources
through behavior and assert only at test boundaries. Numerical constants are independent; tests
exercise public engine, HTTP and executable contracts rather than private helper implementation.
No sleeps, disabled regressions, mock framework, success-on-retry or test suppression was added.
No unresolved EO/Angry Tests violation was identified in the manual audit. This implementation audit is separate
from the independent Kimi acceptance recorded below.

## Independent review acceptance and retained observations

The coordinator confirmed acceptance of the [full Kimi review](/tmp/sls-ticket03-kimi-review.txt).
Its original text is retained in [the review archive](03-kimi-review.txt). The review found **zero
hard standards violations and zero missing, partial or unrequested specification requirements**.
Review identity is recorded by the archive filename's source reference in the coordinator's handoff.

This was **two direct passes (standards and specification) in one Kimi context**, independent of the
implementation agent. It was not two independent parallel sub-reviewers. The reviewer did not rerun
CI and could not retrieve the official PDF text; its scientific checks used the ETSI version listing,
Sionna source inspection and independent analytical derivation. The implementation's official-source
research and local CI evidence remain separately described above. Sionna was not executed by either
agent, and no complete-channel calibration or standards-conformance claim follows from acceptance.

All seven optional observations remain **unfixed and explicitly retained**, as accepted by the parent:

1. Job-list queries are parsed once for validation and again for paging; a shared parameter object
   could remove duplication.
2. The HTTP/core equivalence fixture calls the production core for its expected value. This verifies
   cross-boundary consistency; independent scientific expectations remain the hand-derived fixtures
   and the separately pinned 2 dBi HTTP result. That fixture was not changed to a literal.
3. Element HTTP fixtures have a large scenario switch; splitting scenario objects remains optional.
4. Completion can panic on structurally hand-corrupted boot-local records when updating nested JSON
   progress. Self-written records satisfy that shape; corruption handling has not been hardened.
5. OpenAPI Job permits additional properties, while other records are stricter. This was not changed.
6. TOML nan becomes JSON null and fails configuration admission with 422, rather than reaching the
   numerical invalid_element_input path. The existing test name still does not distinguish that path.
7. Equal creation timestamps leave job-list ordering tied to directory iteration. No stable tie-breaker
   was added; serial admission is the current execution scope.

Acceptance does not mean these observations were fixed. Parent integration, verification on main and
launching ticket 04 remain the coordinator's responsibility.

## Decisions and limits

One scalar is evaluated serially after its running admission response. There is no general worker
pool, scheduler or artificial delay to manufacture a running poll. Client disconnect cannot cancel
admitted work. The next request observes its completed state. Per-call HTTP timeout remains one
second; the CLI wait deadline is ten seconds and does not cancel server work.

Atomic boot-local files provide complete-record visibility, not durable persistence. Explicit shutdown
occurs after scalar completion because requests are serialized. An OS failure preventing completion
publication remains a real service failure with its cause, not a fabricated terminal record.
No restart recovery or unfinished-job promise is added. Full arrays, orientation, sweeps, propagation,
queue/cancel semantics, persistence, exports and PDSCH remain their later tickets. Configurable bounds
are documented project engineering choices. External reference-tool execution beyond the independent
analytical fixtures remains optional and is not presented as completed evidence.

## Exact changed files

- `.scratch/initial-sls/03-implementation-report.md`
- `.scratch/initial-sls/03-kimi-review.txt`
- `.scratch/initial-sls/issues/03-evaluate-single-element-antenna-response.md`
- `.scratch/initial-sls/tickets.md`
- `Cargo.lock`
- `crates/sls-cli/Cargo.toml`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/src/submission.rs`
- `crates/sls-cli/tests/application.rs`
- `crates/sls-cli/tests/cli_contract.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/fixtures/long-help.txt`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/tests/element.rs`
- `crates/sls-server/Cargo.toml`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/lib.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/support/mod.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/science/element-contract.md`
- `docs/smoke-tests.md`
