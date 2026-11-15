# Ticket 09 implementation report

Current integration follow-up: the parent main gate failed again after the accepted
pooling commit `495f1d2`. New captured waits identify actual job-record rename and
cleanup on ext4 even with profiles isolated. The retained owned runtime/profile storage, fixture HTTP ownership and mechanical
wire-projection corrections passed a final plain 18-stage gate with 750 tests;
independent Kimi third follow-up accepted them (Standards 0 hard / Spec 0), and
the parent authorized their corrective commit. Fresh main verification is pending. See
[the updated timing evidence](09-timing-followup.md). Earlier acceptance below
remains historical scientific/feature evidence, not current integration verification.

Historical pooling follow-up: parent main integration failed its first plain coverage gate after
`d87a387`; the measured profiling-I/O correction passed the 18-stage plain gate
and independent Kimi follow-up review (Standards 0 / Spec 0). The parent authorized
the corrective commit; main integration and its new plain gate remain pending. See the
[timing follow-up and exact evidence](09-timing-followup.md). The accepted report
below is historical evidence for the feature commit, not current integration acceptance.

Feature status: **completed and accepted by independent Kimi re-review; parent authorized
the feature commit**. Both required corrections are resolved, with no mandatory
Standards or Spec findings remaining. The accepted milestone is the documented
bounded deterministic single-link LOS/link-budget slice and reference evidence;
it is not full stochastic calibration, conformance, or reliable-default-timing
certification. Main integration and plain main CI remain the parent's responsibility.
Only ticket09 was implemented; no later ticket, review thread or main change was
performed here. Parent `thr_zx8cr4r57b` retains integration coordination.

Accepted evidence: [verbatim Kimi re-review](09-kimi-accepted.txt), copied from the
parent-supplied `/tmp/sls-ticket09-kimi-rereview.txt`. Commit subject:
`feat(link): reproduce validated LOS reference distance sweeps`.

Baseline: `5388741ee4de171c548069201e91ea740187b504`, the supplied accepted and
integrated ticket08 baseline and pre-commit HEAD. Worktree:
`/home/kharlamenko/.bb/plugins/environment-git-worktree/host-data/worktrees/thr_mvhh8g9f4e-1/system-level-simulator`.
Environment `env_p34z392fha`; the current thread identifier is embedded in the worktree path.

Read AGENTS, CONTRIBUTING, EO/Angry standards, initial specification and ticket09,
development/local-pipeline/smoke guides, accepted element/orientation/array/grid/
UMa/budget contracts and reference provenance, and implemented versus future API
material. The user's confirmation of public core/HTTP testing boundaries governs;
stale proposal wording in the initial specification was not treated as a new gate.
Ran `mise trust`, `mise install --locked`, `mise run hooks:install`. Pinned tools
were already installed. Sandbox initialization failed with `bwrap: setting up uid
map: Permission denied`; approved escalated execution allowed repository work.
No rejected approval or execution blocker remains.

## Delivered behavior and scientific contract

Pinned [distance contract](../../docs/science/distance-contract.md) before source
implementation. New `link.uma-los.sweep`, schema 1, model `uma-los-link-budget`,
revision `uma-los-distance-v1`. All accepted workload schemas/revisions and
numerical conventions remain intact. `DistanceSweep` composes existing
`ArrayLink`/`LinkBudget` evaluations; it contains no copied propagation, antenna
pattern, array-factor or noise equation. Core remains independent of serde,
HTTP, server storage and terminal details.

The reference has 194 ascending horizontal samples, 35–1000 m inclusive at 5 m
spacing. General included count grids have 1–256 samples, equal singleton or
increasing finite nonnegative bounds, exact endpoints, strictly increasing
resolved values and at most 65536 combined endpoint phase entries. Invalid shape,
nonfinite/collapsed grid, oversized work and inconsistent snapshot replay fail
admission. Finite unsupported physical points fail the entire admitted job with
zero-based index and original cause; zero completed rows and no successful result
remain observable. No dropping, sorting, partial success or numerical floor.

Track geometry binds gNodeB center, fixed UE height and global azimuth; every point
uses its own retained binary64 centers. Reference [0,0,25] m gNodeB, [d,0,1.5] m
UE, azimuth 0 degrees, 3.5 GHz; identity mechanical orientations; default 4x4/1x1
half-wave arrays. gNodeB geometric electrical steering follows changing elevation;
UE remains explicit local boresight +x with fixed identity orientation, hence sees
the rear cap in the reference. No automatic UE steering/reorientation. Defaults
46 dBm total conducted power, 20 MHz matched rectangular common bandwidth, 30 kHz
metadata SCS, source 290 K, NF 7 dB referenced to 290 K. Antenna exact SI c and
UMa rounded c remain separate; the accepted source-plus-fixed-receiver-temperature
noise convention is unchanged.

