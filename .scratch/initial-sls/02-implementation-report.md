# Ticket 02 corrected implementation handoff

Status: **completed; acceptance verified and independent Kimi re-review accepted**. All eight
confirmed correction requests are resolved. The parent authorized the final hook-protected ticket-02
commit; integration remains the parent's responsibility. This worktree does not modify main or start
later tickets or additional BB threads.

## Independent review completion

Review reference: @thread:thr_34yrwnyxgi. The parent confirmed that all original hard findings and all
eight correction requests are resolved, with no new hard violations or acceptance blockers. The Kimi
re-review used **two direct passes**, not parallel reviewers. The residual limitations below are
nonblocking and remain explicit; no later milestone behavior is claimed. The spelling configuration
recognizes only this exact opaque review identifier; no general spelling rule or gate was relaxed.

## Review location

- Worktree: `/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_wf76fxhkzc-1/system-level-simulator`
- Baseline: `2cf8df4c4ed4c04c7ab690c0b324c8ae3b279d87` (`main` baseline).
- The complete ticket-02 commit contains all 38 changed files listed below, including the formerly untracked implementation and fixtures. Its parent is the recorded baseline; the final response supplies the commit hash.
- Independent review input read in full: `/tmp/sls-ticket02-kimi-review.txt`.

## Issue-to-fix mapping

| Confirmed issue                                | Implemented correction                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Regression evidence                                                                                                                                                                                                                                                                                                                                                                             |
| ---------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1. Unconditional No jobs rendering             | `JobTable` validates the received page envelope, UUID/state/progress rows and cursor, then renders the actual items. Only an empty array renders No jobs. `Monitor` uses that table on every HTTP refresh. No production jobs were added.                                                                                                                                                                                                                                                                             | `displays_a_job_received_from_a_contractual_http_peer` drives the actual executable over nonempty fake HTTP data; `rejects_a_malformed_job_page_in_the_real_monitor` verifies nonzero exit. Public table tests cover each state, pagination and malformed collections/identity/progress.                                                                                                        |
| 2. Dead empty-string CLI seam                  | Replaced `Response::text` with `Invocation::action -> Result<Action, clap::Error>`. Main consumes that contract and `Application` dispatches its typed action.                                                                                                                                                                                                                                                                                                                                                        | Authored unit/integration checks remain, now on the production-used action seam. New tests distinguish Monitor, Serve and Shutdown, and version information. Complete help/version/unsupported-option/process regressions remain.                                                                                                                                                               |
| 3. Discovery collapsed all failures into stale | Only absent records, refused TCP listeners and valid ready health with a different boot UUID permit startup. Malformed/incompatible records, other I/O, malformed HTTP/JSON/schema, timeout and busy/draining health fail without replacement. Typed record/HTTP errors retain causes; health-schema and child-startup context also retain sources. Budgets remain one second for HTTP and five seconds for startup/lock acquisition.                                                                                 | Six controlled raw-peer deep tests cover protocol, JSON, schema, timeout, 503 and draining; each checks no replacement startup. Existing refused/mismatched/concurrent/lifetime-lock tests remain. The invalid-record process regression now asserts failure, unchanged evidence and no startup, deliberately replacing silent repair.                                                          |
| 4. Survival smoke asserted only JSON type      | The close observation captures original expected UUID and actual post-close HTTP UUID. A small assertion matcher expands to native `assert_eq!` on those values, exposing both UUIDs in failure diagnostics.                                                                                                                                                                                                                                                                                                          | `keeps_the_shared_server_alive_after_monitor_exit`; signal-interruption and explicit owned-shutdown regressions also remain.                                                                                                                                                                                                                                                                    |
| 5. Disconnected HTTP peer could end service    | Verified pinned `tiny_http` 0.12.0 source first: `respond_impl` already suppresses broken pipe, aborted, refused and reset errors. The adapter additionally narrowly classifies returned peer-close write errors (including NotConnected/WriteZero), reports connection-local delivery outcomes, and propagates other response/serialization errors. Fallible `recv` now preserves listener errors that the old iterator hid. Explicit shutdown remains a separate operation even if its requesting peer disconnects. | `retains_health_and_reuse_after_an_admitted_http_client_aborts` waits for 100 Continue, proving body reading has begun, then resets that connection and verifies health plus discovery reuse of the original UUID. No sleeps or abort-before-admission race. The review's specific EPIPE claim was inaccurate for this pinned library; the implemented distinction follows its actual behavior. |
| 6. Unknown/trailing route returned 501         | Canonical paths, methods and UUID job segments are checked before project lookup. Unknown/trailing paths return 404 route_not_found after shared transport validation. Only documented deferred shapes return 501. OpenAPI/prose distinguish the implemented slice and unavailable operations.                                                                                                                                                                                                                        | Trailing slash, invalid/unknown subpath, unknown action with valid UUID, unknown project route, deferred read/cancel/result, and submission tests verify status/code. The first two new route tests were run red against the old code (501 versus expected 404), then passed after correction.                                                                                                  |
| 7. Non-atomic project publication              | `LocalRecord` exclusively acquires a same-directory pending file, owns it only after acquisition succeeds, writes/closes it, then renames it. RAII removes pending files on failure. Project lookup ignores pending entries. This is visibility atomicity, not durable ticket-11 storage.                                                                                                                                                                                                                             | An already-open reader retains the complete original inode while a new reader sees the complete replacement. A forced rename failure preserves the destination and releases the pending file. The HTTP fault test inserts partial pending JSON before first registration so lookup must encounter it.                                                                                           |
| 8. Missing/stale shutdown lacked process tests | Discover-only shutdown remains nonzero for missing/refused discovery and does not initialize a replacement service.                                                                                                                                                                                                                                                                                                                                                                                                   | Two public executable tests assert exit 1 and absence of server startup artifacts in isolated missing/stale runtime locations.                                                                                                                                                                                                                                                                  |

