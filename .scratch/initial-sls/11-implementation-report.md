# Ticket11 implementation report

Status: **implemented, independently Kimi-accepted, integrated and verified on main**.
Final local verification passed the complete gate recorded below after the first review's validation
finding was corrected. Independent re-review found zero Standards or Spec findings and accepted the
ticket for parent commit/integration. The accepted state is recorded in
[the review](11-kimi-accepted.txt).

## Scope and baseline

Baseline: `e4c9b19ec395a88b14e8af99297fca65c5b58cea`, accepted/integrated ticket10.
The parent reported that plain main CI passed before launch. Worktree:
`/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_wkadvcqg2k-1/system-level-simulator`.
Parent: `thr_zx8cr4r57b`. Product work is confined to ticket11 here; no main, review-thread or external-service
changes. The parent-approved planning sync below is the only change to future-ticket
notes. No commits were created.

## Parent scope synchronization (2026-11-15)

The parent subsequently supplied main commit `2e68668` (`docs(plan): defer PDSCH work
for future discussion`). Its exact spec and ticket13–16 planning documents are
incorporated here; the index keeps that scope plus this ticket11 handoff and pending-review
status. The original implementation baseline/HEAD above is unchanged. This was a
prose-only synchronization after final CI, with formatting/spelling checks; no rebase,
reset, stash or commit occurred. Main remains untouched. Automatic implementation
finishes ticket12 after its separate acceptance/integration, then stops; tickets13–16
are future discussion only. No PHY research, implementation or scheduling was started.
Parent notifications are confirmed `auto` for `thr_zx8cr4r57b`.

## Chosen contract and implementation

The [operational contract](11-operational-contract.md) was recorded before durable
execution changes. Project activation, rather than an impossible global scan of
arbitrary roots, performs recovery before registration/admission. Prior-boot queued
and running records become `failed/server_interrupted`, preserving original IDs,
submitting boot/sequence, configuration/provenance, completed progress and cancel
request. Recovery timestamps are terminal metadata. No computation resumes, no
partial or invented successful result appears, and existing terminal records remain
unchanged. Repeated recovery is idempotent; failed recovery publication prevents
opening and can be retried after storage repair. An unregistered store claiming
this boot's jobs is rejected, preventing an unexecutable queued record.

Canonical roots own `.sls/project.json`, an exclusive service-held `store.lock`,
and `.sls/jobs/` records. Same-boot clients share the lease; other boots cannot
recover/admit into a live store. Canonical aliases share the persisted UUID;
moved/copied initialized roots are rejected without migration. Leases remain held
until after the worker joins. User discovery and boot indexes never own project data.
Boot cleanup removes only recognized regular index/pending files and empty indexes;
it never recursively removes nested project stores or unknown entries.

One global FIFO admits only newly validated submissions. The serialized admission
order file belongs to the boot index; rejected configuration does not consume an
admitted slot. Historical boot IDs/sequences are retained, never re-enqueued or used
to replace another project's jobs. Listing groups boots by earliest parsed creation
time and boot UUID, then admission sequence and job UUID, giving a total stable order.

Schema-1 `RunValidity` is a public behavior. It rejects incompatible versions/models,
unresolved snapshots, inconsistent lifecycle/progress/causes, missing/invalid results,
foreign project records, mismatched UUID filenames and unknown job files. The pinned
observation schemas are read once into an immutable typed service/worker collaborator;
there is no mutable global cache. Historical result reads neither read TOML nor
recompute science. Compatible original engine identity is preserved. Metadata and the
complete scientific result share a single synchronized atomic file publication.
The file is flushed/synced, renamed in its own directory, then the parent is synced.
A post-rename sync failure may leave a complete visible record despite returning failure;
POST retries are not idempotent. This is not physical power-loss/media-corruption proof,
cryptographic integrity, or validation of arbitrary altered-but-well-formed scientific numbers.

