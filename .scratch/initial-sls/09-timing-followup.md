# Ticket 09 integration timing follow-up

Current status: pooling was accepted, but the second main gate failed. The new
owned-storage/HTTP ownership correction passed the final plain 18-stage gate
with 750 tests and independent Kimi third follow-up review (Standards 0 hard /
Spec 0). The parent authorized its corrective commit and retains fresh main
verification; see the second-main-failure section below.

Historical pooling status: corrective change accepted by independent Kimi follow-up review with zero
Standards and zero Spec findings; parent authorized the corrective commit. The
final plain pipeline passed all 18 stages. Main integration and its plain gate
remain with the parent. Scientific acceptance of `d87a38766f71745abd97100f4b0af42c2cd8aa22`
remains intact. This follow-up changes profiler resource ownership only; no product,
scientific fixture, HTTP assertion, workload, or numerical convention changes remain.
Worktree and parent are those recorded in [the implementation report](09-implementation-report.md).
Main was not modified here. No later ticket or new review/thread was started.

## Reproduced failure and mechanism

The parent's first plain main integration gate stopped at coverage: 749 tests,
745 passed, four HTTP fast timeouts at 143, 146, 223 and 228 ms. No artifact stage
ran. Original `/tmp/sls-main-ticket09-ci.log` is preserved verbatim at
`/tmp/sls09-followup-main-failure.log`; both SHA-256 values are
`74753a9f6052d901557f38cae21ecdb6b39ae6079dc6bdf014af75d3cff426bf`.
This supersedes the earlier worktree pass as evidence of integration reliability.

All diagnostics below were fixed, named experiments, not gate retries or substitute
acceptance. Coverage collectors ran sequentially. Samplers were read-only, event-bounded
by their child commands, and recorded monotonic time, process/thread waits, CPU, I/O
pressure and disk counters. No unrelated processes or host settings were changed.

1. Six-worker fixture experiments compared ext4 `/tmp` with tmpfs `/dev/shm`,
   including bounded owned fsync writeback, 480 cases. No failures or cases above
   100 ms occurred. Temporary-directory creation was about 0.108 ms; most fixture
   time was HTTP requests. This did not reproduce the full coverage pressure.
2. A temporary 8 KiB ureq buffer experiment reduced median fixture time from
   16.852 to 9.467 ms and removed two 135168-byte mappings. It was discarded:
   reducing response-header capacity would change an unrelated transport bound.
3. Reusing a fixture-owned HTTP session exposed delayed-ACK/Nagle latency: in a
   fixed 960-case factorial experiment, reuse without TCP_NODELAY exceeded 100 ms
   in 35/240 cases; reuse with TCP_NODELAY exceeded it in 0/240. The existing replay
   test failed at 103 ms and passed at 19 ms with NODELAY. Nevertheless the next
   **plain complete gate failed** at coverage (742/749 passed, seven timeouts),
   `/tmp/sls09-followup-plain-ci-first-failure.log`. Neither the production socket
   change nor the session fixture is retained; this was insufficient for the
   reported integration failure.
4. Output-sink comparison falsified the general file-versus-pipe explanation:
   direct-file coverage passed and buffered-pipe coverage failed five cases at
   207–659 ms. During this failure two test threads remained in `unlinkat` /
   `folio_wait_bit_common` for sampled spans of 575 and 598 ms. A subsequent probe
   identified actual job files under private `/tmp/.tmp*/projects-*/jobs` directories.
   This is a measured cleanup delay, not a numerical or HTTP assertion failure.
5. Moving only temporary directories to tmpfs still failed four tests at 216–241 ms.
   Their main process threads were in `close(3)` / `rq_qos_wait` for sampled spans
   of 184–198 ms. A separate decoded syscall trace identified descriptor 3 closes
   of instrumented test processes as LLVM `.profraw` files in `target/llvm-cov-target`.
   Trace overhead distorted the fast deadlines; that experiment was stopped after
   recording the mapping and is not timing or acceptance evidence. File descriptors
   have already disappeared from `/proc/.../fd` while a close waits, so the separate
   trace mapping must not be described as direct pathname capture of every stalled close.
6. A fixed untraced comparison ran pooled counters **first**, then PID-separated
   counters, under the same CI profile, default concurrency and current assertions.
   Pooled counters passed all 749; PID-separated counters failed four accepted UMa
   tests at 448–511 ms. Two failing process main threads spent sampled spans of
   469 ms in `close(3)` / `rq_qos_wait`. The sampler's maximum gap was 27.2 ms.

