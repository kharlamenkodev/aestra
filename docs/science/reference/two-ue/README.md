# Two-UE scenario (multi-UE acceptance gate)

The committed acceptance scenario for independent multi-UE evaluation: one
stationary gNodeB at `[0,0,25]` m (4×4 panel, geometric steering per UE) and
two UEs (1×1 panels, identity orientations): `ue_1` moves along +x from
`[100,0,1.5]` m at 10 m/s, so tick `i` (0.5 ms slots at 30 kHz SCS, `t = i·0.0005`)
places it at `x = 100 + 10t` — `[100,0,1.5]` at tick 0, `[150,0,1.5]` at tick
10000 (t = 5 s) and `[199.995,0,1.5]` at tick 19999 (t = 9.9995 s); `ue_2`
stays stationary at `[150,100,1.5]` m. Carrier 3.5 GHz; schema-3 bidirectional
radio: shared 20 MHz / 290 K, downlink 46 dBm / 7 dB NF and uplink 23 dBm / 5 dB
NF, identical to the single-UE scenarios. Every tick frame carries
the complete explicit pose of all three nodes, including the repeated
stationary poses; the 20 000 ticks produce exactly 80 000 ordered `(tick,
ue_id, direction)` observations (downlink then uplink per UE). Unlike the move-away scenario's endpoint-inclusive
interpolation, this trajectory is the plain half-open sampling `x = 100 + 0.005i`.

[evaluation.toml](evaluation.toml) is the canonical committed scenario and the
server-owned definition: the running server parses it at startup and serves it
as the bundled catalog scenario `two-ue` (label "Two UEs"). It is never
submitted by a client. [generate.py](generate.py) regenerates it offline (never
run by tests or CI); [independent.json](independent.json) holds the independent
70-digit downlink and uplink reference observations for both UEs at ticks 0,
10000 and 19999. The acceptance checks are enforced by
`crates/aestra-cli/tests/e2e/scenario.rs` and
`crates/aestra-server/tests/http/scenarios.rs`, which launch this scenario through
the scenario route and read the server-side CSV from the project's job store.

## Independent reference and provenance

`independent.json` never contains production Rust/API output. Each sample's
`expected` (downlink) observations reuse the accepted ticket08 70-digit mpmath
1.3.0 budget generator ([`link-budget/generate.py`](../link-budget/generate.py),
the same route as the distance reference's `expected` column and the single-UE
scenario reference), and `uplink_expected` reuses the independent 70-digit
[`UplinkBudget`](../uplink-budget/generate.py) generator (UE 23 dBm local
boresight transmit, gNodeB 5 dB NF geometric receive), both composed directly
on each sampled (tick, UE) geometry. Rotation matrices,
separable Dirichlet factors, squared-distance logarithms and exact SI noise
arithmetic are independent of the runtime endpoint summation/hypot/binary64
calculations; string decimal quantities retain the full 70-digit precision and
the Rust tests round them to binary64 only for comparison. The artifact records
each sample's UE identity, tick, time, UE position and full endpoint
configuration, including the pinned model revision `uma-los-timeline-v4`, so a
shared input-generation mistake is caught by the explicit trajectory assertions
before numerical agreement is even considered. Each UE uses the full configured
conducted power with independent geometric gNodeB tracking; the observations
describe two independently served links, never simultaneous transmission.

Each UE also owns its own uplink `TrafficLoad`, and the gNodeB draws each UE's
PUSCH verdicts from a per-link seeded stream (`Prng::for_link(seed, "gnb", ue_id)`),
so one UE's uplink verdicts never consume another UE's draw sequence.

| Quantity                         | Tolerance |
| -------------------------------- | --------- |
| Per-sample DL/UL path loss / SNR | 1e-8 dB   |

The budget is the accepted ingredient rounding bound from the distance
reference; it permits accumulated binary64 operations without concealing wrong
units, duplicated array gain, horizontal-for-spatial distance, breakpoint
slope, noise reference or shared/duplicated UE steering.

## Reproduction

Regenerate the scenario and the reference byte-for-byte (only generation needs
Python; runtime and Rust tests use the offline fixtures). From the repository
root, with the frozen reference interpreter (mpmath 1.3.0, as in
[`distance/README.md`](../distance/README.md)):

```sh
/tmp/sls06-reference/bin/python docs/science/reference/two-ue/generate.py
git diff --exit-code -- docs/science/reference/two-ue/evaluation.toml \
    docs/science/reference/two-ue/independent.json
```

Run the scenario through the compiled executable in an isolated runtime and
project directory (the same ownership the E2E fixture uses). Scenarios launch
by catalog id through the scenario route; the server owns the TOML and the
client never submits a configuration:

```sh
export AESTRA_RUNTIME_DIR=/tmp/aestra-two-ue-runtime
mkdir -p /tmp/aestra-two-ue-runtime /tmp/aestra-two-ue-project
aestra scenario ls   # starts (or reuses) the shared server
PORT=$(python3 -c "import json;print(json.load(open('$AESTRA_RUNTIME_DIR/server.json'))['port'])")

PROJ=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects" \
    -H 'Content-Type: application/json' -d '{"root":"/tmp/aestra-two-ue-project"}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")

curl -s -X POST "http://127.0.0.1:$PORT/v1/projects/$PROJ/scenarios/two-ue/jobs" \
    -H 'Content-Type: application/json' -d '{}'
```

The completed job publishes `.aestra/jobs/<job_id>.csv` with the `ue_id` identity
and `direction` columns: 80 000 rows, one downlink and one uplink row per
`(tick, ue_id)` in tick-major, lexicographic-UE, downlink-first order.