The current prose/OpenAPI YAML/served JSON/capabilities describe durable jobs as true
and exports as false. Future proposals remain separate. Existing numerical engine,
all seven workloads/revisions, scientific fixtures, caller report ports, cancellation
linearization, progress/result withholding, discovery/abort/shutdown rules and CLI
wait/detach behavior are retained. No export or PHY work was added.

## Acceptance evidence

- Independent complete historical scalar fixture and public validity failures cover
  unsupported schema/model/record versions, missing defaults, invalid timestamps/state,
  missing or malformed results, invalid/empty/indexed causes and truncated JSON with causes.
- Actual owned service processes are killed at controlled public evaluator/checkpoint
  events with one queued follower. HTTP observes interrupted running/queued records,
  preserved progress/cancellation/input/boot identity, unavailable results and third-boot
  idempotence. No production workload or delay switch was introduced.
- Real project-filesystem permission denial exercises failed recovery publication,
  original-state preservation and repaired-store recovery. Corrupt count sidecars and
  impossible current-boot metadata fail usefully rather than creating plausible work.
- Completed/failed/cancelled history remains unchanged after real service restart;
  exact full result/input/provenance records survive edited invalid TOML. Distinct projects
  reopened in reverse order on one new service retain their respective results; foreign
  routes fail. Aliases, moved roots, corrupt metadata and competing live boot leases are checked.
- A complete 194-row distance result is reopened on the normal temporary project filesystem,
  outside optional pipeline staging. The host reports the checkout and `/tmp` as ext2/ext3
  and `/dev/shm` as tmpfs; no dedicated durability project is silently redirected to tmpfs.
- The real executable restart smoke closes its actual monitor, shuts down/reaps the first
  foreground service, removes TOML, launches a new boot, retrieves the historical result over
  HTTP and displays `gain 2 dBi at local zenith 122.5 deg, azimuth 32.5 deg` in the actual TUI.
- Child processes use owned handles, bounded readiness/exit, joined output readers and
  kill/reap on unwind. Gate visits release on drop. Injected corruption is restored only in
  its owned fixture after capturing the response so truthful idle shutdown can flush child
  instrumentation; production never repairs or deletes those records automatically.

Ordinary fixed-input HTTP, scalar lifecycle unit and CLI workflows use the existing explicitly
owned pipeline runtime root when provided; they are not restart-durability acceptance evidence. All real
lock/rename/file/parent-sync operations remain enabled. Dedicated crash/persistence projects
and restart smoke retain normal temporary filesystems. This staging adds finite fixture files;
128 MiB admission headroom remains neither a quota nor a universal capacity/timing guarantee.

## Independent review correction

The first independent Kimi review found no Standards violations and one Low Spec finding:
`exclusiveMinimum` was silently ignored by the typed observation validator. The correction adds
strict `number > exclusiveMinimum` enforcement and rejects unrecognized shape keywords instead of
silently dropping future constraints. The schema's `description` remains an explicitly accepted
documentation annotation. An audit of the pinned artifact found no other ignored validation keyword.

Public `RunRecord`/`RunValidity` regressions now reject zero gNB and negative UE
`array_power_gain_linear` through complete persisted budget records. Existing valid positive budget
records still pass the same validation path. No scientific result, schema constraint, numerical
fixture or other behavior was changed. The first Codex implementation thread hit its provider usage
limit before making this correction; the parent applied only this reviewed delta in the same
worktree. Independent re-review subsequently accepted the correction with zero further findings.

## Failure history and timing limits

No unchanged gate was retried to obtain acceptance. Workers, gates, dependencies,
assertions, thresholds, retries and suite selection were not weakened.

1. Focused fast diagnostic `/tmp/sls11-fast-diagnostic.log`: 13/251 timeouts without
   the pipeline staging root. This was not a complete gate. Subsequent changes reduced
   schema parsing and explicitly staged ordinary fixture projects.
2. First plain gate `/tmp/sls11-plain-ci-first.log`: failed integration, 679/681 passed,
   two existing sweep timeouts at 103–105 ms; E2E/coverage/artifacts did not run.
   Stage copy: `/tmp/sls11-plain-ci-first-stages.tsv`.
