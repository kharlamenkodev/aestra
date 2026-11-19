# Out-and-back template scenario

A reusable time-evolving template: one gNodeB and one UE where the UE starts
**100 m** from the gNodeB, moves away to **300 m**, then returns to the start
point, at a constant speed.

- Kind: `link.uma-los.timeline`; carrier 3.5 GHz; 15 kHz SCS (1 ms slots).
- gNodeB `[0, 0, 25]` (4×4 panel, geometric steering); UE 1×1 panel, identity orientation.
- Radio: 46 dBm / 20 MHz / 290 K / 7 dB NF.
- Trajectory: `x = 100 → 300 → 100 m` at 10 m/s — 20 s out, 20 s back, 40 s total, **40 000 ticks**.
  The trajectory is slot-aligned; the turnaround lands on two adjacent 300 m ticks (a 1 ms dwell),
  and start/return are exact.

## Files

- [`generate.py`](generate.py) — produces `out-and-back.toml` offline; the constants at the top
  (`START_M`, `FAR_M`, `SPEED_M_S`, `SCS_HZ`) are the template knobs.
- [`out-and-back.toml`](out-and-back.toml) — the resolved, runnable scenario (40 000 ticks).
- [`plot.py`](plot.py) — renders the exported CSV as `snr-vs-distance.png` (SNR against horizontal
  distance). The out and back legs coincide because SNR depends only on distance.

## Run

```sh
sls run --config out-and-back.toml --detach      # prints the admitted job UUID
# poll the job list until "succeeded", then export:
sls export <job-id> --format csv
/tmp/sls06-reference/bin/python plot.py export.csv   # -> snr-vs-distance.png
```

For the larger-scenario caveats (interactive `sls run` wait and `sls export` are bounded to 10 s / 30 s
and are not verified at this tick count), see
[../science/reference/scenario/README.md](../science/reference/scenario/README.md); use `--detach` +
polling and the public `/export` route.

## Regenerate / customize

Edit the constants at the top of `generate.py` to change geometry or timing, then regenerate:

```sh
python3 generate.py
```

- `START_M` / `FAR_M` — start and farthest distance from the gNodeB (metres).
- `SPEED_M_S` — constant speed (metres per second).
- `SCS_HZ` — subcarrier spacing (15/30/60/120/240 kHz); the tick duration follows the slot.

`out-and-back.toml` is machine-generated and already in canonical form, so it is excluded from
`taplo fmt` (see `.taplo.toml`). Regenerate it with the generator rather than editing it by hand.
