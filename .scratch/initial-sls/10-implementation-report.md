# Ticket10 implementation handoff

Status: **ticket10 complete and independently Kimi-accepted; both mandatory findings resolved;
zero new mandatory findings. The parent authorized the reviewed feature commit.**
Main integration and a fresh main gate remain the parent's next steps.

## Final independent acceptance and commit handoff

- [Original independent report](10-kimi-review.txt): the initial Standards pass used a parallel
  report and the reviewer completed Spec directly; the second parallel report was unavailable
  at that verdict. The parent's later confirmed Spec addendum supplied the missing reachable
  panic-code enum finding. Both mandatory findings and fixes are mapped below.
- [Accepted re-review and final addendum](10-kimi-accepted.txt): the reviewer completed **two direct
  passes, Standards and Spec**, because neither parallel report was available when the verdict
  was required. The reviewer made no edits and did not rerun CI; code, assertions, schema parity,
  negative-control evidence and the actual 816-test gate/hash were checked independently.
- The late Spec subagent report subsequently corroborated the accepted verdict and verified source
  hashes. The Standards subagent never reported. This is not presented as two completed parallel
  reviews. The standing verdict is ACCEPTED: two mandatory findings resolved, none newly raised.
- The parent explicitly authorized committing all reviewed ticket10 changes through the installed
  Conventional Commits hook with subject `feat(server): queue and cancel simulation jobs`.
  Finalization changes only prose/status and preserves verbatim original/accepted review artifacts;
  the verified source, tests and schema byte identities remain unchanged.
- Effective final gate: **plain mise run ci, 18/18 stages, 816/816 instrumented tests**, coverage
  **96.148400% lines, 95.675676% functions, 93.332151% regions**, per-file minimum **90.243902%**.
  The exact log, hash, suite counts and stage table are below. No source/test/fixture/tooling edit
  followed that gate; final prose receives formatting/spelling checks.
- Optional deferrals and timing/lifetime limits remain as documented below; acceptance does not
  claim they were implemented or that historical timeout causality/universal timing is proven.
- No main or later-ticket work, additional implementation or additional review was started here.
  After acceptance, the user separately requested a read-only Kimi unit-test inventory thread;
  it listed the actual 34 unit tests without executing tests or changing files.

## Independent review corrections

Read the [complete initial Kimi report](/tmp/sls-ticket10-kimi-review.txt) before editing, and
applied the parent's confirmed Spec addendum. The parent treats both Major findings as mandatory.
The original manual audit missed fixture-internal verification; its contrary conclusion is withdrawn.
The pre-review report below is retained as historical evidence, not current acceptance.

| Required finding                                                                                                                          | Correction                                                                                                                                                                                                                                                                                                                                                                                                                    | Assertion and regression evidence                                                                                                                                                                                                                                                                                                          |
| ----------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Standards Major: fixtures compared expected/observed values, returned true, and enforced the expected job identity while draining events. | Cancellation now reports raw complete before/after records through a caller-owned report port. Queue/failure observations return the admission sequence associated with the actual evaluation event, or its raw unknown identity. The drain helper records actual events and retains its owned gate; it no longer accepts or compares an expected job. FIFO observations report the complete actual start/point/commit trace. | Native assertions in named runtime tests compare whole records, assert causal positions 2/3, or compare the complete 12-event FIFO trace. The record report closures contain only that test's assert_eq; no fixture chooses pass/fail or returns a synthesized success Boolean. All original checks and schedules remain.                  |
| Same verification pattern in related ticket10 replay/framing support.                                                                     | Replay ports pass borrowed complete before/after observations to the caller; their record equality and true sentinel were removed. Framing support reports Content-Length and received byte count; its agreement helper was removed.                                                                                                                                                                                          | The endpoint, budget, LOS, angular and full 194-row distance named tests now contain their own native equality assertions. The framing assertion also lives directly in its named test. No assertion was replaced by an opaque matcher or unrelated tuple/JSON bag.                                                                        |
| Spec Major addendum: reachable worker_panicked was absent from JobError.code in both implemented schema artifacts.                        | Added only worker_panicked to the YAML and served JSON enum, retaining all prior 12 codes. The two artifacts remain semantically identical and match existing runtime/prose behavior. worker_evaluation_failed remains an unchanged dead mapping and was not added to the public contract.                                                                                                                                    | New documents_the_reachable_worker_panic_error_in_the_served_contract causes a real caught evaluator panic, obtains the failed job through public HTTP, reads the actual served OpenAPI document, and asserts membership in the named test. Existing exact panic-code, causal failure, boot-fault and FIFO continuation assertions remain. |