3. Second plain gate `/tmp/sls11-plain-ci-second.log`: integration 690/690 passed;
   E2E 147/150 passed, three CLI distance workflows hit their existing one-second
   child-response bound. Coverage/artifacts did not run. Stage copy:
   `/tmp/sls11-plain-ci-second-stages.tsv`.
4. Third plain gate `/tmp/sls11-plain-ci-third.log`: all ordinary suites and 893/893
   instrumented tests passed. Coverage failed only the unchanged per-file gate:
   jobs.rs 89.81% lines. Totals were 95.65% lines / 95.82% functions / 92.66% regions.
   Artifact validation did not run. Stage copy: `/tmp/sls11-plain-ci-third-stages.tsv`.
5. Fourth plain gate `/tmp/sls11-plain-ci-fourth.log`: integration 690/691 passed;
   one 33-row replay/provenance test timed out at 112 ms. Later stages did not run.
   Stage copy: `/tmp/sls11-plain-ci-fourth-stages.tsv`. The retained follow-up compiles
   the immutable observation schema once into typed wire records instead of repeatedly
   traversing untyped JSON schema fields; validation behavior remains unchanged.
6. Fifth plain gate `/tmp/sls11-plain-ci-fifth.log`: all 18 stages passed, with
   898/898 instrumented tests and 96.34% lines / 96.57% functions / 93.33% regions.
   This pass was superseded by the final missing-identity guard and two regressions.
7. Sixth plain gate `/tmp/sls11-plain-ci-sixth.log`: integration 690/691 passed;
   the same provenance replay test reached 102 ms. Later stages did not run.
   Stage copy: `/tmp/sls11-plain-ci-sixth-stages.tsv`.
8. Seventh plain gate `/tmp/sls11-plain-ci-seventh.log`: unit 28/34 passed; six
   scalar lifecycle trials reached 103–106 ms on normal temporary disk stores.
   Stage copy: `/tmp/sls11-plain-ci-seventh-stages.tsv`. Their ordinary fixture
   storage now honors the explicit owned runtime root; disk restart tests do not.
9. Eighth plain gate `/tmp/sls11-plain-ci-eighth.log`: smoke 17/17, unit 34/34,
   integration 691/691 and E2E 158/158 passed. Instrumented coverage stopped at
   899/900: `isolates_jobs_between_projects` reached 133 ms. All 137 available raw
   counter files were preserved, reports/artifact stage did not run. Its second
   project still used plain system-temp storage. That missed extra-project fixture
   and the analogous controlled responsiveness fixture now use their owned storage
   policy. Stage copy: `/tmp/sls11-plain-ci-eighth-stages.tsv`.

Fixed 20-process samples per each of two sweep assertions are retained in
`/tmp/sls11-sweep-{before,after,shared-schema,typed-schema}.{json,log}`. Initial medians
were 72.99/69.84 ms; the latest typed-schema medians were 65.59/60.76 ms. All fixed
sample assertions passed. These are sequential diagnostics, not nextest acceptance
or a reproduction/explanation of every timeout. The exact individual fourth/sixth timeout causes remain
unproven. No reliable host-wide timing claim follows from a finite sample or a worktree pass.

A bounded owned-process trace of one CLI distance workflow is
`/tmp/sls11-distance-sync.trace`, with raw test output and summary alongside it.
The traced run passed (1.39 s total); 323 parsed completed fsync calls summed to
0.243 s, maximum 1.835 ms. Tracing changes timing and split syscall lines are not all
included in that count. This establishes synchronization work, not the complete cause
of the three earlier child-response failures. Production checkpoint synchronization
was retained; ordinary CLI staging and the separate full disk restart check address
fixture ownership without weakening persistence or deadlines.

