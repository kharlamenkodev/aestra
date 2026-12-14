# Boresight-crossing template scenario

A reusable time-evolving template where the UE moves **perpendicular** to the gNodeB's radiation
direction instead of away from it. The gNodeB radiates along +x; the UE moves along the +y axis at
fixed x and passes directly in front of the gNodeB, so the distance and off-boresight angle are both
symmetric about the crossing. The result is a **parabola**: SNR peaks at the closest approach
(y = 0) and falls off symmetrically to both sides.

- Kind: `link.uma-los.timeline`; carrier 3.5 GHz; 15 kHz SCS (1 ms slots).
- gNodeB `[0, 0, 25]` (4×4 panel, geometric steering); UE 1×1 panel, identity orientation.
- Radio: 46 dBm / 20 MHz / 290 K / 7 dB NF.
- Trajectory: `y = -150 → +150 m` at fixed `x = 100 m` (10 m/s) — 30 s total, **30 000 ticks**.
  Closest approach is `y = 0` (100 m from the gNodeB).
- Every tick frame carries the complete pose of both nodes: the stationary
  gNodeB repeats `[0, 0, 25]` with identity orientation while the UE pose
  follows the trajectory.

## Files

- [`generate.py`](generate.py) — produces `boresight-crossing.toml` offline; the constants at the top
  (`X_M`, `Y_START_M`, `Y_END_M`, `SPEED_M_S`, `SCS_HZ`) are the template knobs.
- [`boresight-crossing.toml`](boresight-crossing.toml) — the resolved, runnable scenario (30 000 ticks).
  It is the server-owned definition: the running server parses it at startup and serves it as the
  bundled catalog scenario `perpendicular-crossing` (label "Perpendicular Crossing"); it is never
  submitted by a client.
- [`plot.py`](plot.py) — renders a completed job's CSV result as `snr-vs-lateral.png` (SNR against
  lateral position `y`), which is a parabola.

## Run

Scenarios launch by catalog id through the co-equal browser and CLI frontends (in the browser,
pick the project, then "Perpendicular Crossing" under **New Job**). The equivalent raw HTTP flow
against the shared server:

```sh
aestra ui   # starts (or reuses) the shared server; `sls ui` is the same
PORT=$(python3 -c "import json;print(json.load(open('$HOME/.local/state/aestra/server.json'))['port'])")
PROJ=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects" \
    -H 'Content-Type: application/json' -d '{"root":"/path/to/project"}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")
JOB=$(curl -s -X POST "http://127.0.0.1:$PORT/v1/projects/$PROJ/scenarios/perpendicular-crossing/jobs" \
    -H 'Content-Type: application/json' -d '{}' \
    | python3 -c "import json,sys;print(json.load(sys.stdin)['id'])")
# poll the job list until "succeeded", then plot the job-owned CSV result:
/tmp/sls06-reference/bin/python plot.py /path/to/project/.aestra/jobs/$JOB.csv   # -> snr-vs-lateral.png
```

The result is the job-owned CSV in the project's `.aestra/jobs/` store; it is never served over HTTP.
See [../../science/reference/scenario/README.md](../../science/reference/scenario/README.md) for the full
route and result contract.

## Regenerate / customize

Edit the constants at the top of `generate.py` to change geometry or timing, then regenerate:

```sh
python3 generate.py
```

- `X_M` — fixed distance along the boresight (+x), metres; sets the closest approach.
- `Y_START_M` / `Y_END_M` — lateral start and end (metres); the traverse is symmetric when
  `Y_START_M = -Y_END_M`.
- `SPEED_M_S` — constant speed (metres per second).
- `SCS_HZ` — subcarrier spacing (15/30/60/120/240 kHz); the tick duration follows the slot.

`boresight-crossing.toml` is machine-generated and already in canonical form, so it is excluded from
`taplo fmt` (see `.taplo.toml`). Regenerate it with the generator rather than editing it by hand. The
definition is compiled into the binary with `include_str!`: after regenerating it, rebuild the
workspace and restart the server for the changed definition to be served.
