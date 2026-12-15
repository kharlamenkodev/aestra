# Throughput-falloff scenario (BLER-driven goodput demonstration)

The committed acceptance scenario for a downlink whose delivered goodput falls
from its one-block-per-slot rate to zero as a UE moves away and the link SNR
crosses the BLER threshold: one gNodeB at `[0,0,25]` m (4×4 panel, geometric
steering) and one UE (1×1 panel, identity orientation) moving straight along +x
from `[1000,0,1.5]` m to `[2500,0,1.5]` m — 20 000 slot-aligned ticks (0.5 ms
slots at 30 kHz SCS). Carrier 3.5 GHz; schema-3 bidirectional radio: shared
20 MHz / 290 K, downlink 46 dBm / 7 dB NF and uplink 23 dBm / 5 dB NF.

[evaluation.toml](evaluation.toml) is the canonical committed scenario and the
server-owned definition: the running server parses it at startup and serves it
as the bundled catalog scenario `throughput-falloff` (label "Throughput
Falloff"). It is never submitted by a client. [generate.py](generate.py)
regenerates it offline (never run by tests or CI); [independent.json](independent.json)
holds the independent 70-digit start/end SNR and path loss; [plot.py](plot.py)
renders the job-owned CSV result as `goodput-vs-distance.png`.

## PHY and traffic

The downlink carries a full one-block-per-slot load: `phy.downlink` configures MCS 28, a
3072-bit transport block and `bitrate_bps = 6144000` (the uplink scope stays
below capacity at 1 Mbps), which offers exactly one
block per 0.5 ms slot (the single-block capacity is `3072 / 0.0005 = 6.144 Mbps`,
the only rate the PDSCH model can deliver). The trajectory lies entirely beyond
the 560 m breakpoint, so the link SNR falls monotonically from ~28.6 dB at 1000 m
to ~12.7 dB at 2500 m — always inside the generated BLER grid (−10…30 dB). The
MCS 28 BLER curve is 0 above ~21 dB and 1 below ~18 dB, so the delivered
goodput is a full 3072-bit block per slot out to ~1.56 km, drops through the
~1.6–1.8 km transition band as the seeded block verdicts increasingly error,
and is zero beyond ~1.8 km. The observed per-tick goodput is therefore binary
(0 or 6.144 Mbps); the smooth fall appears when goodput is averaged over
distance bins.

## Independent reference and provenance

`independent.json` never contains production Rust/API output. Its `expected`
observations reuse the accepted ticket08 70-digit mpmath 1.3.0 budget generator
([`link-budget/generate.py`](../link-budget/generate.py)), composed directly on
the first and last tick geometry, exactly like the single-UE scenario reference.
The recorded start/end SNR are ~28.59 dB and ~12.68 dB; the reference does not
attempt to reproduce the seeded per-tick BLER verdicts (those are a deterministic
function of the committed curve and the recorded seed, verified separately at the
zero/one BLER endpoints).

| Quantity                 | Tolerance |
| ------------------------ | --------- |
| Start/end SNR, path loss | 1e-8 dB   |

## Reproduction

Regenerate the scenario and the reference byte-for-byte (only generation needs
Python; runtime and Rust tests use the offline fixtures). From the repository
root, with the frozen reference interpreter (mpmath 1.3.0, as in
[`scenario/README.md`](../scenario/README.md)):

```sh
/tmp/sls06-reference/bin/python docs/science/reference/throughput-falloff/generate.py
git diff --exit-code -- docs/science/reference/throughput-falloff/evaluation.toml \
    docs/science/reference/throughput-falloff/independent.json
```

Run the scenario through the compiled executable in an isolated runtime and
project directory, then plot the completed job's CSV (the same ownership the E2E
fixture uses):

```sh
export AESTRA_RUNTIME_DIR=/tmp/aestra-falloff-runtime
mkdir -p /tmp/aestra-falloff-runtime /tmp/aestra-falloff-project
aestra scenario ls   # starts (or reuses) the shared server
PORT=$(python3 -c "import json;print(json.load(open('$AESTRA_RUNTIME_DIR/server.json'))['port'])")

PROJ=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects" \
    -H 'Content-Type: application/json' -d '{"root":"/tmp/aestra-falloff-project"}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")

curl -s -X POST "http://127.0.0.1:$PORT/v1/projects/$PROJ/scenarios/throughput-falloff/jobs" \
    -H 'Content-Type: application/json' -d '{}'
```

The completed job publishes `.aestra/jobs/<job_id>.csv`: 40 000 rows, one downlink
and one uplink row per tick, with the `direction`, `phy_goodput_bits` and
`propagation_horizontal_distance_m` columns; `plot.py` bins the downlink rows only.
Plot it offline (not part of `aestra` or the CI runtime):

```sh
uv venv --python 3.11 /tmp/sls-falloff-plot
uv pip install --python /tmp/sls-falloff-plot/bin/python matplotlib
/tmp/sls-falloff-plot/bin/python docs/science/reference/throughput-falloff/plot.py /tmp/aestra-falloff-project/.aestra/jobs/$JOB.csv
```

writes `goodput-vs-distance.png` beside this script (delivered bitrate on the
y-axis against horizontal distance on the x-axis).