A further fixed 10-process boundary probe is `/tmp/sls11-boundary-probe.json`.
It measured roughly 22–23 ms of evaluation (including 11–12 ms checkpoints),
and 7–10 ms of record validation. The transport trace is
`/tmp/sls11-transport-probe.log`; the bounded syscall trace is
`/tmp/sls11-replay.trace`. Kernel CPU profiling was unavailable under the host's
`perf_event_paranoid=4`; host settings were not changed. All tagged source probes
were removed. The retained optimization reads only lifecycle state for idle checks
instead of materializing completed result trees, and deserializes configuration
without an intermediate JSON clone. The subsequent fixed samples are
`/tmp/sls11-sweep-activity-record.json`: medians 63.35/58.19 ms, maxima
67.92/62.64 ms, no failed assertions. This demonstrates bounded improvement,
not proof of the cause of every timed-out process or universally reliable timing.
The seventh/eighth failures are reported independently; no exact blocked syscall
was captured from those terminated processes.

Pre-gate compilation/format/lint issues were corrected: missing schema argument,
one test-function typo, nonminimal Boolean/bool assertion/collapsible-if lints and
YAML replacement indentation. YAML/served JSON equality is checked after formatting.
The initial process output reader closed too soon and caused fixture BrokenPipe diagnostics;
it now drains until EOF and joins. A deliberately corrupted registered job prevented
truthful shutdown, causing one targeted fixture timeout; owned corruption restoration
before graceful teardown fixes that fixture lifecycle without weakening server behavior.

## Final complete gate

Complete plain `mise run ci` passed after the review correction and final source/test edit:
`/tmp/opencode/sls11-exclusive-minimum-ci.log`, exit 0, all 18 stages. Only prose finalization
followed. No worker override, changed gate, overlapping collector or automatic retry was used.
The earlier ninth gate remains historical evidence for the pre-review implementation, not the final
source state.

| Stage              | Status | Seconds |
| ------------------ | ------ | ------- |
| `ci:preflight`     | PASS   | 0       |
| `fmt:check`        | PASS   | 1       |
| `check`            | PASS   | 1       |
| `test:smoke`       | PASS   | 3       |
| `clippy`           | PASS   | 2       |
| `docs`             | PASS   | 2       |
| `lint:workflows`   | PASS   | 0       |
| `lint:shell`       | PASS   | 0       |
| `lint:spelling`    | PASS   | 0       |
| `machete`          | PASS   | 0       |
| `deny`             | PASS   | 2       |
| `lint:commits`     | PASS   | 1       |
| `test:unit`        | PASS   | 4       |
| `test:integration` | PASS   | 2       |
| `test:e2e`         | PASS   | 7       |
| `test:doc`         | PASS   | 0       |
| `coverage`         | PASS   | 22      |
| `ci:artifacts`     | PASS   | 0       |

Dedicated suites: smoke **17/17**, unit **34/34**, integration **693/693**,
E2E **158/158**; zero doctests available. The full instrumented run passed
**902/902**, zero skipped, across 25 binaries. There are 86 added named tests
relative to the accepted baseline. Each new body passed the separate single-assertion
and fewer-than-twelve-nonblank-lines audit after formatting.

Coverage: **3,926/4,074 lines (96.37%)**, **395/409 functions (96.58%)**,
**6,123/6,560 regions (93.34%)**. Every measured file passed the unchanged 90% line
threshold; the minimum is `sls-server/src/lib.rs`, 37/41 (90.24%). All seven required
JUnit/HTML/LCOV/Cobertura/JSON/stage artifacts exist and are nonempty. Dedicated
disk-persistence fixtures retain their independent normal temporary project stores and
own cleanup.

Evidence copies: `/tmp/opencode/sls11-exclusive-minimum-stages.tsv` and
`/tmp/opencode/sls11-exclusive-minimum-summary.json`. SHA-256:

- Full gate log: `ed6098642571009d6c320fbe0d5bd4153a71f0853ba1a7e3084a3c8efb170292`.
- Stage TSV: `183e03e961422acb6784d4d0442378b7f67c9646fd5f9ace0e90bc15427ecaef`.
- Coverage summary: `97e0bf1c8ea9b3726c2982ae3174c734a52443287459345c2fa2a6e5a5b8d116`.

