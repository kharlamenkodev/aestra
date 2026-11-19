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

## Files

- [`generate.py`](generate.py) — produces `boresight-crossing.toml` offline; the constants at the top
  (`X_M`, `Y_START_M`, `Y_END_M`, `SPEED_M_S`, `SCS_HZ`) are the template knobs.
- [`boresight-crossing.toml`](boresight-crossing.toml) — the resolved, runnable scenario (30 000 ticks).
- [`plot.py`](plot.py) — renders the exported CSV as `snr-vs-lateral.png` (SNR against lateral
  position `y`), which is a parabola.

## Run

```sh
sls run --config boresight-crossing.toml --detach      # prints the admitted job UUID
# poll the job list until "succeeded", then export:
sls export <job-id> --format csv
/tmp/sls06-reference/bin/python plot.py export.csv   # -> snr-vs-lateral.png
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

- `X_M` — fixed distance along the boresight (+x), metres; sets the closest approach.
- `Y_START_M` / `Y_END_M` — lateral start and end (metres); the traverse is symmetric when
  `Y_START_M = -Y_END_M`.
- `SPEED_M_S` — constant speed (metres per second).
- `SCS_HZ` — subcarrier spacing (15/30/60/120/240 kHz); the tick duration follows the slot.

`boresight-crossing.toml` is machine-generated and already in canonical form, so it is excluded from
`taplo fmt` (see `.taplo.toml`). Regenerate it with the generator rather than editing it by hand.