`DistanceReport` extends the caller-owned budget representation port with row
geometry. Core returns a complete ordered collection of caller representations
or a causal error; there is no stored-result getter API. Server mechanical wire
records preserve complete antennas/radio/track/grid/provenance snapshots. Every
row reports index/sample, centers/heights, global/local angles, component/total
gains, loss/distances/breakpoint/branch, watts/dBm signal/noise, bandwidths and
SNR. Envelope provenance and fixed antenna/radio inputs apply to every row.

The same submitted job works through public HTTP, reference TOML, CLI wait and
detach, and TUI ordered eight-row pages including the final page. CLI wait prints
the complete envelope; detach returns only its admitted UUID. Monitor preserves
angular-sweep paging and renders complete distance budgets with metadata. Existing
serial completion, atomic snapshots, project isolation, concurrent discovery,
aborted-client completion and shutdown safeguards are retained and exercised by
the unchanged broader suites. No queue/cancel/restart durability/export/PHY scope
is added. OpenAPI YAML, served JSON and prose describe the same current slice.

## Independent numerical/reference evidence

Detailed sources, model assumptions, adapters, licenses, commands and measured
metrics: [reference README](../../docs/science/reference/distance/README.md).
The checked-in artifact is **not** produced by Rust or an API/core consistency
wrapper. Its SHA-256 is
`f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`.

Two executed independent routes cover 200 explicit geometries: the full 194-point
reference plus 559.999/560/560.001 m and three nonzero-azimuth/alternative-height
samples. Every configuration/actual input position is retained. No seed/random
geometry generation is consumed; the list is the replayable validation
population. Its error distribution validates deterministic geometry/steering and
budget composition, not stochastic fading, LOS probability or network CDFs.

The 70-digit mpmath/Decimal route reuses the accepted independent budget generator:
rotation matrices, separable Dirichlet array factors, squared-distance logarithms
and high-precision SI noise arithmetic differ from runtime summation/hypot and
binary64 operations. All 200 cases are checked through public core evaluation.
Additional signed xy/height/global/local-angle checks reject reflected azimuths
that symmetric gain patterns alone would conceal. Exact branch checks retain PL1
at 560 m and PL2 just above it; independent losses also cover both branches.

Recreated the absent `/tmp/sls06-reference` from the accepted frozen environment,
plus mpmath 1.3.0. Executed Sionna **1.2.1**, upstream commit
`20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4`, Apache-2.0; CPython 3.11.15,
TensorFlow 2.19.1 CPU, NumPy 1.26.4, SciPy 1.17.1. All four installed source
hashes were checked against raw files at that exact commit. No upstream source
was copied or vendored; Python/TensorFlow/GPU/network never enter Rust runtime
or normal tests. Reproduction compares parsed JSON because repository formatting
changes whitespace. Repeated full generation reproduced all parsed values.

The antenna reference actually executes Sionna fields/rotations/positions/Step11
array offsets. Its accepted lambda=0.5 m antenna route is explicitly mapped by
wavelength similarity to the identical half-wave panel powers at 3.5 GHz; physical
apertures at different carriers are not asserted equal. Panel order/center and
scalar field adaptations are retained. No full coefficient comparison crosses
the known Sionna center-phase sign difference. Existing accepted null/phasor and
center-phase regressions remain required; no relative null metric or undefined
null phase is introduced.

The UMa route retains unmodified loss (known upstream horizontal-for-3D defect),
spatial-corrected exact-SI loss and a separately labelled rounded-c convention
adapter. Original loss differs by up to 1.7777367761969742 dB and is not used as a
compatible oracle. Spatial-corrected Sionna versus independent exact-SI decimal
loss differs by at most 2.842170943040401e-14 dB. Rounded loss adds the independent
decimal rounded-minus-SI correction, including the two-breakpoint interval;
unadapted observations remain visible. Tool budget composition uses linear watts
and SciPy SI Boltzmann noise at the fixed 290 K input, independently of runtime
dBm composition. This is adapted equation overlap, not native whole-channel or
unmodified-tool equivalence.