## Preserved acceptance and scope

Plain `sls` opens a usable line-oriented monitor for the canonical current project through an automatic
shared loopback server. Concurrent starts remain serialized by OS startup/lifetime locks. Project
identities remain distinct by canonical root and stable within one boot. External HTTP uses the same
health/project/job-list endpoints. Closing or interrupting a monitor leaves the service alive; explicit
shutdown releases ownership and closes it. A real PTY smoke path remains. Every fixture isolates user
runtime/project paths and owns its process/thread cleanup, including failure paths.

No numerical engine, physical assumption, workload admission, scheduling, fake production job/result,
parameter editor, persistence milestone or later ticket was implemented. `sls-core` remains untouched
and free of HTTP/terminal dependencies. The runtime JSON OpenAPI deep-equals the YAML document;
future job/result designs stay separately named and do not claim working success routes.

## Final validation

`mise run fmt` completed. **The complete `mise run ci` passed all 18 stages after the final source,
test, fixture, dependency and embedded-contract changes.** No overlapping pipelines/coverage
collectors ran. The correction-gate output is at `/tmp/sls-ticket02-corrections-ci.log`. A final complete gate is also
run after these review-completion edits and before the authorized commit; its complete output is
retained at `target/ci/ticket-02-finalization-pipeline.log`. The final response reports that gate
result and current metrics. Correction-gate evidence is retained here:

- [Complete final pipeline output](../../target/ci/ticket-02-corrections-pipeline.log)
- [Current complete ticket pipeline output](../../target/ci/ticket-02-complete-pipeline.log)
- [Stage measurements](../../target/ci/stages.tsv)
- [Coverage summary](../../target/coverage/summary.json)
- [HTML coverage](../../target/coverage/html/index.html)
- [Smoke JUnit](../../target/nextest/smoke/junit.xml)
- [Final instrumented JUnit](../../target/nextest/ci/junit.xml)

| Suite                                   | Passed | Execution time |
| --------------------------------------- | -----: | -------------: |
| Smoke                                   |      8 |        0.052 s |
| Unit                                    |     23 |        0.037 s |
| Integration                             |     56 |        0.194 s |
| E2E (including raw-peer timeout checks) |     44 |        2.408 s |
| Full instrumented run                   |    131 |        2.478 s |

Zero skips/retries. Suite execution time is not individual-test latency; unchanged 100 ms fast,
2 s smoke and deep-suite deadlines all passed. Advisory, source, duplicate-version and license gates
passed. No thresholds, regression selection or standards were weakened.

Coverage: **878/917 lines (95.75%), 107/109 functions (98.17%), 1353/1480 regions (91.42%)**.
Every measured file passed 90% lines; the minimum is `sls-server/src/lib.rs` at 90.24%. The instrumented
unit/support code is included normally; these percentages are not scientific validation.

An earlier correction pipeline reached coverage with 126 tests but failed at 94.98% lines. The
uncovered paths exposed the weak pending-file schedule; that regression was strengthened and meaningful
canonical deferred-route tests were added. The complete pipeline was then rerun and passed as recorded
above. The original pre-review 93-test pipeline is superseded, not reused as final evidence.

```text
stage	status	duration_seconds
ci:preflight	PASS	0
fmt:check	PASS	1
check	PASS	0
test:smoke	PASS	0
clippy	PASS	1
docs	PASS	1
lint:workflows	PASS	0
lint:shell	PASS	0
lint:spelling	PASS	0
machete	PASS	0
deny	PASS	1
lint:commits	PASS	0
test:unit	PASS	1
test:integration	PASS	0
test:e2e	PASS	3
test:doc	PASS	1
coverage	PASS	10
ci:artifacts	PASS	0
```

## Separate EO and Angry Tests review

Reviewed the changed production and fixture objects independently of automated success. Constructors
bind inputs; resource acquisition, validation, parsing and rendering occur in explicit behavior.
Entity state is private and immutable; wire records stay at serialization seams. Public behavior uses
narrow traits, with no stateless utility namespace, mutable registry/cache, runtime implementation
inspection, or transport dependency in the numerical engine. Error enums are matched through their
explicit variants. OS handles, channels, files and process lifetimes have explicit resource ownership.
The pending-file guard begins ownership only after exclusive creation succeeds.

