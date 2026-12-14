# Aestra transition audit

The retained product is the Aestra CLI, shared loopback API/server, and independent numerical engine.
Cargo builds and installs only `aestra`. Browser pages, the embedded frontend, browser launch, and
macOS tray/runtime dependencies have been removed. The CLI continues to control Projects, Catalog
Scenarios, Jobs, filesystem Results, service lifecycle, and offline plotting.

## Remaining old-name matches

| Matches | Classification and reason |
| --- | --- |
| `.scratch/initial-sls/`, old issue/handoff directories, original ADR bodies and development milestone notes | Historical specifications and implementation evidence; current architecture is ADR-0007. Active links still resolve to their preserved records. |
| `docs/examples/first-job/` and original result-analysis reports/demos | Recorded executions and historical design studies; their original names and observations are preserved and labelled as historical. |
| Independent reference-tool environment paths and recorded SLS milestone names in science docs/scripts | Scientific reference provenance, not simulator runtime inputs. Current simulator reproduction roots and variables use Aestra. |
| `SLS_*`, `.sls/`, `sls` and old archive names in rejection/preservation tests | Explicit proof of the compatibility break and preservation of old files; no production fallback or alias. |
| `.sls/` exclusions in ignore/formatter/spelling configuration | Protection against staging or formatting preserved old user data, not discovery or migration. |
| Retired commands, variables, stores and archive names in current migration/install explanations | Explicit breaking-change explanations; the installer requires Aestra artifacts and never probes old archives. |
| `system-level-simulator` repository topic and the phrase system-level simulator | Valid domain description of Aestra, not the canonical repository slug. |

Retained scientific data/configuration/image files under `docs/science/reference/` and `docs/examples/`
were compared with the pre-transition commit: all 31 remain byte-identical. The five retained persisted server JSON fixtures also remain
byte-identical. No physical equation,
model revision, or historical Result is relabelled by this transition.

## Hosted observations

The initial hosted update failed with HTTP 403 because the fine-grained token lacked repository
Administration write permission. After the user updated that permission, the approved rename,
description, and topics were applied successfully. The canonical repository is
`kharlamenkodev/aestra`; authenticated reads confirm the original GraphQL ID `R_kgDOVxx8cw` is
unchanged. All nine approved topics and the description match the prepared values.

Both fetch and push URLs for `origin` are now `git@github.com:kharlamenkodev/aestra.git`.
A noninteractive SSH `git ls-remote origin HEAD` succeeded. The canonical GitHub repository,
raw installer, and raw build/run guide URLs each returned HTTP 200. This is URL/identity
verification against the existing hosted default branch; it does not claim the local source
commits have been pushed or a new release has been deployed.

The published release observation before the transition was only `v0.1.0`, with
`sha256sums.txt`, `sls-aarch64-apple-darwin.tar.gz`, and `sls-x86_64-unknown-linux-gnu.tar.gz`.
No release or historical asset was changed or published. Installer behavior is verified against
owned local release fixtures, separately from hosted availability. Local commits have not been pushed.

## Local verification

Tickets 01–05 each passed their complete final `mise run ci` before their separate commit, with
separate EO/Angry Tests reviews. Ticket 05's first full run had an intermittent HTTP timeout in an
unchanged server persistence check; its focused concurrent diagnostic and complete rerun passed
without changing code, timeouts, concurrency, or filesystem settings. Its timeout cause is unproven.

Checkout relocation, the final gate from the renamed checkout, and final hosted observations are
recorded below as they complete.

Local checkout relocation completed to `/home/kharlamenko/projects/aestra`. The directory and `.git`
inodes, HEAD (`beb2060`), and complete Git status were identical immediately before and after the
filesystem rename. No user-data copy or rewrite was performed. The same reviewed mise configuration
was trusted at its new path. The full final gate started there; log `/tmp/aestra-ticket06-ci.log`.

## Full Job read verification blocker

A final gate from the relocated checkout reproduced the earlier persistence transport failure:
`retains_a_completed_timeline_csv_byte_identical_across_restart`, `Transport(Timeout(Global))`.
The affected full Job GET used the one-second interactive/probe client, despite potentially
validating an entire completed CSV. The production CLI used that same client for full Job reads.

Four unrestricted concurrent copies passed. A controlled two-copy, one-CPU reproduction then failed
both copies during full Job polling at 1.003/1.004 seconds per failed request; initial Project
registration and Scenario admission each took approximately 10 ms. This distinguished the reproduced
failure from readiness/admission latency. Temporary tagged diagnostics were removed afterward.

The fix selects the existing bounded data GET for full Job reads in the CLI and persistence probe.
The one-second interactive/probe limit and thirty-second data limit themselves are unchanged. HTTP
routes, field names, complete CSV validation, physical calculations, and model revisions remain
unchanged. The persistence test still compares every CSV byte across restart and now reports the
first differing offsets and expected/observed byte values on failure.

A public `RemoteJobs` regression with a deliberately delayed two-second local HTTP response failed
before the fix and passed afterward. The original two-copy, one-CPU persistence reproduction also
passed both copies after the fix (121.49/121.55 seconds), with the original Scenario and complete CSV.
These are focused diagnostic/regression observations, not substitutes for the full gate.

Separate EO/Angry Tests review: changed fixtures bind collaborators in constructors, own resources
inside behavior, expose behavior through traits, and use one explicit assertion. Response delay is
controlled fault injection in the deep transport fixture. CSV mismatches expose concrete differences.

The final complete gate after the last source/test edit is `/tmp/aestra-ticket06-ci-verified.log`;
it is still running at this recording point. No preceding failed/interrupted run is a pass.

## Final acceptance

The complete final `mise run ci` passed all 18 stages from `/home/kharlamenko/projects/aestra`
after the last source/test edit. Server E2E passed 49/49, including full CSV preservation across
restart; CLI E2E passed 70/70, including installed single-executable workflows and offline plotting.
The delayed full Job-read regression also passed inside the complete integration stage. Coverage
passed at 71.96% lines, 70.85% functions, and 67.47% regions under the existing thresholds.
The separate EO/Angry Tests review completed; prose-only completion edits received formatting and
spelling checks. Scientific preservation was rechecked after formatting: 31 reference artifacts
and five persisted server JSON fixtures remain byte-identical to the pre-transition commit.

The prerequisite Job-read fix is committed separately as `2337a4c`; ticket 06's final identity,
documentation, and audit changes are delivered together after it. Every implementation ticket has
its own commit. No source commit was pushed and no release was published as part of this task.