| Metric                                          | Maximum observed error         | Pre-pinned budget |
| ----------------------------------------------- | ------------------------------ | ----------------- |
| Core loss / signal, 200 cases                   | 2.842170943040401e-14 dB       | 1e-8 dB           |
| Core SNR, 200 cases                             | 3.552713678800501e-14 dB       | 1e-8 dB           |
| Core signed position coordinates                | 1.136868377216160e-13 m        | 1e-9 m            |
| Core global/local angles                        | 1.421085471520200e-14 degrees  | 1e-10 degrees     |
| Core array power                                | 0 linear                       | 1e-9 absolute     |
| Core signal watts                               | 7.529248548454962e-15 relative | 1e-12 relative    |
| Core noise watts                                | 1.257966660658442e-16 relative | 1e-12 relative    |
| Full HTTP vs adapted tool loss/signal, 194 rows | 5.684341886080802e-14 dB       | 1e-8 dB           |
| Full HTTP vs adapted tool SNR                   | 6.394884621840902e-14 dB       | 1e-8 dB           |
| Full HTTP vs tool local zenith                  | 1.421085471520200e-14 degrees  | 1e-10 degrees     |
| Full HTTP vs tool signal watts                  | 1.327233117999499e-14 relative | 1e-12 relative    |

Budgets inherit the accepted ingredient bounds and were fixed before implementation.
Exact CLI/API/snapshot replay checks establish boundary consistency separately;
they are not scientific oracles. Reference logs: `/tmp/sls09-core-final.log`,
`/tmp/sls09-http.log`, `/tmp/sls09-final-reproduction.log`.

## Official calibration and Release20 research

Checked primary official sources on 2026-11-15. Detailed linked findings are in
the reference README. Baseline remains TR 38.901 V19.1.0 Release19, including
7.1/7.3 antenna conventions, 7.4.1 UMa and 7.8 calibration guidance. Clause
7.8.1/Table 7.8-1 network large-scale conditions, Table 7.8-1A additional 7 GHz,
and clause 7.8.2/Tables 7.8-2/2A full-channel conditions are explicitly contrasted
with this scalar single-link adaptation. Faithful ingredients do not reproduce
network dropping/attachment/wrapping, dual polarization, fast fading, SIR or
channel-distribution metrics. No official full-calibration/conformance claim.

The official release portal shows Release20 **Open**, planned end 2027-06-18.
The 38.901 version record lists through 19.5.0 (uploaded 2026-09-24) and no
Release20 edition. The all-release CR page shows 55 records, none targeting
Release20. Relevant calibration/test maintenance found is explicitly Release19:
CR0030/R1-2507728 calibration results for 7–24 GHz, CR0033/R1-2509526 ISAC
calibration-reference/assumption changes into 19.2.0, and CR0043/R1-2606860 ZOD
correction into 19.5.0. No applicable Release20 verification replacement was
identified in these official records. This is a dated scoped absence finding,
not a claim that Release20 has no other verification work. No newer baseline
or Release20 behavior was silently adopted.

## Acceptance mapping and manual review

| Ticket requirement                                                         | Delivered evidence                                                                                                                      |
| -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Resolve grid/positions/steering/defaults/conventions before implementation | Pinned distance contract and reference/tiny TOML                                                                                        |
| Same ordered submitted job through clients/API                             | Full HTTP rows, capability discovery regressions, exact wait/detach equivalence, immutable replay and actual all-25-page TUI navigation |
| Independent equations and pinned executed tool with metrics                | 200 explicit high-precision/Sionna records, exact source hashes/reproduction, named error budgets above                                 |
| Applicable calibration and useful Release20 material                       | Dated official status/version/CR checks, table departures and scoped absence finding                                                    |
| Independent one-link geometry population without fading                    | Explicit input list, supplemental breakpoint/azimuth/height samples and signed geometry checks                                          |
| Unit/integration/process/smoke coverage                                    | 49 core, 20 fast distance HTTP, 4 capability/schema HTTP, 29 deep full HTTP, 10 received-table, 5 CLI E2E and 1 tiny smoke additions    |
| Strict pipeline and reference acceptance                                   | All 18 local stages pass with plain `mise run ci` after correction; independent Kimi re-review accepted both corrections                |