| Fixed profile comparison               | Pooled counters                                                                                  | PID-separated counters                 |
| -------------------------------------- | ------------------------------------------------------------------------------------------------ | -------------------------------------- |
| Command                                | `NEXTEST_PROFILE=ci LLVM_PROFILE_FILE_NAME=system-level-simulator-%6m.profraw mise run coverage` | `NEXTEST_PROFILE=ci mise run coverage` |
| Exit / test result                     | 0 / 749 passed                                                                                   | 100 / 745 passed, 4 timeouts           |
| Raw files / bytes                      | 126 / 3,411,144                                                                                  | 957 / 41,544,280                       |
| Total elapsed seconds                  | 21.715                                                                                           | 19.649 (reports not reached)           |
| Host CPU busy / I/O wait               | 57.37% / 0.12%                                                                                   | 61.46% / 2.05%                         |
| Aggregate vda write sectors / write ms | 1,389,192 / 17,638                                                                               | 1,744,616 / 66,435                     |

Host CPU had aggregate headroom; this is not evidence of CPU exhaustion. Disk counters
include all host traffic, not exclusively the tests. The recorded virtual disk has
`wbt_lat_usec=75000`; `/tmp` and the target directory use ext4 on `/dev/vda1`.
The concrete mechanism is filesystem blocking in ordinary fixture cleanup and
instrumented-process profile close, amplified by per-process raw-file allocation.
The controlled change removes that allocation pressure, reducing raw bytes 12.18-fold
and raw file count 7.60-fold in this experiment. No capture exists for the parent's
original four processes, so their exact individual waits remain unproven. No claim
of universally reliable 100 ms timing or a repaired host disk follows.

The pooled report matched **every per-file and total coverage summary metric** from
an earlier passing run of the same experimental source: 2941/3013 lines, 310/315
functions, 4629/4878 regions. These figures include the temporary socket change;
the final retained source restores the accepted production implementation. Final
baseline-source metrics must therefore be read from the final plain gate below.

## Retained correction and scope

`mise.toml` sets `LLVM_PROFILE_FILE_NAME=system-level-simulator-%6m.profraw` only
for the coverage task. Pinned cargo-llvm-cov 0.9.1 officially accepts that filename
option. LLVM's `%Nm` includes the binary signature and uses a locked pool of N
files for online counter merging. Removing `%p` permits reuse across nextest
processes. Six preserves the existing pool size observed on this six-vCPU host;
it bounds profiler files per signature, not nextest workers. Test execution remains
concurrent, including true concurrent-client/discovery/abort/shutdown scenarios.
The profiler's short counter-merge lock does not serialize test bodies.

All original coverage commands, clean-before-collection, reports, numerical
assertions, file/total thresholds, 100 ms fast deadlines, suite classifications,
zero retries and nextest worker configuration remain unchanged. No tmpfs selection,
Python, sampler, trace, network dependency or debug switch enters the gate/runtime.
No new Rust fixture is needed: all 749 unchanged tests and identical per-file coverage
provide the direct regression check for this mechanical collection change.

