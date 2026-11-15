# Ticket 09 integration timing follow-up

Status: corrective change accepted by independent Kimi follow-up review with zero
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