EO audit: constructors bind inputs/collaborators; core state is private and
immutable; new public behavior is behind narrow traits with fewer than five
methods; no stored-result getter, static utility namespace, sentinel/fake response,
interior-mutable numerical cache or framework dependency enters core. Physical
failure causes remain observable. The half-open track azimuth limit reports the
greatest accepted binary64 value below 180 degrees in its causal range diagnostic. Transport/configuration/representation records
stay mechanical at boundaries. Extracted server test resource ownership keeps
its directory private; tests retain their caller-owned runtime path rather than
adding a getter. Existing owned resource/event/deadline/Drop behavior is preserved.

Angry audit: every new test body is one assertion expression, verb-led and below
twelve nonblank lines after rustfmt (core maximum 11, other new files maximum
10). Diagnostics retain expected and observed values or a metric/index/error
budget. No new assertion macros hide scripts; no unrelated Boolean/tuple/JSON
bags bundle assertions. Scientific expected data is independent. Real HTTP and
processes use isolated folders, ephemeral ports, owned cleanup, bounded readiness
and no arbitrary sleeps. Large scientific fixtures are data, not expanding a
scenario-match framework. No accepted test/expectation was removed or suppressed.

## Required Kimi corrections and final plain gate

The parent's independent Kimi review is `/tmp/sls-ticket09-kimi-review.txt`.
Scientific/EO substance was clean, and Kimi independently reproduced the numerical
fixture. Two required findings were returned; this section supersedes the initial
bounded-worker verification as the current gate evidence. Kimi re-review has now
accepted both findings as resolved and the parent has authorized the feature
commit; the unresolved timing limitation remains explicit.

| Finding                              | Correction and evidence                                                                                                                                                                                                                                            |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Missing public distance capabilities | `service.rs` now appends `link.uma-los.sweep` / schema 1 and `uma-los-link-budget` / `uma-los-distance-v1` to GET `/v1/server`. All six prior workload entries, five prior revision entries and feature flags are retained.                                        |
| Schema/prose omit those capabilities | Both Server enum lists and getServer description were updated in YAML and served JSON; `server-api.md` explicitly documents discovery. Parsed YAML equals runtime JSON.                                                                                            |
| No omission regression               | Four real-HTTP tests compare the full workload/revision collections and served schema enums, independently of future-feature flags. The two runtime regressions were executed red before the fix and green afterward. Existing flags regression remains unchanged. |
| Required default gate was not met    | Plain `mise run ci`, with default test concurrency and no environment override, passed all eighteen stages after the final code/test/fixture/generator edits. Earlier bounded-worker results remain diagnostic only.                                               |

Correction files: `crates/sls-server/src/service.rs`,
`crates/sls-server/tests/http.rs`, `crates/sls-server/tests/support/mod.rs`,
`docs/api/openapi.yaml`, `docs/api/implemented-openapi.json`,
`docs/api/server-api.md`, plus the narrowly measured fixture efficiency changes
below. No optional monitor-dispatch or page-walk redesign was performed.

### Default-concurrency timing investigation

The initial plain correction gate passed. A subsequent post-edit gate reproduced
seven coverage-timeout events, including new tiny distance and accepted HTTP
checks (101–602 ms). These were deadlines, without wrong-result assertions.
No unchanged failing gate was automatically retried until green; diagnostic
experiments had fixed run counts and are identified separately.

One new avoidable cost was measured directly: the tiny HTTP input fixture decoded
the entire 848 KiB scientific artifact merely to retrieve its configuration.
Using the same instrumented serde libraries, forty-decode averages were
27.910363 ms for the full Value tree, 17.502683 ms for a typed configuration-only
projection that still scans the entire text, and **29.825 microseconds** for the
canonical small input. Decode outputs were asserted exactly equal. This consumes
about 28% of a fast test's entire 100 ms deadline before its HTTP work and adds
allocation/CPU pressure under default concurrency.

A new `docs/science/reference/distance/configuration.json` holds that exact input
record. Both fast and deep HTTP submissions now decode only it; the generator
reads the same canonical input. It equals the existing artifact configuration
and `reference.toml` exactly as parsed. No scientific expected row, tolerance,
comparison, test, or assertion was removed: all 200 observations remain in the
full artifact and all numerical comparisons still consume them. Updated optional
generation reproduced every parsed artifact value exactly; the SHA-256 remains
`f7052469bd11698363ca4303d5f6bf860797dfb514ab895154490fa8000d8cb7`.