Expected static states, progress values, error codes and admission positions remain in named tests.
For full immutable-record/replay laws, the raw earlier and later observations are passed to the test;
the test itself asserts their equality with native expected/observed diagnostics. No fields are
normalized or omitted: identities, timestamps, progress, configuration, provenance, errors and results
all remain covered. Both records concern one coherent law; they are not a bag of unrelated contracts.

### Preserved schedules and ownership

The order of admissions, start gates, point gates, cancellation requests, commit gates and releases
is unchanged. Queued cancellation still prevents evaluation; running cancellation still retains the
same completed points and withholds partial results; both commit-race orders and late/repeated
terminal outcomes remain covered. The FIFO tests now assert all start/point/commit events rather
than hiding an identity comparison in the completion helper. Ordinary failure/panic continuation,
runtime-fault cause preservation, cross-project/global ordering, busy shutdown, disconnect survival
and actual TUI cancellation remain intact. Permits, HTTP sessions, temporary roots, workers,
service threads and process cleanup retain their existing ownership and teardown paths.

No production Rust, core numerical calculation, scientific fixture, equation, workload revision,
provenance definition, dependency, tool, collector, worker count, timeout or coverage threshold
changed in this correction. No production test hook/private-helper test was introduced.
The distance reference SHA-256 remains
`f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`.

### Exact correction files

- [crates/sls-server/tests/fixtures/controlled.rs](../../crates/sls-server/tests/fixtures/controlled.rs)
- [crates/sls-server/tests/runtime.rs](../../crates/sls-server/tests/runtime.rs)
- [crates/sls-server/tests/support/endpoints.rs](../../crates/sls-server/tests/support/endpoints.rs)
- [crates/sls-server/tests/http.rs](../../crates/sls-server/tests/http.rs)
- [crates/sls-server/tests/http/budget.rs](../../crates/sls-server/tests/http/budget.rs)
- [crates/sls-server/tests/http/propagation.rs](../../crates/sls-server/tests/http/propagation.rs)
- [crates/sls-server/tests/http/sweeps.rs](../../crates/sls-server/tests/http/sweeps.rs)
- [crates/sls-server/tests/e2e/distance.rs](../../crates/sls-server/tests/e2e/distance.rs)
- [crates/sls-server/tests/support/mod.rs](../../crates/sls-server/tests/support/mod.rs)
- [docs/api/openapi.yaml](../../docs/api/openapi.yaml)
- [docs/api/implemented-openapi.json](../../docs/api/implemented-openapi.json)

Also updated this report, the ticket10 issue and the ticket index as prose/status only.
The saved pre-edit snapshots for ten of the eleven code/schema files are under
`/tmp/sls-ticket10-before-standards-fix`; their [review delta](/tmp/sls10-kimi-corrections-reviewed-delta.patch)
is available for inspection. The support/mod.rs correction is solely the raw framing field rename
from observed/expected to content_length/body_bytes, with its comparison moved into the test.
The entire original ticket10 file list remains in the historical record below.

### Focused omission negative control

Temporarily removed worker_panicked from the served JSON artifact only, ran the new named
public-contract test once, and restored the exact corrected bytes in a finally block before the
full gate. The test failed at its native assertion with the 12 served allowed codes and actual
terminal code worker_panicked. [Negative-control log](/tmp/sls10-kimi-panic-schema-negative.log).
This intentional non-acceptance run proves the omission is detected; it is not a gate retry or a
substitute for complete CI. The corrected candidate then passed the full suite including that test.
No additional validation dependency is used.

## Definitive post-correction full gate

Command: **plain `mise run ci`**, after the last source/test/schema edit and negative-control restore.
Result: **PASS, 18/18 stages, 816/816 instrumented tests, zero skips/retries**.
Dedicated smoke 16/16; unit 34/34; integration 649/649; E2E 117/117; doctests pass.
The integration total includes 48 controlled runtime HTTP tests, one more than the reviewed candidate.
No NEXTEST_TEST_THREADS override or overlapping collector was used. The %6m pool, owned runtime/profile
staging, full copy-back, all deadlines and 95/95/90 plus per-file 90 gates remain unchanged.