Primary sources checked on 2026-11-15:
[cargo-llvm-cov v0.9.1 source](https://github.com/taiki-e/cargo-llvm-cov/blob/v0.9.1/src/main.rs)
(filename override, current `%p-%Nm` default and target-directory ownership),
[v0.9.1 README](https://github.com/taiki-e/cargo-llvm-cov/blob/v0.9.1/README.md),
and [LLVM source-based coverage](https://clang.llvm.org/docs/SourceBasedCodeCoverage.html#running-the-instrumented-program)
(binary signature, merge-pool selection, locking and updating at exit). No tool version changes.

## Raw evidence and discarded diagnostics

- Filesystem experiment: `/tmp/sls09-followup-fs-experiment.py`,
  `/tmp/sls09-followup-fs-experiment.json`, `/tmp/sls09-followup-fs-summary.log`.
  An initial harness error is separately preserved as
  `/tmp/sls09-followup-fs-harness-error.{log,json}`; it is not successful evidence.
- Buffer/session/NODELAY: `/tmp/sls09-followup-{buffer,session,nodelay}-experiment.py`,
  corresponding `.json` and `-summary.log`; `/tmp/sls09-followup-buffer-trace-*`;
  `/tmp/sls09-followup-replay-{red,green}.log`.
- Sink comparison: `/tmp/sls09-followup-sink-experiment.py`,
  `/tmp/sls09-followup-sink-{direct-file,buffered-pipe}.log`,
  `/tmp/sls09-followup-sink-samples.json` and `-summary.log`.
- Filesystem/path probe: `/tmp/sls09-followup-unlink-experiment.py`,
  `/tmp/sls09-followup-unlink-{ext4-default,tmpfs-tempdirs}.log`,
  `/tmp/sls09-followup-unlink-samples.json` and `-summary.log`.
- Close probe: `/tmp/sls09-followup-close-experiment.py`,
  `/tmp/sls09-followup-close-profile-close.log`, `-samples.json`, `-summary.log`.
- Aborted trace: `/tmp/sls09-followup-profile-pid-files.{trace,log}`,
  `/tmp/sls09-followup-profile-trace-aborted.json`; not valid deadline evidence.
- Fixed pool comparison: `/tmp/sls09-followup-pool-experiment.py`,
  `/tmp/sls09-followup-pool-{pooled-counters,pid-counters}.log`,
  `/tmp/sls09-followup-pool-samples.json`, `-summary.log` and
  `/tmp/sls09-followup-pool-pooled-counters-summary.json`.
  Baseline summary: `/tmp/sls09-followup-before-pool-summary.json`.

## Final gate and separate standards audit

After restoring every experimental Rust edit, applying the sole retained tooling
setting, and formatting, **plain `mise run ci` passed all 18 stages**. It ran once
after that correction, without an external environment/concurrency override, trace,
sampler, other collector, retry or filter. Normal pipeline `NEXTEST_PROFILE=ci`
selection and the reviewed coverage-task setting apply. Output was redirected to a
regular file, not pipe-captured. No source/test/fixture/build/tooling edit follows
this pass; only final evidence/status prose and format/spelling checks follow.

Actual final log: `/tmp/sls09-followup-pooled-plain-ci.log`, SHA-256
`79ac8e880fac3255467f5b7d2e486d87a5d97ddbdf3766ac8ab72f5d9902cfd7`.
Preserved stage/coverage records: `/tmp/sls09-followup-pooled-plain-ci-stages.tsv`
and `/tmp/sls09-followup-pooled-plain-ci-summary.json`. Dedicated smoke 15/15,
unit 23/23, integration 595/595, E2E 116/116, full instrumented 749/749 passed,
with zero skips or retries. Stable-toolchain doctests also passed.

Final baseline-source coverage: 2939/3011 lines (97.6088%), 310/315 functions
(98.4127%), 4623/4870 regions (94.9281%); minimum measured-file line coverage
90.2439%. All unchanged thresholds passed. The raw counter pool held 127 files,
3,425,832 bytes, including instrumented process workflows. The scientific fixture
SHA-256 remains `f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`.

| Stage            | Result | Seconds |
| ---------------- | ------ | ------- |
| ci:preflight     | PASS   | 0       |
| fmt:check        | PASS   | 0       |
| check            | PASS   | 1       |
| test:smoke       | PASS   | 1       |
| clippy           | PASS   | 2       |
| docs             | PASS   | 1       |
| lint:workflows   | PASS   | 0       |
| lint:shell       | PASS   | 1       |
| lint:spelling    | PASS   | 0       |
| machete          | PASS   | 0       |
| deny             | PASS   | 1       |
| lint:commits     | PASS   | 0       |
| test:unit        | PASS   | 2       |
| test:integration | PASS   | 2       |
| test:e2e         | PASS   | 10      |
| test:doc         | PASS   | 1       |
| coverage         | PASS   | 21      |
| ci:artifacts     | PASS   | 0       |

Changed files are exactly `mise.toml`, `docs/local-pipeline.md`,
`docs/development.md`, `.scratch/initial-sls/09-timing-followup.md`,
`.scratch/initial-sls/09-implementation-report.md`,
`.scratch/initial-sls/issues/09-reproduce-los-reference-distance-sweep.md`,
`.scratch/initial-sls/tickets.md`, and the verbatim accepted review
`.scratch/initial-sls/09-pooling-kimi-accepted.txt`. The corrective baseline remains
`d87a387`; the parent authorized a Conventional Commits fix through the installed hook.

The correction has measured I/O evidence and a complete plain gate; it does not
certify host-wide timing reliability. Independent follow-up acceptance is recorded
below; another plain main gate remains with the parent. Scientific/reference acceptance is unchanged.

EO audit: no product entities, constructors, traits, domain state or error paths
change. The sole tooling setting configures an existing external profiling resource;
it adds no utility namespace, cache, getter, sentinel, swallowed failure or test-only
production seam. All experimental Rust source/test/dependency changes were restored.

Angry Tests audit: no test bodies, assertions, expectations, fixture ownership,
private paths, ports, readiness bounds or cleanup behavior change. No tests move
suites, disappear, retry, sleep, receive extra time or lose true concurrency. The
existing complete instrumented suite exercises the collector; per-file metric
comparison checks that pooling preserves observed coverage. Automated success alone
would not certify either audit.

## Accepted follow-up handoff

The parent reported independent Kimi follow-up acceptance: Standards 0, Spec 0,
no mandatory findings. The [verbatim accepted review](09-pooling-kimi-accepted.txt)
is preserved from `/tmp/sls-ticket09-pooling-kimi-accepted.txt`. It independently
checked the retained diff, official tool/runtime contracts, clean/report consumption,
per-file metrics, raw timing evidence and the final complete plain gate.

For chronology: the final 12:16 tooling edit added the retained coverage-task pool
setting and its explanatory comment after the experimental Rust edits were restored.
The failed 12:07 gate exercised the discarded HTTP/session approach. The final plain
gate followed the pool edit and formatting; all later edits only record prose,
status and the accepted review. Formatting and spelling checks cover those additions.

Residual optional observations remain explicit. Abnormal process termination may
leave a shared raw profile unusable; a crash already fails the gate, and the next
collection starts with the existing clean step. Independent cross-run comparison
showed one-line/one-region coverage jitter in monitor error paths; exact identity
was observed in the controlled same-source pool comparison, not promised for every
scheduled run. Neither observation changes thresholds or permits a failed stage.
The exact per-event cause of the parent's original timeouts and reliable host-wide
100 ms timing remain unproven. The accepted correction addresses measured profile
allocation pressure; it is not a blanket host repair. Scientific fixtures and
reference acceptance remain unchanged.

The parent owns integration and a fresh plain main gate before ticket10. No main,
later-ticket, thread or review changes were made by this corrective follow-up.

## Second main failure and runtime-storage correction

Current corrective baseline: `495f1d266250c5e671829de53a876ea54a30c008`, clean at
resumption. The accepted pooling correction is retained as a minimal profiling
resource improvement, **not a sufficient integration fix**. The parent's next
plain main gate failed coverage again: 749 tests, 740 passed, nine timeouts at
105–188 ms, zero skips, no artifact stage. Original log
`/tmp/sls-main-ticket09-pooled-ci.log` is preserved verbatim as
`/tmp/sls09-second-main-pooled-failure.log`. No main files or later tickets changed.

The failed main target actually contains 125 pooled signature/slot `.profraw`
files totaling 3,328,008 bytes. The worktree's earlier passing target contained
127 files / 3,425,832 bytes. This disproves a missing pool setting as the explanation.
Both checkouts and `/tmp` report the same ext4 filesystem ID on `/dev/vda1`;
there is no separate low-latency worktree filesystem. The prior pass and accepted
review did not establish reliable integration timing, as their limits already stated.

### Fixed storage experiments and causal observations

A fixed sequence compared disk profiles, tmpfs profiles, and tmpfs profiles plus
fixture directories, followed by the fourth cell (disk profiles / tmpfs fixtures)
and one pathname probe. These are diagnostic runs, not retries of a gate. Every
run retained all 749 tests, the CI profile, default workers, zero retries and the
original deadlines. Collectors were sequential. Optional Python orchestration and
read-only `/proc` sampling are outside the repository and never enter the gate.

| Diagnostic                                     | Result                                      | Raw files / bytes |
| ---------------------------------------------- | ------------------------------------------- | ----------------- |
| Disk profiles / disk fixtures                  | 749 passed                                  | 124 / 3,321,032   |
| Tmpfs profiles / disk fixtures                 | 744 passed, 5 timeouts                      | 128 / 3,423,560   |
| Tmpfs profiles / tmpfs fixtures                | 749 passed                                  | 128 / 3,439,920   |
| Disk profiles / tmpfs fixtures                 | 749 passed                                  | 130 / 3,475,576   |
| Tmpfs profiles / disk fixtures, pathname probe | failed, including 226–517 ms endpoint cases | 126 / 3,418,280   |

During the profile-only isolation failure, three service threads remained in
`rename(2)` / `rq_qos_wait` for sampled spans of 308 ms. This is not profile close
or a pool-counter lock: the profile files were already on tmpfs. A subsequent
probe decoded actual private runtime paths from the service threads' syscall
arguments: `projects-*/jobs/<uuid>.pending` renamed to `projects-*/jobs/<uuid>`.
It also captured `unlinkat` / `folio_wait_bit_common` while removing a job file,
with a sampled span of 409 ms. Some pathname reads failed after timeout/process
exit; those samples are retained as probe errors, not fabricated paths.

The exact pending/final job paths were captured for tests including
`resolves_identity_orientation_and_matched_polarization_defaults` and
`reproduces_exac` (the captured Linux thread name is truncated); their
rename/QoS spans were approximately 101 and 115 ms in total. Another service
thread, `rejects_results...`, remained in rename/QoS samples for 299 ms, with
its actual job paths captured during 53 ms of that interval. There was no
captured persistent pool-lock wait in these runs. This locates a reproduced
failure mechanism in required service-record publication and cleanup, rather
than an equation, HTTP response assertion, or counter merge.

The disk-profile / tmpfs-fixture cell used aggregate CPU busy 60.30% and I/O wait
0.18%; the subsequent disk-fixture pathname probe used 61.78% and 1.97%.
These host totals do not attribute all background I/O to this project. They do
not support CPU exhaustion as the cause. The sampler's maximum gaps were 26.5 ms
and 23.7 ms, substantially shorter than the observed filesystem waits. No host
settings or unrelated processes were changed. There is still no per-process
capture from either parent's failed gate, so individual historical causality is
not established.

A profile-only RAM collector was therefore tested and **not retained**. It does
not address the measured job-file delay. Prototype per-test tmpfs selection was
also replaced: a timed-out child killed by nextest cannot execute `TempDir::drop`,
so an outer owner is required to reclaim abandoned RAM directories on a failed run.

### Retained ownership and scope

`.config/ci/pipeline.sh` acquires one private temporary root before its ordered
stages. It prefers verified Linux tmpfs `/dev/shm` with at least 128 MiB available,
otherwise the normal `${TMPDIR:-/tmp}` parent. It prints and exports only the
fixture-specific `SLS_TEST_RUNTIME_ROOT`; global `TMPDIR` is unchanged. An EXIT
trap removes exactly the acquired root. HUP/INT/TERM preserve signal-specific
failure status and trigger cleanup. No other temporary directories are swept.
An uncatchable SIGKILL remains a documented cleanup limitation.

`RuntimeSpace` in `tests/support/space.rs` binds only its supplied prefix; its
one-method `TemporaryStorage` contract acquires a real `TempDir` beneath that
root, or the standard system temporary directory for standalone tests. Both
`ApiCase` and `EndpointCase` retain private per-test children, existing service
ownership, ports, readiness, job requests, assertions and shutdown/join order.
The E2E target mechanically includes the same fixture module. Selected-root
creation errors propagate; no fallback hides a failed operation. No shared
server, mutable cache, resource getter API or product seam was introduced.

Only fixed HTTP runtime job files use this root. Project inputs, record-filesystem
tests, raw profiles, compiled targets and reports are unchanged. Subsequent
transport and wire-projection corrections are recorded below.
The finite fixture scripts and existing row/phase limits bound their work; RAM is
not used for arbitrary builds, logs or runtime user jobs. The 128 MiB free-space
check is admission headroom, not an enforced quota. A full configured diagnostic
sampled 1,997,642 bytes / 25 files at peak, found the owned root empty at completion,
and verified outer-owner removal. Sampling is not a worst-case upper-bound proof;
future fixture growth must reassess the budget. Portable fallback hosts can still
fail the original fast gate under slow filesystem service. No host-wide repair
or guaranteed default timing is claimed.

### Verification, raw evidence and audits

- `/tmp/sls09-second-storage-experiment.py`, `-storage-samples.json`,
  `-storage-summary.log`, and `/tmp/sls09-second-{disk-profiles,ram-profiles,ram-profiles-and-fixtures}.log`.
- `/tmp/sls09-second-fourth-experiment.py`, `-fourth-storage-samples.json`,
  `-fourth-summary.log`, and `-fourth-{ram-fixtures-only,rename-path-probe}.log`.
- `/tmp/sls09-second-owner-check.py`, `.json`, `.log`: controlled external-tool
  boundary checks forced first-stage exit 42 and TERM exit 143; the native shell
  pipeline preserved those statuses and removed populated owned roots. A
  controlled non-Linux selection check used the portable temp parent and also
  cleaned up. These deliberately failing diagnostic stages are not CI passes.
- `/tmp/sls09-second-standalone-http.log`: all 223 unchanged HTTP tests passed
  without the configured root, exercising standard system-temp fallback.
- `/tmp/sls09-second-runtime-measure.py`, `/tmp/sls09-second-owned-coverage.log`,
  `-owned-coverage-samples.json`, `-owned-coverage-measure.log`, and
  `-owned-coverage-summary.json`: configured diagnostic, 749 passed. All 27
  measured files and **every per-file and aggregate summary metric** matched
  `/tmp/sls09-followup-pooled-plain-ci-summary.json` exactly. This is independent
  coverage-preservation evidence; scientific fixtures are byte-unchanged.

One intermediate type-check caught a stale prototype constructor argument; it
was corrected before these configured diagnostics or the final gate. No failed
check is reclassified as acceptance evidence.

EO audit: the new test-only object represents runtime storage, with one private
immutable prefix, a binding-only constructor and one trait operation. Resource
acquisition and environment access occur through behavior. Mechanical shell
code owns the external directory. Core/production code remains unchanged, with
no domain getters, mutation, utility namespace, swallowed causes or dead seam.

Angry Tests audit: all 749 existing test bodies and expectations remain unchanged;
no tests move, disappear, sleep, retry or receive longer deadlines. Each HTTP
fixture still owns real isolated directories and an ephemeral server. The outer
owner additionally handles killed-child leftovers. Standalone HTTP, forced
pipeline-failure/termination/fallback observations and the complete configured
instrumented suite exercise the changed boundary. Diagnostic orchestration is
explicitly distinct from scientific or API oracles and the required plain gate.

The first plain gate after the owned-root change failed at `test:integration`:
594/595 passed; `sweeps::retains_every_row_beyond_a_terminal_screen` reached
102 ms. Coverage and later stages did not run. Log preserved at
`/tmp/sls09-second-owned-plain-ci-first-failure.log`. This disproves sufficiency
of runtime storage isolation alone; that unchanged gate was not retried.

### Session and result-envelope efficiency

The retained endpoint fixture now owns one `HttpSession`/ureq agent per submitted
scenario. Previously each request built a fresh agent, buffer pair and connection.
Defaults remain 128 KiB buffers, 64 KiB header capacity, no proxy or redirects,
1 s transport timeout and explicit HTTP status handling. The agent is confined
to that fixture, not global or shared across tests. `SubmittedJob` drops its
client before shutting down/joining its owned service. The production public
`HttpClient` contract is unchanged. `HttpSession` binds supplied port/agent only
and implements the existing one-method `Exchange` contract.

Service setup now enables TCP_NODELAY on the loopback listener before wrapping
it in tiny_http. Socket errors propagate before readiness publication, with the
existing lease/publication guards. The existing pinned rustix dependency moves
from dev-only to normal dependencies; no version/features/lockfile changes.
The binding-only `HttpService` constructor remains unchanged. This is required
for persistent local requests: the unchanged endpoint replay regression timed out
at 103 ms with NODELAY disabled and passed at 18 ms with it enabled. Logs:
`/tmp/sls09-second-session-{red,green}.log`. An earlier constructor-argument
compilation error is separately preserved as `-red-compilation-error.log` and
is not a semantic red result. The earlier 960-case factorial experiment remains
additional causal evidence for delayed-ACK/Nagle interaction, not this gate.

A fixed six-worker comparison ran 40 processes for each of three full-table/replay
assertions per variant. This measured complete bare test-process wall time, not
a nextest gate. Old fresh-agent vs owned-session/NODELAY median milliseconds:
65-row table 84.17 -> 73.90; last-row inspection 80.45 -> 74.79; 33-row replay
60.07 -> 52.83. All assertions passed; there were five process times above 100 ms
in the old variant and one in the new. This is measured efficiency, not proof
of a reliable bound. `/tmp/sls09-second-session-comparison.{py,json,log}` records
exact compiled-binary hashes, commands, observations and the empty owned root.

The result route additionally consumes its loaded wire object's four public
envelope fields instead of deep-copying the complete observation via `json!`.
The projection maps `id` to `job_id`, `result` to `observation`, and preserves
`configuration`/`provenance`. Nested values, arrays, numbers and row order move
without recalculation; stored job snapshots are untouched. This is mechanical
wire projection, not a model or stored-result getter API. The public HTTP
regression `preserves_the_complete_success_result_envelope` checks the exact
four documented fields, with explicit expected/observed diagnostics and a single
assertion expression (5 nonblank lines). Independent full-row/reference/replay
checks remain unchanged. Total enabled tests increase from 749 to 750.

A second fixed six-worker comparison isolated only this projection change on top
of the owned session/NODELAY fixture: 40 processes per assertion per variant, all
assertions passed. Table median 76.61 -> 72.47 ms; last-row 76.99 -> 72.92 ms;
replay 53.94 -> 51.88 ms. Two old processes exceeded 100 ms; none of these new
processes did (maximum 94.63 ms). This finite experiment is not a timing guarantee.
Exact evidence: `/tmp/sls09-second-projection-comparison.{py,json,log}`.

Additional EO audit: socket setup remains in service behavior; the dependency
change exposes no new domain API. The private session represents an owned
external I/O pool behind `Exchange`; constructors only bind collaborators.
The wire projection consumes boundary records without domain-state mutation,
caches, fabricated numerical values or swallowed errors. Additional Angry audit:
the new envelope test checks one public serialization contract, is verb-led and
below twelve lines, and composes a real isolated HTTP fixture. All other test
bodies, concurrency schedules, bounds and expectations remain unchanged.

That intermediate candidate subsequently failed coverage, as recorded below.

### Subsequent full-gate failure and owned profile staging

The plain gate after runtime storage, sessions/NODELAY and result projection
passed integration and E2E, then failed at coverage: 750 tests, 744 passed, six
CLI argument/error-test timeouts at 184–210 ms, zero skips. No artifact stage ran.
Preserved log: `/tmp/sls09-second-complete-plain-ci-first-failure.log`, stages
`/tmp/sls09-second-complete-failed-stages.tsv`. The HTTP cases passed. These tiny
CLI tests do not use the HTTP runtime fixture; this disproves sufficiency of that
combined correction and was not retried unchanged as an acceptance gate.

A fixed two-run profile-location experiment, with HTTP runtime storage held on
RAM and all 750 assertions unchanged, passed both disk and tmpfs profile cells.
Disk: 128 files / 3,454,128 bytes; RAM: 129 / 3,469,424. Metrics matched for 26/27 measured files; the RAM run
covered one additional monitor error-path line and region. Function totals matched
311/316; lines were 2954/3026 versus 2955/3026, regions 4638/4887 versus
4639/4887. This is the previously observed scheduling-dependent monitor jitter,
not byte-identical cross-run reports or a loss of measured core coverage. Thus neither this experiment nor
inspection proves the cause of those six CLI timeouts. A bounded separate
writeback experiment (four bursts per location, 128 MiB of repeated writes into
one owned 8 MiB file per burst) also did **not** reproduce them: 20 untraced CLI
processes per location all passed, maxima 10.95/10.50 ms. Traced profile closes
were at most 98/34 microseconds. This is negative evidence, not a successful
reproduction or a substitute gate.

Earlier captured profile-close waits remain real evidence for isolating that I/O
path, separately from the captured job-file rename/cleanup waits. The retained
`.config/ci/collect.sh` now owns a private temporary directory for raw profiles
only, with the same verified Linux tmpfs preference, 128 MiB headroom admission
and system-temp fallback. Only fixed-size compiled counter data and at most six
slots per binary signature reside there; builds/log streams remain on disk.
No Python or diagnostic sampler enters this path. The usual instrumented target
is explicitly `target/llvm-cov-target`, with `CARGO_LLVM_COV_TARGET_DIR` honored
when supplied; all five report commands execute in the same context. No source
paths, model provenance or instrumentation/compiler options change.

Pinned cargo-llvm-cov 0.9.1 accepts the `.profraw` filename override and joins it
with its target path; an absolute staging path supplies the owned destination.
After nextest returns, the collector copies every raw file back to the target
using unchanged signature/slot basenames, before invoking the existing reports.
Available files are also preserved after ordinary nextest failures; that exact
nonzero status is propagated and reports do not run. Empty successful collection,
copy failures and report failures remain fatal. EXIT/HUP/INT/TERM clean only the
owned staging root. SIGKILL and orphaned writers remain abrupt-termination limits;
no failed/crashed/interrupted stage is accepted as complete coverage.

Controlled external-tool boundary checks verify byte-identical copying of two
distinct raw files into a target path containing spaces, cleanup, all five reports
on success, and exact status 37 plus zero reports on child failure. These checks
use a deliberately controlled cargo stand-in solely for resource-lifecycle/status
contracts, not for scientific or test acceptance. Real full-run report preservation
is independently checked above and in the final gate. Evidence:
`/tmp/sls09-third-collector-check.{py,json,log}`.

Additional raw diagnostics: `/tmp/sls09-third-profile-experiment.py`,
`/tmp/sls09-third-profile-summary.log`, `/tmp/sls09-third-storage-samples.json`,
`/tmp/sls09-third-{disk-profiles,ram-profiles}.log` and corresponding
`-summary.json`; `/tmp/sls09-third-exit-pressure.{py,json,log}` and
`/tmp/sls09-third-exit-{disk,ram}-*.trace`.

A later host-process audit found that the old interrupted diagnostic tracer had
ignored TERM and retained three sleeping owned server tracees. Those exact
owned PIDs were terminated with SIGKILL, and no tracer/collector remained. Record:
`/tmp/sls09-third-stale-tracer-cleanup.json`. The earlier claim of complete tracer
cleanup was mistaken. Their historical timing effect was not measured and is not
claimed as the root cause. The actual cgroup reported no CPU throttling or memory
high/OOM events; available memory was about 8.56 GB, with low pressure at inspection.
These point-in-time observations do not characterize every failed interval.

Final retained source changes are the two owned-storage shell boundaries and
coverage-task wiring, `RuntimeSpace`, the fixture-owned HTTP session and drop
order, loopback NODELAY using the already-pinned rustix dependency, the ownership
projection at the result wire boundary, and one focused envelope regression.
No core, scientific fixture, API schema, workload revision, tolerance, gate limit,
nextest worker count or existing assertion changed. EO audit additionally treats
the collector as a mechanical external-tool boundary; it creates no utility API,
mutable domain state or test-only production interface. Angry audit additionally
checks ordinary-failure copy/status preservation and complete raw-file/report
consumption. All sampler/pressure/trace controls remain outside the repository.

Final complete plain gate after these last retained tooling edits: **PASS**,
18/18 stages, 750/750 instrumented tests, no skips/retries. Independent Kimi third follow-up review accepted the correction; the parent
authorized its corrective commit. Fresh main verification remains pending.

### Final worktree evidence and remaining limits

Actual passing command: plain `mise run ci`, no external worker override, sampler,
trace, pressure writer or other collector. Output was a regular file:
`/tmp/sls09-third-staged-plain-ci.log`, SHA-256
`bff325b29e9c81db7e44daa3ef92022175c6731775bef95b3069e30f7e92f1b9`.
Only final prose/status changes follow this pass, checked by formatting/spelling.
The two earlier failures remain at their explicitly named preserved log paths;
neither is relabeled or accepted as passing evidence.

Dedicated smoke 15/15, unit 23/23, integration 596/596, E2E 116/116 and the complete
instrumented suite 750/750 passed; stable-toolchain doctests passed. Final coverage:
2955/3026 lines (97.6537%), 311/316 functions (98.4177%), 4639/4887 regions
(94.9253%), minimum per-file lines 90.2439%. All unchanged thresholds passed.
Stage/report snapshots are `/tmp/sls09-third-staged-plain-ci-stages.tsv` and
`/tmp/sls09-third-staged-plain-ci-summary.json`.

The collector preserved 128 raw files / 3,451,600 bytes in the normal instrumented
target. Both printed staging roots were absent after pipeline exit:
`/dev/shm/sls-ci-runtimes.ksyOQ5Uz` and `/dev/shm/sls-ci-profiles.Ac1R6WMT`.
The same-source staged diagnostic's 27 per-file summary metrics match this final
report. Against the accepted pooling report, only service coverage changes with
the intentional new socket/wire code, plus the one additional covered monitor
error-path line/region. Every other measured file, including all scientific core
files, has identical summary metrics. The independent reference fixture SHA-256
remains `f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`.

| Stage            | Result | Seconds |
| ---------------- | ------ | ------- |
| ci:preflight     | PASS   | 0       |
| fmt:check        | PASS   | 0       |
| check            | PASS   | 0       |
| test:smoke       | PASS   | 1       |
| clippy           | PASS   | 0       |
| docs             | PASS   | 0       |
| lint:workflows   | PASS   | 0       |
| lint:shell       | PASS   | 0       |
| lint:spelling    | PASS   | 1       |
| machete          | PASS   | 0       |
| deny             | PASS   | 0       |
| lint:commits     | PASS   | 1       |
| test:unit        | PASS   | 0       |
| test:integration | PASS   | 2       |
| test:e2e         | PASS   | 10      |
| test:doc         | PASS   | 1       |
| coverage         | PASS   | 21      |
| ci:artifacts     | PASS   | 0       |

Changed files against `495f1d2`:

- `.config/ci/collect.sh`, `.config/ci/pipeline.sh`, `mise.toml`.
- `crates/sls-server/Cargo.toml`, `crates/sls-server/src/service.rs`.
- `crates/sls-server/tests/e2e.rs`, `crates/sls-server/tests/http/sweeps.rs`.
- `crates/sls-server/tests/support/{endpoints,mod,session,space}.rs`.
- `docs/{development,local-pipeline}.md`.
- `.scratch/initial-sls/{09-implementation-report,09-timing-followup,tickets}.md`
  and `issues/09-reproduce-los-reference-distance-sweep.md` under that directory.

Independent Kimi third follow-up review accepted this retained diff. The result
shows a complete passing gate and bounded resource/ownership improvements, **not**
a proof that every original timeout was repaired or that default timing is
reliable across hosts. Two distinct measured filesystem paths are isolated; the
six later CLI timeout events were not reproduced in the controlled experiments
and retain unresolved individual causality. The earlier stale diagnostic tracer
is gone; its historical timing effect is unknown. Fallback disk storage and
uncatchable termination retain their documented limits. No gate exemption,
retry allowance, weaker assertion/threshold, worker override or test reclassification
is introduced. Main integration and a new plain main gate are the parent's next
steps after the parent-authorized corrective commit through the installed hook.

## Accepted third follow-up handoff

The parent reported independent Kimi acceptance: Standards **0 hard findings**,
Spec **0 findings**. The [verbatim review](09-staging-kimi-accepted.txt) is preserved
from `/tmp/sls-ticket09-staging-kimi-accepted.txt`. Standards and Spec ran as
parallel Kimi sub-agent passes, followed by Kimi's independent evidence pass.
The reviewer checked collector/storage ownership, session configuration/drop
order, NODELAY/error propagation, result projection, the added envelope assertion,
all 750 tests, source/per-file metric comparisons, raw-file/report consumption,
scientific fixture identity and the final plain-gate log hash. It did not rerun
the gate, as instructed. No mandatory changes remain.

Optional observations are retained **without claiming they were addressed**:

- The collector skips non-regular `*.profraw` entries; if regular files also exist,
  reports can proceed without an explicit candidate-versus-copy count check.
- The fixture session duplicates the production exchange implementation/configuration,
  leaving future drift risk.
- The existing workspace rustix feature selection is broader than the service's
  socket operation requires; it remains pinned and unchanged.
- The two shell boundaries duplicate a small tmpfs-selection block.
- Concurrent monitor error paths showed the documented one-line/one-region
  coverage variation; exact cross-run identity is not promised.

Only acceptance/status prose and the verbatim review follow the verified source,
test, build and tooling state. Final formatting and spelling checks cover these
additions; the applicable full gate remains `/tmp/sls09-third-staged-plain-ci.log`,
18/18 stages and 750/750 instrumented tests, with the exact coverage metrics above.
The review artifact is the only additional file beyond the retained diff listed
above. The parent authorized a Conventional Commits corrective commit and owns
integration plus a fresh default plain main gate before ticket10.

The six later CLI timeout events remain unreproduced and individually unexplained;
original timeout per-event causality and universal host timing remain unproven.
Acceptance covers the measured resource/ownership corrections and verified
worktree state, not a blanket repair or a timing-policy exemption. No main, later
ticket, thread or review changes were made here.
