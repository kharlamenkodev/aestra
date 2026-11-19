# Evaluation scenario (milestone acceptance gate)

The committed acceptance scenario for the initial SLS milestone: one gNodeB at
`[0,0,25]` m (4×4 panel, geometric steering) and one UE (1×1 panel, identity
orientation) moving 100 m along +x from `[100,0,1.5]` to `[200,0,1.5]` m at a
constant 10 m/s over 10 s — 20 000 slot-aligned ticks (0.5 ms slots at 30 kHz
SCS). Carrier 3.5 GHz; radio 46 dBm / 20 MHz / 290 K / 7 dB NF. The gNodeB is a
static node; the UE is a dynamic node with per-tick `position_m` and identity
`orientation`; each tick `i` places the UE at `x = 100 + 100·(i/19999)`, so the
first tick is exactly `[100,0,1.5]` and the last exactly `[200,0,1.5]`.

[evaluation.toml](evaluation.toml) is the canonical committed scenario;
[generate.py](generate.py) regenerates it offline (never run by tests or CI);
[independent.json](independent.json) holds the independent 70-digit start/end
SNR and path loss; [plot.py](plot.py) renders the exported CSV as
`snr-vs-distance.png`. The milestone checks are enforced by
`crates/sls-cli/tests/e2e/scenario.rs` through the real executable.

## Independent reference and provenance

`independent.json` never contains production Rust/API output. Its `expected`
observations reuse the accepted ticket08 70-digit mpmath 1.3.0 budget generator
([`link-budget/generate.py`](../link-budget/generate.py), the same route as the
distance reference's `expected` column), composed directly on the first
(tick 0, UE `[100,0,1.5]`) and last (tick 19999, UE `[200,0,1.5]`) endpoint
geometries. Rotation matrices, separable Dirichlet factors, squared-distance
logarithms and exact SI noise arithmetic are independent of the runtime
endpoint summation/hypot/binary64 calculations; string decimal quantities
retain the full 70-digit precision and the Rust test rounds them to binary64
only for comparison. Both endpoint configurations, including the pinned model
revision `uma-los-timeline-v1`, are recorded verbatim in the artifact.

| Quantity              | Observed error (E2E, debug) | Fixed budget |
| --------------------- | --------------------------- | ------------ |
| Start path loss / SNR | 0.0 / 7.1e-15 dB            | 1e-8 dB      |
| End path loss / SNR   | 0.0 / 0.0 dB                | 1e-8 dB      |

The budget is the accepted ingredient rounding bound from the distance
reference; it permits accumulated binary64 operations without concealing wrong
units, duplicated array gain, horizontal-for-spatial distance, breakpoint
slope, noise reference or automatic UE steering.

## Reproduction

Regenerate the scenario and the reference byte-for-byte (only generation needs
Python; runtime and Rust tests use the offline fixtures). From the repository
root, with the frozen reference interpreter (mpmath 1.3.0, as in
[`distance/README.md`](../distance/README.md)):

```sh
/tmp/sls06-reference/bin/python docs/science/reference/scenario/generate.py
git diff --exit-code -- docs/science/reference/scenario/evaluation.toml \
    docs/science/reference/scenario/independent.json
```

A second full execution reproduced both files exactly.

Run the scenario through the compiled executable in an isolated runtime and
project directory (the same ownership the E2E fixture uses), then export and
plot:

```sh
export SLS_RUNTIME_DIR=/tmp/sls17-runtime
mkdir -p /tmp/sls17-runtime /tmp/sls17-project
cp docs/science/reference/scenario/evaluation.toml /tmp/sls17-project/
cd /tmp/sls17-project

# Submit without waiting; prints the admitted job UUID. The server retains and
# completes the admitted job even after the client exits.
sls run --config evaluation.toml --detach
JOB=<job-uuid-printed-by-the-previous-command>

# Poll the public job list until the job state is "succeeded".
PORT=$(python3 -c "import json;print(json.load(open('$SLS_RUNTIME_DIR/server.json'))['port'])")
PROJ=$(python3 -c "import json;print(json.load(open('.sls/project.json'))['id'])")
curl -s "http://127.0.0.1:$PORT/v1/projects/$PROJ/jobs" | grep -o '"state":"succeeded"'

# Export both representations through the public API (streamed, HTTP/1.1).
curl -s "http://127.0.0.1:$PORT/v1/projects/$PROJ/jobs/$JOB/export?format=csv" -o export.csv
curl -s "http://127.0.0.1:$PORT/v1/projects/$PROJ/jobs/$JOB/export" -o export.json
```

> **First-party client budgets (documented limitation).** The interactive
> `sls run` _without_ `--detach` and the `sls export` command are **not
> verified at 20 000 ticks**: the client wait is bounded to ten seconds and the
> raw export response bound is thirty seconds, while debug-build evaluation of this
> scenario takes ~15–20 s and its streamed JSON export is ~21 MB. Both fail
> visibly with a timeout beyond those bounds and the server retains the work; use the `--detach` +
> job-list polling and public export paths above. Extending the interactive
> run-wait budget for streamed timelines is a tracked follow-up; the public export route streams either format over HTTP/1.1 chunked framing (see
> [server-api.md](../../../api/server-api.md)). The E2E acceptance test observes
> the same: it polls the public job list (light validation) rather than the
> single-record read, and reads both exports through an HTTP/1.1 client with the
> deep-suite ten-second budget — the same budget the ticket-16 integration
> suite uses for large streamed timelines.

The plotting step is offline and not part of `sls` or the CI runtime:

```sh
uv venv --python 3.11 /tmp/sls17-plot
uv pip install --python /tmp/sls17-plot/bin/python matplotlib
/tmp/sls17-plot/bin/python docs/science/reference/scenario/plot.py /tmp/sls17-project/export.csv
```

writes `snr-vs-distance.png` beside this script (SNR on the y-axis against
horizontal distance on the x-axis). The PNG is a generated artifact and is not committed;
`plot.py` regenerates it from any exported CSV.

## Observed limits

- The E2E observations assert a service peak RSS (`VmHWM`) at or below
  64 MiB while the 2.4 MB tick stream and the ~20 MB result store flow
  through the job-owned stores. The check runs on **Linux only** (it reads
  `/proc/<pid>/status`; macOS compiles it out) — the streamed stores and all
  other acceptance checks are platform-neutral. The bound is derived from
  measurement, not arbitrary: the streamed run peaks at about 10.5 MiB, so
  64 MiB keeps roughly sixfold headroom; an implementation that materialized
  every tick frame and/or result row in memory would hold the ~22 MB of
  stored text (19.9 MB result rows + 2.4 MB tick frames) as parsed values
  (an order of magnitude larger) on top of the baseline and exceed the
  bound. It is a regression tripwire for the ticket-15/16 streaming
  contracts, not a performance claim — no general memory budget is set (see
  [local-pipeline.md](../../../local-pipeline.md)).
- Single-record reads of a succeeded 20 000-tick job validate every stored
  row (bounded memory, O(rows) time) and can exceed the interactive client's
  one-second bound in debug builds; listings use the light validation and stay
  fast. This is the accepted ticket-16 contract, not a regression.
- `sls run` without `--detach` exits nonzero with "wait deadline exceeded"
  when evaluation outlives the ten-second client wait; the server retains and
  completes the admitted job (checked by the E2E test's detach path).