- [Actual complete log](/tmp/sls10-kimi-corrections-ci.log), SHA-256 `2addefb7ad3daf880a7fda601abd3064bba96324cb6d1bd17544a90046e5ea92`.
- [Stage snapshot](/tmp/sls10-kimi-corrections-stages.tsv).
- [Coverage snapshot](/tmp/sls10-kimi-corrections-summary.json).
- All required reports/artifacts were verified by ci:artifacts.

| Coverage  | Covered/total | Percentage |
| --------- | ------------- | ---------- |
| Lines     | 3395/3531     | 96.148400% |
| Functions | 354/370       | 95.675676% |
| Regions   | 5263/5639     | 93.332151% |

Minimum per-file line coverage: **90.243902%**.
Production function/line/region totals are unchanged. The one-line/one-region coverage variation
against the original 815-test run is the already documented scheduling-sensitive monitor error path;
this does not claim universal timing reliability or explain historical timeout events.

| Stage              | Result | Seconds |
| ------------------ | ------ | ------- |
| `ci:preflight`     | PASS   | 0       |
| `fmt:check`        | PASS   | 1       |
| `check`            | PASS   | 1       |
| `test:smoke`       | PASS   | 2       |
| `clippy`           | PASS   | 1       |
| `docs`             | PASS   | 2       |
| `lint:workflows`   | PASS   | 0       |
| `lint:shell`       | PASS   | 0       |
| `lint:spelling`    | PASS   | 0       |
| `machete`          | PASS   | 1       |
| `deny`             | PASS   | 1       |
| `lint:commits`     | PASS   | 1       |
| `test:unit`        | PASS   | 3       |
| `test:integration` | PASS   | 2       |
| `test:e2e`         | PASS   | 6       |
| `test:doc`         | PASS   | 0       |
| `coverage`         | PASS   | 20      |
| `ci:artifacts`     | PASS   | 0       |

Only the report/ticket/index prose follows this verified state. Post-gate `mise run fmt:check` and `mise run lint:spelling` passed; logs are `/tmp/sls10-kimi-prose-check.log` and `/tmp/sls10-kimi-prose-spelling.log`. The byte-identity check against `/tmp/sls10-kimi-verified-source-hashes.json` confirms that verified source/test/schema files are unchanged.
The accepted implementation is based on `e9c656aaef86181c5d34e943cf999e72eea1c103`; the parent authorized its feature commit after this prose-only finalization.

## Separate correction standards audit and deferrals

**EO:** new observation ports expose raw evidence to caller-owned reports; private immutable records
and constructors bind values only. The observed gate owns its existing permit and event history;
its methods perform resource/report behavior. No new interior mutability, global registry, downcast,
static namespace, stored-result getter or test-only production interface was added. No expected
job/record/code predicate remains in the corrected fixture output paths.

**Angry Tests:** every affected native test has one expression with one assertion, a verb-led name,
fewer than twelve nonblank body lines after rustfmt, and explicit expected/observed diagnostics.
The comparison is visible in the named test, including complete immutable records and complete
replay tables. Controlled collaborators synchronize or fail evaluation; they do not assert for the
test. Fixtures still reject unusable resource/protocol input, but they no longer judge the tested
record equality, queue identity/order or code-enum membership. No sleep, retry, omitted assertion,
weakened expectation or serialized-away race was used. The independent Kimi re-review accepted these corrections using the method recorded above;
automated success remains separate from the design audit.

Optional initial-report observations 2–6 remain explicitly deferred: broad scenario-selector splitting,
per-row distance-grid validation efficiency, shared checkpoint boilerplate, a dedicated angular
point port instead of the existing singleton composition, and moving teardown drain policy out of
Drop. The small evidence/record report split is required for Major #1, not a claim those optional
refactors are complete. The tuple/yield nits and admission-to-enqueue informational observation
remain unchanged. The dead worker_evaluation_failed cleanup is also deferred; Runtime is intercepted
before terminal publication, and that unreachable mapping was not advertised as a supported outcome.
These choices keep the correction scoped to the mandatory findings, without numerical or operational
contract expansion. Independent acceptance has been received and the parent authorized this
worktree commit; the parent owns subsequent integration and fresh main verification.