The final pass is finite worktree evidence, not a repaired-host or universal timing
claim. Earlier failures remain above; no physical power-loss, arbitrary numeric
integrity, automatic resumption, relocation migration, exports or later PHY scope
is claimed. Independent Kimi re-review accepted the implementation. Fresh plain main CI at merge
`6e72fef` also passed all 18 stages and 902/902 instrumented tests; its log is
`/tmp/opencode/sls11-main-ci.log`, SHA-256
`d02f11900c3d0cebedb4d9fd086a56e485961834db45ad3c01ad3c0738b7c8e1`.

## Separate manual EO / Angry Tests audit

EO: new resource/entity objects bind collaborators in constructors. Project/run state is
external filesystem state behind narrow contracts and owned OS locks; snapshots/results
are immutable wire publications. Queue messages carry a job path/UUID to the single owned
worker. The mutable lease vector represents explicitly owned OS resources in the HTTP
boundary and outlives the worker; it is not mutable simulation state or interior mutability.
Public inherent behavior is construction only; behavioral traits remain below five methods.
Typed schema/header records and the consuming result projection are mechanical serialization
boundaries. No numerical getters, setters, stateless namespaces, global caches, sentinel
roots, runtime downcasts or core serde/HTTP/filesystem dependencies were introduced.
Causes are retained as typed errors and traversed by structured HTTP error responses.

Angry Tests: added named tests are verb-led, one assertion expression, below twelve nonblank
body lines after rustfmt. Fixture behavior owns real directories/processes/events and returns
raw records/values/cause text through report ports; named assertions compare expected and
observed values. No internal expected-comparison-to-json-true oracle, scientific expected
value generated by production equations, arbitrary sleep, unsafe PID cleanup, new disabled
regression, hidden test macro script, timeout relaxation or blanket reclassification was added.
Heavy service restart/crash/filesystem tests belong to deep E2E; public record validity remains
fast integration. Existing independent scientific fixtures are unchanged. These are manual
findings, not certification by Clippy/coverage and not the requested independent Kimi review.

## Exact changed files

43 files against the implementation baseline above (tracked modifications plus new files),
including the five additional planning files copied from the parent-approved main update:

- `.scratch/initial-sls/11-implementation-report.md`
- `.scratch/initial-sls/11-operational-contract.md`
- `.scratch/initial-sls/issues/11-reopen-persisted-project-runs.md`
- `.scratch/initial-sls/issues/13-pin-pdsch-reference-contract.md`
- `.scratch/initial-sls/issues/14-report-pdsch-allocation-and-block-size.md`
- `.scratch/initial-sls/issues/15-predict-pdsch-bler-and-goodput.md`
- `.scratch/initial-sls/issues/16-reproduce-pdsch-reference-sweep.md`
- `.scratch/initial-sls/spec.md`
- `.scratch/initial-sls/tickets.md`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-cli/tests/support/persistence.rs`
- `crates/sls-server/src/archive.rs`
- `crates/sls-server/src/discovery.rs`
- `crates/sls-server/src/executor.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/jobs/tests.rs`
- `crates/sls-server/src/lib.rs`
- `crates/sls-server/src/record.rs`
- `crates/sls-server/src/record_schema.rs`
- `crates/sls-server/src/run_record.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/tests/e2e.rs`
- `crates/sls-server/tests/e2e/persistence.rs`
- `crates/sls-server/tests/fixtures/controlled.rs`
- `crates/sls-server/tests/fixtures/observation.rs`
- `crates/sls-server/tests/fixtures/persisted-element.json`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/http/budget.rs`
- `crates/sls-server/tests/http/propagation.rs`
- `crates/sls-server/tests/http/sweeps.rs`
- `crates/sls-server/tests/run_records.rs`
- `crates/sls-server/tests/runtime.rs`
- `crates/sls-server/tests/support/endpoints.rs`
- `crates/sls-server/tests/support/mod.rs`
- `crates/sls-server/tests/support/resources.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/persisted-observations-v1.json`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/local-pipeline.md`
- `docs/smoke-tests.md`
