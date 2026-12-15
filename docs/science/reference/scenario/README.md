# Evaluation scenario (milestone acceptance gate)

The committed acceptance scenario for the initial SLS milestone: one gNodeB at
`[0,0,25]` m (4×4 panel, geometric steering) and one UE (1×1 panel, identity
orientation) moving 100 m along +x from `[100,0,1.5]` to `[200,0,1.5]` m at a
constant 10 m/s over 10 s — 20 000 slot-aligned ticks (0.5 ms slots at 30 kHz
SCS). Carrier 3.5 GHz; bidirectional schema-3 radio (`uma-los-timeline-v4`):
shared 20 MHz / 290 K, downlink 46 dBm / 7 dB NF (PDSCH) and uplink 23 dBm / 5 dB
NF (PUSCH). Every tick
frame carries the complete pose of both nodes — the stationary gNodeB repeats
`[0,0,25]` with identity `orientation` and the UE carries its per-tick
`position_m` with identity `orientation`; each tick `i` places the UE at
`x = 100 + 100·(i/19999)`, so the first tick is exactly `[100,0,1.5]` and the
last exactly `[200,0,1.5]`.

[evaluation.toml](evaluation.toml) is the canonical committed scenario and the
server-owned definition: the running server parses it at startup and serves it
as the bundled catalog scenario `move-away` (label "Move Away"). It is never
submitted by a client. [generate.py](generate.py) regenerates it offline (never
run by tests or CI); [independent.json](independent.json) holds the independent
70-digit start/end SNR and path loss for both directions (`expected` for
downlink and `uplink_expected` for uplink); [plot.py](plot.py) renders the job-owned
CSV result as `snr-vs-distance.png`. The milestone checks are enforced by
`crates/aestra-cli/tests/e2e/scenario.rs` through the real executable, which
launches this scenario through the scenario route and reads the server-side CSV
from the project's job store.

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
revision `uma-los-timeline-v4`, are recorded verbatim in the artifact. The
uplink column composes the independent 70-digit UE-transmitter / gNodeB-receiver
oracle of [`uplink-budget/generate.py`](../uplink-budget/generate.py) on the same
geometries; on the reciprocal LOS path its SNR is exactly 21.00 dB below the
downlink SNR (`-23 dB` transmit power offset by `+2.00 dB` from the quieter
5 dB versus 7 dB receiver noise figure).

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
project directory (the same ownership the E2E fixture uses). Scenarios launch
by catalog id through the scenario route; the server owns the TOML and the
client never submits a configuration:

```sh
export AESTRA_RUNTIME_DIR=/tmp/aestra-scenario-runtime
mkdir -p /tmp/aestra-scenario-runtime /tmp/aestra-scenario-project
aestra scenario ls   # starts (or reuses) the shared server
PORT=$(python3 -c "import json;print(json.load(open('$AESTRA_RUNTIME_DIR/server.json'))['port'])")

# Open the isolated project.
PROJ=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects" \
    -H 'Content-Type: application/json' -d '{"root":"/tmp/aestra-scenario-project"}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")

# Launch the committed scenario by id; 202 admits the job with its known tick count.
JOB=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects/$PROJ/scenarios/move-away/jobs" \
    -H 'Content-Type: application/json' -d '{}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")

# Poll the public job list until the state leaves queued/running; debug
# evaluation of this scenario takes ~15-20 s.
curl -s "http://127.0.0.1:$PORT/v1/projects/$PROJ/jobs" | grep -o '"state":"succeeded"'

# The result is the job-owned CSV in the project's job store; it is never
# served over HTTP.
ls /tmp/aestra-scenario-project/.aestra/jobs/$JOB.csv
```

The CSV is self-describing: two `# key: <json>` metadata lines (provenance and
configuration), one unit-bearing RFC 4180 `key [unit]` header, then two rows
per tick (downlink then uplink, 40 000 rows total) in tick order; `plot.py`
plots the downlink rows. See
[server-api.md](../../../api/server-api.md) for the route and result contract.

Stop the shared server afterwards (it refuses while a job is queued/running):

```sh
aestra server shutdown   # `aestra server shutdown` is the compatibility alias
```

The plotting step is offline and not part of `aestra` or the CI runtime:

```sh
uv venv --python 3.11 /tmp/sls17-plot
uv pip install --python /tmp/sls17-plot/bin/python matplotlib
/tmp/sls17-plot/bin/python docs/science/reference/scenario/plot.py /tmp/aestra-scenario-project/.aestra/jobs/$JOB.csv
```

writes `snr-vs-distance.png` beside this script (SNR on the y-axis against
horizontal distance on the x-axis). The committed PNG is a generated artifact;
`plot.py` regenerates it from any completed job's CSV result.

## Observed limits

- Debug-build evaluation of the 20 000-tick scenario takes ~15-20 s; the job
  list is the polling surface (the E2E polls it with a bounded deadline).
- The CSV result appears in the project's job store only on success: a
  cancelled or failed job publishes no result, and its record carries the
  terminal state and error instead.
- Results are read from the project-local job store, not over HTTP; the
  retired `/result`, `/export` and `/manifest` routes answer
  404 `route_not_found`.