All **131** formatted test bodies have one assertion expression and a diagnostic, verb-led names,
and fewer than twelve nonblank lines (maximum **11**). The survival matcher only captures one
observation and expands to the native expected/actual equality assertion; fixture methods contain
resource acquisition/observation rather than assertions. Real-resource readiness is bounded/event
based. The timeout fixture withholds a reply until release; it does not sleep or widen production
budgets. No numerical expected value is derived from the implementation.

## Additional review observations assessed

- **Crashed-boot artifact leak fixed:** while holding the exclusive service lifetime lock, startup
  reclaims recognized `projects-<UUID>` directories and regular `server.pending` files. It leaves
  unowned names and symlink roots alone. A public service-start regression checks old artifacts are
  removed and an unowned directory remains. No durable run storage is deleted or claimed.
- **Scenario-label fixtures retained where already useful:** they parameterize owned boundary
  observations and fail on unknown labels; they are not mutable production registries. New monitor,
  stopped-service, record-publication and controlled-peer observations have separate resource-focused
  fixtures. A wholesale fixture hierarchy rewrite adds no confirmed contract fix here and is deferred;
  no EO exemption is claimed for those fixtures.
- **Per-exchange HTTP agent retained:** construction/configuration remains in explicit boundary
  behavior, releases request resources deterministically, disables proxies/redirects and enforces the
  existing deadline. No global mutable pool was introduced. Persistent pooling is a separate measured
  performance/design choice, not required for this metadata tracer bullet.
- **OS-lock acquisition worker retained:** it owns the blocking file operation so callers can enforce
  the existing five-second deadline without sleeps/spinning. On timeout, its receiver is dropped;
  after the owner releases the lock, any delayed acquired handle is dropped rather than published.
  A blocked worker can remain until release or process exit; the executable performs this operation
  once per invocation. Replacing that mechanism is deferred without weakening its visible deadline.
- **Readiness frame text retained:** the fixture observes the documented user-visible monitor frame,
  not internal logs; it follows successful HTTP rendering and has a bounded channel wait. Changing
  that visible text requires deliberate fixture evolution, like the existing help snapshot.

## Remaining limitations and deliberate decisions

- Project IDs and metadata last for one boot. Atomic publication is not cross-restart persistence;
  `.sls/` durable runs, identity/recovery and job scheduling remain later tickets.
- The default service still admits no jobs. Nonempty monitor data exists only in contractual HTTP
  peer fixtures; no scientific workload or numerical result was invented.
- Commands are line-oriented (`q`/`r` plus Enter), with ANSI redraw for terminal output. A received
  cursor is disclosed as a first-page limitation; a full multi-page job UI belongs with real jobs.
- The service serializes metadata/body handling. A slow body sender can delay it because server-side
  body deadlines are not implemented. First-party deadlines remain bounded and now never trigger
  replacement of an unresponsive/busy service. Broader HTTP hardening remains outside these corrections.
- Streaming/chunked mutations remain unsupported (Content-Length, 64 KiB bound). Global Host and POST
  media/body validation precede route errors. Loopback single-user operation has no authentication/CORS.
- Linux is the locally verified host; no macOS hosted/Windows verification is claimed. Linux fixture
  forced cleanup uses validated PID file descriptors (kernel 5.3+); other Unix cleanup is guarded HTTP.
- Malformed/incompatible discovery now fails with preserved evidence instead of automatic overwrite.
  This intentionally corrects the earlier unsafe conflation; the documented explicit repair behavior
  and process regression preserve clear invalid-record handling and lifetime-lock protection.
- No remaining correction blocker is reported. Independent Kimi re-review is complete and accepted;
  the parent authorized the ticket-02 commit. Main integration is still pending.

## Complete ticket-02 changed files relative to baseline

- `.scratch/initial-sls/02-implementation-report.md`
- `.scratch/initial-sls/issues/02-open-project-through-shared-local-server.md`
- `.scratch/initial-sls/tickets.md`
- `Cargo.lock`
- `Cargo.toml`
- `_typos.toml`
- `README.md`
- `crates/sls-cli/Cargo.toml`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/main.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/tests/application.rs`
- `crates/sls-cli/tests/cli_contract.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/e2e/monitor.rs`
- `crates/sls-cli/tests/e2e/stopped.rs`
- `crates/sls-cli/tests/fixtures/default-help.txt`
- `crates/sls-cli/tests/fixtures/long-help.txt`
- `crates/sls-cli/tests/monitor_contract.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-server/Cargo.toml`
- `crates/sls-server/src/discovery.rs`
- `crates/sls-server/src/lib.rs`
- `crates/sls-server/src/project.rs`
- `crates/sls-server/src/record.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/tests/e2e.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/records.rs`
- `crates/sls-server/tests/support/mod.rs`
- `docs/api/future-openapi.yaml`
- `docs/api/future-server-api.md`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/smoke-tests.md`