## Pre-review implementation record (historical)

The following records the original 815-test candidate reviewed by Kimi. Its original manual
standards conclusion missed the confirmed fixture assertion issue and is superseded by the
correction audit above. Its prior gate hashes, failed-run history and operational decisions are
preserved; they do not replace the definitive 816-test correction gate.

### Baseline and isolation

- Accepted baseline and unchanged HEAD: `e9c656aaef86181c5d34e943cf999e72eea1c103`.
- Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_c729djja7i-1/system-level-simulator`.
- BB parent link is intact with notifications `auto`, checked at handoff.
- The parent confirmed accepted ticket09 integration and complete plain main CI before launch.
  This thread did not run or modify main, start tickets 11–16, spawn another thread/agent,
  request an independent review, or create a commit.
- Read the project/contributor/EO/Angry policies, specification, ticket10, current development,
  pipeline/smoke/timing guides, accepted scientific contracts, implemented API, and separately
  the future API/schema proposals. Testing boundaries are confirmed by the launch instruction.
- Ran `mise trust`, `mise install --locked` (all pinned tools already installed), and
  `mise run hooks:install`. No hook bypass or dependency/toolchain change was made.
- The default execution sandbox failed before running its first command with
  `bwrap: setting up uid map: Permission denied`. Approved elevated executions were used
  for this worktree; that did not change the project gate or its environment variables.

### Operational contract

The [pre-implementation record](10-operational-contract.md) resolves the operational proposal
subset as concrete ticket10 engineering choices, not earlier interview approvals.

1. The single service request boundary serializes admission. A strictly increasing boot-local
   `admission_sequence` defines global FIFO order across projects; clocks and UUIDs never break ties.
   There is exactly one owned evaluation worker and one unbounded admission channel per shared boot.
   There is no per-project worker, bounded-capacity/backpressure promise, idempotency-key contract,
   or silently dropped successful admission. Storage/channel failure remains a real error;
   allocator abort/OS termination remains abrupt termination, without a persistence claim.
2. Admission publishes queued plus immutable resolved inputs/provenance before enqueueing and returns
   202 without awaiting numerical work. HTTP status, results and project requests remain available
   while evaluation is blocked. Closing the HTTP client, CLI wait or monitor does not request cancel.
3. States are queued, running, succeeded, failed and cancelled. Every job has
   cancellation_requested and completed/total point counts. Started time exists only after start;
   terminal publication adds finished time. Terminal jobs are immutable.
4. Per-job owned OS file locks serialize start, progress, cancellation, observation and terminal
   publication. Queued cancel commits cancelled and returns 200, preventing evaluator invocation.
   Running cancel records the flag and returns 202 until cooperative termination. Repeated requests
   are safe; late cancel returns 200 and the actual unchanged terminal record.
5. A cancellation recorded before terminal commit wins over a not-yet-committed success or numerical
   failure. Completion already committed wins over late cancellation. Runtime faults terminate the
   boot rather than becoming fabricated scientific failure/success. There is no competing outcome.
6. Scalar execution checks before/after its one point. Angular/distance execution checks before
   each point and after the last; intervening checks also publish the preceding successful point.
   A point whose guard already permitted execution may finish after cancellation is recorded.
   Progress counts only successfully evaluated points, including such in-flight points. The controlled
   three-point sweep tests deliberately cancel after the second point's guard passed and retain 2/3;
   the final-commit race can retain N/N with state cancelled. No wall-clock cancellation bound is claimed.
7. Only succeeded exposes a complete result. Failed/cancelled jobs retain truthful progress and
   diagnostics, without partial tables. Result unavailability returns 409 result_not_available with
   job_state, so clients can distinguish pending from terminal unavailability. Complete metadata/result
   visibility is atomic. During execution an atomic eight-byte progress sidecar avoids rewriting frozen
   inputs; observations take the same lock, and terminal records embed their final progress/result.
8. Ordinary numerical/collaborator failure publishes failed and releases the FIFO worker. A caught
   evaluator unwind publishes worker_panicked and continues; the panic hook retains its diagnostic,
   without downcasting. Evaluators must release owned resources on unwind and remain usable.
   Runtime/storage/channel faults preventing truthful execution/publication fail the boot with the
   original owned error. Unexpected worker termination also fails the service; it is not served forever
   as running. Worker teardown joins before boot storage is removed. Stop is cooperative; arbitrary
   blocking third-party evaluators cannot be forcibly killed as Rust threads.
9. Shutdown returns 409 server_busy while any job is queued/running, including a requested running
   cancellation. Rejection leaves admission and FIFO operation intact. Idle shutdown serializes with
   admission, returns 202 draining, stops accepting requests and joins/releases the owned runtime.
   Cancelled terminal queue entries do not count as active work. Restart/reopen remains ticket11.
10. The actual TUI accepts `c <job UUID>` plus Enter through the same empty-object public HTTP cancel
    route external clients use. It monitors the actual outcome; it gains no editor/submission/export.
    CLI wait/detach retain their contracts; wait now recognizes queued and cancelled states.

### Implementation boundaries

- Server: immutable evaluator/snapshot collaborators, narrow scalar/cooperative evaluation contracts,
  owned worker/session/inbox/boundary objects, file-backed lifecycle and coherent observations,
  global admission ordering, cancellation and busy shutdown. No mutable global registry, shared
  mutable domain cache, Mutex/RefCell shortcut, production delay flag or fake workload kind.
- Numerical core: only the cancellation-neutral indexed distance row/report boundary is added;
  complete distance evaluation composes that same calculation. Angular runtime steps use genuine
  singleton evaluations of the accepted angular engine over the already resolved full grid.
  Core consumes no HTTP, TUI, serde, project storage or cancellation type.
- Wire/client: buffered JSON normally advertises its exact known length, avoiding tiny_http's
  default large-response chunking and the pinned client's byte-at-a-time streaming JSON path.
  Existing loopback NODELAY, owned HTTP sessions, result-envelope ownership projection, request
  limits, host checks, structured errors, discovery and lifecycle protections are retained.
- Capabilities and both implemented schema artifacts agree with runtime: submission/cancellation
  true, durability/exports false, all seven workloads and all six unique scientific revision selections
  remain present (angular/scalar array workloads share their accepted array revision). Future proposal
  files are unchanged; manifest/export and later scientific scope remain deferred.

### Acceptance and race evidence

| Contract                               | Evidence through the intended boundary                                                                                                                                                                                                                                                                                         |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Queued/running/terminal lifecycle      | Seven unit tests use the production crate-public JobLifecycle port with real scalar evaluation; four more use the public evaluator/boundary contracts for version, damage and cancellation checks. No private helper is tested.                                                                                                |
| One worker, FIFO and project isolation | Runtime HTTP fixtures block real evaluation at owned channel events, admit three jobs across two projects, observe queued/running states and global sequences, then prove evaluation order. GET and cancel through a foreign project return 404.                                                                               |
| Responsiveness                         | Real HTTP health, job status, pending result and new-project registration complete while evaluation is event-blocked.                                                                                                                                                                                                          |
| Queued cancellation                    | Cancelled work retains zero progress/no start time and never produces the next evaluation event; a later admitted job does. Repeated queued cancellation returns the identical complete record.                                                                                                                                |
| Running cancellation/progress          | Controlled scalar and actual angular/distance evaluations cooperate through the same progress port. Sweeps retain 2/3 completed points under the explicitly guarded in-flight schedule and expose no partial result. Already queued work starts after running cancellation.                                                    |
| Completion/cancel arbitration          | A final evaluator gate holds after numerical completion/progress and before commit; cancellation wins there. Committed succeeded/failed jobs remain entirely unchanged under late/repeated cancellation, and the HTTP response equals the complete actual terminal record.                                                     |
| Failure and worker fault policy        | Ordinary failure and caught panic release the next queued project; stable error/causal diagnostics are checked. An explicit runtime failure terminates and joins the boot with its original cause.                                                                                                                             |
| Shutdown and cleanup                   | Busy shutdown returns 409 and FIFO still executes all admitted work. Retained idle-shutdown/lifetime tests and owned controlled teardown cancel, drain and join; fixture permits release on unwind.                                                                                                                            |
| Disconnect survival                    | The submitting HTTP client drops while evaluation is gated; the same owned service subsequently completes the admitted numerical job. Existing monitor/server-disconnection regressions remain.                                                                                                                                |
| Actual TUI and smoke                   | A compiled sls monitor sends `c UUID`; the fixture observes cancellation_requested via public HTTP, releases its real numerical evaluator, and checks cancelled plus the rendered 0/1 terminal row. The service, child and stdout reader are owned and joined/reaped. All 15 prior compiled numerical/lifecycle smokes remain. |
| Scientific invariance                  | All retained independent scalar, array, angular, LOS/budget and 194-row distance reference/replay tests pass. No equations, reference data, tolerances, workload revisions or scientific provenance were changed.                                                                                                              |

The final suite contains 47 controlled runtime HTTP tests, 34 unit tests in total,
648 integration tests in total, 117 E2E tests and 16 smoke tests. The native endpoint
replay assertions replace one five-property Boolean bag with five separate tests;
all prior properties remain checked. Replay fixtures now observe one explicit contract:
snapshot-only checks evaluate the complete original workload; numerical replay still
executes both jobs and compares every row. Existing angular replay macro use was
replaced with native single-assertion tests. No test is ignored, removed without an
assertion-preserving replacement, retried to obtain acceptance, or reclassified to relax timeouts.

Scientific fixture identity: `docs/science/reference/distance/independent.json`
SHA-256 `f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`, unchanged.
No file under docs/science, Cargo.lock, mise.toml or .config/ci changed.

### Final complete local gate

Actual final command: **plain `mise run ci`**, after the final source/test/fixture edit.
No NEXTEST_TEST_THREADS override, sampler, tracer, pressure writer or overlapping collector.
The accepted %6m profile pool, owned runtime/profile staging, complete profile copy-back,
all workers/deadlines and 95/95/90 plus per-file 90 gates remain unchanged.

- Result: **PASS, 18/18 stages, 815/815 instrumented tests, zero skips/retries**.
- Dedicated smoke 16/16; unit 34/34; integration 648/648; E2E 117/117; stable doctests pass.
- [Actual final log](/tmp/sls10-ticket10-complete-ci.log), SHA-256 `724b50435f95badd9759b882672282a95480a2d6576f6af6c963f8a94a85c201`.
- [Stage snapshot](/tmp/sls10-ticket10-complete-stages.tsv) and
  [coverage snapshot](/tmp/sls10-ticket10-complete-summary.json).
- All required reports/artifacts are present; the final raw-profile collection preserves
  the accepted signature/slot naming and complete reporting process.

| Coverage  | Covered/total | Percentage |
| --------- | ------------- | ---------- |
| Lines     | 3396/3531     | 96.176720% |
| Functions | 354/370       | 95.675676% |
| Regions   | 5264/5639     | 93.349885% |

Minimum per-file line coverage: **90.243902%**
(`sls-server/src/lib.rs`).

| Stage              | Result | Seconds |
| ------------------ | ------ | ------- |
| `ci:preflight`     | PASS   | 0       |
| `fmt:check`        | PASS   | 0       |
| `check`            | PASS   | 1       |
| `test:smoke`       | PASS   | 0       |
| `clippy`           | PASS   | 1       |
| `docs`             | PASS   | 1       |
| `lint:workflows`   | PASS   | 0       |
| `lint:shell`       | PASS   | 0       |
| `lint:spelling`    | PASS   | 0       |
| `machete`          | PASS   | 0       |
| `deny`             | PASS   | 6       |
| `lint:commits`     | PASS   | 1       |
| `test:unit`        | PASS   | 1       |
| `test:integration` | PASS   | 2       |
| `test:e2e`         | PASS   | 6       |
| `test:doc`         | PASS   | 0       |
| `coverage`         | PASS   | 20      |
| `ci:artifacts`     | PASS   | 0       |

Only this report, ticket/index status and operational prose follow that source state.
Post-gate prose checks passed: `mise run fmt:check` and `mise run lint:spelling`. Logs are `/tmp/sls10-final-prose-check.log` and `/tmp/sls10-final-prose-spelling.log`. No source/test file changed after the full gate.

### Failed gates and diagnosis limits

Earlier logs remain failed evidence, not alternate acceptance:

- `/tmp/sls10-ci-first.log` through `/tmp/sls10-ci-seventh.log`: integration failures during
  asynchronous conversion, including retained angular deadline failures and controlled teardown.
- `/tmp/sls10-ci-eighth.log`: all 802 instrumented tests passed, but function coverage 94.35%
  and two per-file line gates failed. Superseded non-cooperative paths were removed through the
  scalar/cooperative contract split; no measurement exclusion or threshold changed.
- `/tmp/sls10-ci-ninth.log`: one shell sequence mistakenly continued into a gate after its preceding
  edit script failed before writing. This accidental unchanged run also failed coverage and is not
  acceptance evidence. The script was corrected and its actual refactor independently compiled.
- `/tmp/sls10-ci-tenth.log`: an early-return cancellation fixture exceeded the fast deadline;
  ordinary teardown was changed from induced runtime failure to explicit cooperative cancel/drain/join.
- `/tmp/sls10-ci-verified.log`: a later final candidate failed the retained 33-point snapshot replay
  deadline at 106 ms. The focused replay observation refactor preserves every assertion and removes
  unrelated second-job/result work from snapshot-only checks.
- `/tmp/sls10-ci-eleventh.log`, `/tmp/sls10-ci-final.log` and `/tmp/sls10-ci-handoff.log` are earlier
  successful source states (802, 804 and 808 tests). They do not replace the actual final 815-test gate.

Finite diagnostics identified real added costs without establishing universal timeout causality:
checkpoint byte reads fell from 9,762 to 407 in the same tiny three-point case after buffering;
separate project-record reads fell from 351 to 10. The 65-row trace exposed chunked buffered output
and the pinned client's streaming decoder. Paths:
`/tmp/sls10-checkpoint-{unbuffered,buffered}-diagnostic.log`,
`/tmp/sls10-project-read-counts-{before,after}.json`,
`/tmp/sls10-project-{unbuffered,buffered}.trace`, `/tmp/sls10-table-phase.trace`,
and `/tmp/sls10-{table,fifo}-direct*.log`.
These traced/direct runs are diagnostics, not passing gate substitutions. Individual scheduling/host
transient causality remains unproven. Ticket09's historical uncertainty is not relabeled as resolved,
and the final passing worktree gate is not a guarantee of universal host timing or main acceptance.

### Original manual standards audit (superseded by the confirmed finding)

**EO:** reviewed constructors, represented entities, private fields, trait surfaces, effects and errors.
Constructors bind supplied values/collaborators; launch/serve/observe behavior acquires resources.
Collection, per-job lifecycle and active-job observation have distinct responsibilities (3/4/1
behavioral methods respectively); worker/session/evaluator and workload objects remain below five.
Kernel file/channel/thread effects are explicit owned resources with RAII, rather than mutable
application state hidden behind interior mutability. Scalar and cooperative contracts replace the
optional progress collaborator and obsolete paths. Wire records remain mechanical. Core row/report
ports still compute science through caller-supplied representation, without stored-result getters.
No test-only production hook, downcast, static engine namespace or global registry was added.

**Angry Tests:** reviewed each new/changed assertion and fixture separately. New test bodies are
verb-led, one assertion expression, below twelve nonblank body lines after rustfmt, and exercise
contract behavior with expected/observed diagnostics. ID mismatches include both UUIDs; record
immutability mismatches include the expected and observed records. Fakes only control legitimate
collaborator events/errors; they never assert for tests or generate an expected scientific value
through the engine. Numerical reference data remains independent. New owned resources use ephemeral
ports/private temporary directories, bounded readiness/events, joined workers/readers and reaped
children, including failure cleanup. No arbitrary sleep, retry, giant observation workload, downcast,
ignored test or serialized-away race was introduced. Automated success is not claimed as design proof;
independent Kimi review remains pending, and no separate review was started here.

### Limits and next owner

Queue memory is unbounded; no new backpressure/persistence promise is implied. Abrupt process/OS kill,
allocator abort and an injected evaluator that never reaches a checkpoint cannot provide graceful
cleanup or durable recovery. Existing serialized HTTP request-body reading still has no server-side
body deadline; the new responsiveness guarantee concerns numerical work. No restart/reopen, export,
PDSCH, TUI editing/submission or later-ticket behavior is implemented. Main integration and a fresh
main gate belong to the parent after independent review and commit authorization.

All work remains uncommitted. No source/test/build/tooling edit is planned after the final gate.

### Exact changed files

Finalization additionally preserves [the original review](10-kimi-review.txt) and
[the accepted re-review](10-kimi-accepted.txt) verbatim.

- [.scratch/initial-sls/10-implementation-report.md](10-implementation-report.md)
- [.scratch/initial-sls/10-operational-contract.md](10-operational-contract.md)
- [.scratch/initial-sls/issues/10-queue-and-cancel-sweep-jobs.md](issues/10-queue-and-cancel-sweep-jobs.md)
- [.scratch/initial-sls/tickets.md](tickets.md)
- [crates/sls-cli/src/monitor.rs](../../crates/sls-cli/src/monitor.rs)
- [crates/sls-cli/src/submission.rs](../../crates/sls-cli/src/submission.rs)
- [crates/sls-cli/tests/e2e/main.rs](../../crates/sls-cli/tests/e2e/main.rs)
- [crates/sls-cli/tests/smoke/main.rs](../../crates/sls-cli/tests/smoke/main.rs)
- [crates/sls-cli/tests/support/cancellation.rs](../../crates/sls-cli/tests/support/cancellation.rs)
- [crates/sls-cli/tests/support/mod.rs](../../crates/sls-cli/tests/support/mod.rs)
- [crates/sls-core/src/array/sweep/distance.rs](../../crates/sls-core/src/array/sweep/distance.rs)
- [crates/sls-server/src/evaluation.rs](../../crates/sls-server/src/evaluation.rs)
- [crates/sls-server/src/evaluation_tests.rs](../../crates/sls-server/src/evaluation_tests.rs)
- [crates/sls-server/src/executor.rs](../../crates/sls-server/src/executor.rs)
- [crates/sls-server/src/jobs.rs](../../crates/sls-server/src/jobs.rs)
- [crates/sls-server/src/jobs/tests.rs](../../crates/sls-server/src/jobs/tests.rs)
- [crates/sls-server/src/lib.rs](../../crates/sls-server/src/lib.rs)
- [crates/sls-server/src/service.rs](../../crates/sls-server/src/service.rs)
- [crates/sls-server/src/workload.rs](../../crates/sls-server/src/workload.rs)
- [crates/sls-server/src/workload/array.rs](../../crates/sls-server/src/workload/array.rs)
- [crates/sls-server/src/workload/array/budget.rs](../../crates/sls-server/src/workload/array/budget.rs)
- [crates/sls-server/src/workload/array/budget/distance.rs](../../crates/sls-server/src/workload/array/budget/distance.rs)
- [crates/sls-server/src/workload/array/sweep.rs](../../crates/sls-server/src/workload/array/sweep.rs)
- [crates/sls-server/src/workload/propagation.rs](../../crates/sls-server/src/workload/propagation.rs)
- [crates/sls-server/tests/e2e/distance.rs](../../crates/sls-server/tests/e2e/distance.rs)
- [crates/sls-server/tests/fixtures/controlled.rs](../../crates/sls-server/tests/fixtures/controlled.rs)
- [crates/sls-server/tests/http.rs](../../crates/sls-server/tests/http.rs)
- [crates/sls-server/tests/http/budget.rs](../../crates/sls-server/tests/http/budget.rs)
- [crates/sls-server/tests/http/distance.rs](../../crates/sls-server/tests/http/distance.rs)
- [crates/sls-server/tests/http/propagation.rs](../../crates/sls-server/tests/http/propagation.rs)
- [crates/sls-server/tests/http/sweeps.rs](../../crates/sls-server/tests/http/sweeps.rs)
- [crates/sls-server/tests/runtime.rs](../../crates/sls-server/tests/runtime.rs)
- [crates/sls-server/tests/support/endpoints.rs](../../crates/sls-server/tests/support/endpoints.rs)
- [crates/sls-server/tests/support/mod.rs](../../crates/sls-server/tests/support/mod.rs)
- [crates/sls-server/tests/support/resources.rs](../../crates/sls-server/tests/support/resources.rs)
- [crates/sls-server/tests/support/terminal.rs](../../crates/sls-server/tests/support/terminal.rs)
- [docs/api/implemented-openapi.json](../../docs/api/implemented-openapi.json)
- [docs/api/openapi.yaml](../../docs/api/openapi.yaml)
- [docs/api/server-api.md](../../docs/api/server-api.md)
- [docs/development.md](../../docs/development.md)
- [docs/smoke-tests.md](../../docs/smoke-tests.md)