This efficiency correction is real but does not explain every older timeout.
The next plain gate still recorded four accepted propagation cases at
750–770 ms, all during coverage. Tagged stage probes and two fixed instrumented
suite runs, then a focused clock/kernel-wait capture, passed all 749 cases and
did not capture that long event. Temporary tagged instrumentation was removed.
The warm diagnostic runs reused instrumented binaries; a final fixed capture
therefore covered the full plain pipeline, including coverage clean/build, to
probe that difference. That **plain complete gate passed**, not merely the warm
nextest diagnostic suite.

The final capture had a maximum sampler gap of about 11.3 ms and observed kernel
wait points including `kernel_clone`, `do_renameat2`, and `rq_qos_wait`. Those show
actual filesystem/QoS waits, but their causal connection to the earlier long
failures remains unproven. There is no evidence of a numerical or production
semantic failure in these events. The original capability omission is a separate,
confirmed production discovery defect and is fixed. Default-concurrency reliability
is not guaranteed by one passing gate; timing history and this uncertainty remain
visible for re-review. No worker override is accepted as the final gate.

Diagnostic evidence: `/tmp/sls09-correction-red.log`,
`/tmp/sls09-correction-green.log`, `/tmp/sls09-decode-probe.log`,
`/tmp/sls09-probed-coverage-{0,1}.log`, `/tmp/sls09-timing-samples.json`,
`/tmp/sls09-correction-plain-ci-failed-after-efficiency.log`,
`/tmp/sls09-host-probed-coverage.log`, `/tmp/sls09-host-samples.json`,
`/tmp/sls09-plain-host-samples.json`, `/tmp/sls09-plain-host-probe-summary.log`,
and `/tmp/sls09-correction-reproduction.log`. These are diagnostic artifacts,
not substitute gates. Earlier initial-implementation logs remain documented in
the previous conversation; the bounded-worker passes were not accepted as final.

### Final command, environment and measured result

After final source/test/fixture/generator edits and `mise run fmt`, the final
complete pipeline command was exactly:

```sh
mise run ci
```

No `NEXTEST_TEST_THREADS` override, test filter, retries, disabled tests, timeout or
threshold changes, blanket serialization, or altered concurrent-client schedules.
The command was launched unchanged by the read-only host-capture script; the
sampler recorded process/kernel timing only and did not wrap/change test commands.
Only one coverage collector ran. The pipeline's default CI/smoke profiles remain
unchanged. Numerical engine/reference conventions and future-feature flags remain
unchanged.

All eighteen stages passed. Dedicated smoke **15**, unit **23**, fast integration
**595**, deep E2E **116**, and full instrumented **749/749** passed. Doctests had
zero available examples and succeeded. Full final log:
`/tmp/sls09-correction-plain-ci-captured.log`. Source diagnostics and tiny schema
fixture cleanup preceded this gate; only prose/report edits followed.

Final coverage: **97.6419794088% lines, 98.4126984127% functions, 94.9486652977% regions**; lowest measured file **90.2439024390% lines**. All unchanged thresholds pass. Artifacts: `target/ci/stages.tsv`, `target/nextest/{smoke,ci}/junit.xml`, and `target/coverage/` HTML, LCOV, Cobertura and JSON reports.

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
| lint:spelling    | PASS   | 0       |
| machete          | PASS   | 1       |
| deny             | PASS   | 0       |
| lint:commits     | PASS   | 1       |
| test:unit        | PASS   | 0       |
| test:integration | PASS   | 2       |
| test:e2e         | PASS   | 11      |
| test:doc         | PASS   | 0       |
| coverage         | PASS   | 22      |
| ci:artifacts     | PASS   | 0       |

### Correction EO/Angry audit and remaining scope

Reviewed separately from automated success: the runtime correction is a mechanical
capability record extension; no domain state, constructors, traits or numerical
behavior changed. The private capability-schema fixture binds its JSON pointer
without work and compares a freshly retrieved real-HTTP schema with explicit
expected enum tokens, preserving observed/expected diagnostics. The four new tests
are verb-led, one assertion expression each, and below twelve nonblank lines after
rustfmt (7, 7, 1, 1). Expected collections belong to one discovery contract each;
no unrelated assertion bags, new script-hiding macros or private production seams.
The canonical input is a mechanical boundary record, not a copied numerical
oracle. Source constructors/resource ownership remain compliant; no mutable caches,
getters, sentinels, floors, swallowed causal errors or test-only product APIs were
added. Existing true concurrent discovery/abort/shutdown checks retain their
original assertions and schedules. No optional review smell was expanded into
an unrelated refactor.

Status: both required corrections and the required plain gate are accepted by
Kimi re-review. The parent authorized a feature commit through the installed hook;
main integration and plain main CI remain pending. Only final prose changed after
the verified source/test/fixture/tooling state, so that plain gate remains applicable;
formatting and spelling checks cover the final prose. Deliberate physical/product
limitations remain unchanged.

## Accepted handoff and residual observations

The final applicable passing gate is `/tmp/sls09-correction-plain-ci-captured.log`,
plain `mise run ci`, 18/18 stages and 749/749 instrumented tests with no override.
`/tmp/sls09-correction-plain-ci-final.log` is the failed run, despite its name.
No newer source/test/fixture/build/tooling edit follows the passing gate; final
changes are prose/status/review recording only, checked by formatting and spelling.

Machine baseline (2026-11-15): Linux 6.8.0-149-generic x86_64 / KVM, 6 available
AMD EPYC-Rome vCPUs, MemTotal 10,183,160 kB, Rust 1.94.0, mise 2026.11.8.
The passing cached development run recorded coverage 22 s and E2E 11 s. Earlier
100 ms coverage deadline events, including 750–770 ms accepted HTTP cases, remain
unresolved. The decode improvement is measured; it does **not** establish the
root cause or reliable default timing. Kernel/filesystem wait observations remain
correlational. There is no policy exemption, threshold change, retry allowance,
concurrency override or blanket serialization. See the concise development-guide
baseline note and the detailed investigation above.

Residual optional observations from the accepted review are retained without
expanding this ticket: monitor kind dispatch in three locations, the 25-page
fixture walk, and no automated drift guard between `configuration.json` and the
artifact's configuration. Their equality with the TOML input was verified directly;
all 200 scientific rows, independent reproduction, SHA-256, model conventions and
acceptance budgets remain intact. The misleading failed-log filename is explicitly
identified above. None is a mandatory acceptance finding.

The parent owns integration and plain CI on main before further tickets. No main,
later-ticket or review-thread changes are included in this feature commit.

## Exact changed files

- `.scratch/initial-sls/09-implementation-report.md`
- `.scratch/initial-sls/09-kimi-accepted.txt`
- `.scratch/initial-sls/issues/09-reproduce-los-reference-distance-sweep.md`
- `.scratch/initial-sls/tickets.md`
- `crates/sls-cli/src/distance.rs`
- `crates/sls-cli/src/lib.rs`
- `crates/sls-cli/src/monitor.rs`
- `crates/sls-cli/tests/distance_table.rs`
- `crates/sls-cli/tests/e2e/distance.rs`
- `crates/sls-cli/tests/e2e/main.rs`
- `crates/sls-cli/tests/smoke/main.rs`
- `crates/sls-cli/tests/support/distance.rs`
- `crates/sls-cli/tests/support/mod.rs`
- `crates/sls-core/src/array.rs`
- `crates/sls-core/src/array/budget.rs`
- `crates/sls-core/src/array/sweep.rs`
- `crates/sls-core/src/array/sweep/distance.rs`
- `crates/sls-core/src/lib.rs`
- `crates/sls-core/tests/distance.rs`
- `crates/sls-server/src/jobs.rs`
- `crates/sls-server/src/service.rs`
- `crates/sls-server/src/workload.rs`
- `crates/sls-server/src/workload/array.rs`
- `crates/sls-server/src/workload/array/budget.rs`
- `crates/sls-server/src/workload/array/budget/distance.rs`
- `crates/sls-server/tests/e2e.rs`
- `crates/sls-server/tests/e2e/distance.rs`
- `crates/sls-server/tests/http.rs`
- `crates/sls-server/tests/http/distance.rs`
- `crates/sls-server/tests/support/endpoints.rs`
- `crates/sls-server/tests/support/mod.rs`
- `crates/sls-server/tests/support/oriented.rs`
- `crates/sls-server/tests/support/resources.rs`
- `docs/api/implemented-openapi.json`
- `docs/api/openapi.yaml`
- `docs/api/server-api.md`
- `docs/development.md`
- `docs/science/distance-contract.md`
- `docs/science/reference/distance/README.md`
- `docs/science/reference/distance/configuration.json`
- `docs/science/reference/distance/generate.py`
- `docs/science/reference/distance/independent.json`
- `docs/science/reference/distance/reference.toml`
- `docs/science/reference/distance/tiny.toml`
- `docs/smoke-tests.md`
