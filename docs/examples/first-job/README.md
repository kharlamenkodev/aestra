# First Job: reproducible README example

This directory preserves historical browser captures and offline Result plots from an executed
walkthrough. The browser frontend has since been removed; current CLI usage is documented in the
[root README](../../../README.md), which embeds the Result plots. This record also includes the
Throughput Falloff SNR and goodput-transition plots. Every image and number below comes
from an executed Aestra 0.1.0 build at commit `faac616` (`aestra` and the `sls` alias),
not from the approved design book or hand-written values.

## Browser captures

- [browser-catalog.png](browser-catalog.png): the **New Job** catalog served by the embedded
  browser UI (`1280×800`), captured in ticket 04's isolated browser session
  (`~/.aestra-capture-tgawGP/project`, 2026-12-13 21:47 UTC / 00:47 local at UTC+03:00). It
  shows all four bundled Scenarios and their server-derived geometry previews; parameters
  are fixed in this version.
- [browser-dashboard.png](browser-dashboard.png): a live **Move Away** dashboard (Job id prefix
  `0578…75bb`, 5% / 983 of 20 000 ticks) from the same ticket 04 capture session. It illustrates
  the running dashboard and frozen configuration (`link.uma-los.timeline`, revision
  `uma-los-timeline-v3`); the completed CLI walkthrough Jobs plotted below were recorded
  separately at 2026-12-13 22:57 UTC and have different Job UUIDs.

## Executed first-use walkthrough

The walkthrough ran `target/debug/aestra` and `target/debug/sls` from the checkout
(written as `aestra` and `sls` below) against an isolated runtime directory and Project
store so no existing user state was touched:

```sh
ROOT=/tmp/opencode/aestra-ticket05
mkdir -p "$ROOT/runtime" "$ROOT/project"
printf 'port = 0\n' > "$ROOT/runtime/server.toml"
export SLS_RUNTIME_DIR="$ROOT/runtime"

aestra --version                              # aestra 0.1.0
sls --version                                 # aestra 0.1.0 (same implementation)
aestra project init --project "$ROOT/project" # Initialized empty project in ...
aestra scenario ls                            # discovers/starts the shared loopback server
aestra run move-away --project "$ROOT/project"
sls run throughput-falloff --project "$ROOT/project" --detach --quiet
sls wait ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc --project "$ROOT/project"
aestra ps --project "$ROOT/project"
aestra inspect b66c959c-2099-429b-8635-41bf73e2c8a9 --project "$ROOT/project"
aestra server status
aestra server shutdown
```

`aestra run <scenario>` without `--detach` prints the Job id, reports progress on stderr,
and exits 0 on `succeeded` (2 on `failed`, 3 on `cancelled`). `--json` and `--quiet` provide
machine-readable output for scripts. The browser at `http://localhost:<port>` drives the
same server and Project store; closing either frontend leaves the shared server running
until `aestra server shutdown` (or the UI's **Shutdown** button).

## Recorded Jobs and Provenance

| Job id                                 | Scenario             | Rows   | Started (UTC)           | Finished (UTC)          |
| -------------------------------------- | -------------------- | ------ | ----------------------- | ----------------------- |
| `b66c959c-2099-429b-8635-41bf73e2c8a9` | `move-away`          | 20 000 | 2026-12-13 22:57:09.074 | 2026-12-13 22:57:33.983 |
| `ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc` | `throughput-falloff` | 20 000 | 2026-12-13 22:57:40.761 | 2026-12-13 22:58:05.286 |

Both Jobs share the frozen `uma-los-link-budget` / `uma-los-timeline-v3` configuration:

- **Nodes and antenna:** one gNodeB at `[0, 0, 25]` m with a 4×4 rectangular panel
  (0.5λ spacing in both axes, identity orientation, geometric steering toward the UE) and
  one 1×1 UE panel (identity orientation). Scalar matched polarization; 8 dBi element peak
  gain, 65° horizontal/vertical 3 dB beamwidths, 30 dB attenuation caps.
- **Radio:** 3.5 GHz carrier, 46 dBm total conducted power, 20 MHz rectangular integration
  bandwidth (`matched-rectangular-channel-v1`), 290 K source temperature, 7 dB UE noise
  figure (`source-plus-fixed-receiver-temperature-v1`), 30 kHz SCS (validated metadata;
  0.5 ms slot).
- **Trajectory (`move-away`):** the UE moves from `[100, 0, 1.5]` m to `[200, 0, 1.5]` m at
  10 m/s (`x = 100 + 100·i/19999` for tick `i = 0…19999`, 10 s total).
- **Trajectory (`throughput-falloff`):** the UE moves from `[1000, 0, 1.5]` m to
  `[2500, 0, 1.5]` m (`x = 1000 + 1500·i/19999` for tick `i = 0…19999`, reaching exactly
  2500 m at the final tick), beyond the 560 m UMa LOS breakpoint (`pl2`).
- **PHY (`move-away`):** PDSCH, MCS 3, TBS 1024 bit, CBR 1 000 000 bit/s, seed 42. Each
  0.5 ms slot offers `floor(1e6 × 0.0005 / 1024) = 0` blocks, so no block lookup runs and
  the PHY counters stay zero.
- **PHY (`throughput-falloff`):** PDSCH, MCS 28, TBS 3072 bit, CBR 6 144 000 bit/s, seed 42 —
  exactly one 3072-bit block per 0.5 ms slot (6.144 Mbps single-block capacity).
- **Provenance:** `tr38901-19.1.0-array-v1` and `tr38901-19.1.0-orientation-v1` (exact SI
  `c = 299792458` m/s), `tr38901-19.1.0-uma-los-v1` (rounded `c = 300000000` m/s, shadow
  fading disabled), `pdsch-bler-v1` (Sionna 2.2.0 offline Monte Carlo curves, TS 38.214
  Table 5.1.3.1-1 MCS 3–28, TBS {1024, 2048, 3072} bit, −10…30 dB SNR grid), engine 0.1.0.

### Observed values vs independent references

The self-describing CSVs at `<project>/.sls/jobs/<job-id>.csv` begin with `# provenance:` and
`# configuration:` JSON lines and a unit-bearing RFC 4180 header (`tick [1]`, `t_s [s]`,
`ue_id`, …, `propagation_path_loss_db [dB]`, `snr_db [dB]`, `phy_bler [1]`,
`phy_goodput_bits [bit]`).

| Quantity (Move Away)   | Tick 0 (100 m) | Tick 19 999 (200 m) | Independent 70-digit reference                                        |
| ---------------------- | -------------- | ------------------- | --------------------------------------------------------------------- |
| UMa LOS path loss [dB] | 83.138156677   | 89.569525399        | [independent.json](../../science/reference/scenario/independent.json) |
| Received signal [dBm]  | −39.593682306  | −45.655881876       | [independent.json](../../science/reference/scenario/independent.json) |
| Thermal noise [dBm]    | −93.964887238  | −93.964887238       | [independent.json](../../science/reference/scenario/independent.json) |
| Link-budget SNR [dB]   | 54.371204931   | 48.309005362        | 54.371204931 / 48.309005362                                           |

The 70-digit `mpmath` 1.3.0 endpoints (`docs/science/reference/scenario/independent.json`)
agree within the 1e-8 dB acceptance budget. For **Throughput Falloff**, SNR falls from
28.589045035 dB at 1000 m to 12.679796134 dB at 2500 m (70-digit reference in
[throughput-falloff/independent.json](../../science/reference/throughput-falloff/independent.json)).
The first errored block
occurs at tick 8583 (1643.757 m), and the last delivered block at tick 11129 (1834.717 m):
across 1.64–1.83 km the seeded draws alternate between full 3072-bit delivery and zero,
with 9 563 blocks delivered and 10 437 errored overall.

## Offline Result plots

With the shared server stopped, `aestra plot` reads the job-owned CSV, validates the Vega-Lite
spec against the Result's field catalog, and renders through the pinned `vl-convert` 1.9.0
tool (`mise install --locked` provides it):

```sh
aestra plot b66c959c-2099-429b-8635-41bf73e2c8a9 \
  docs/examples/first-job/snr-vs-distance.vl.json \
  --project "$ROOT/project" --format png \
  --output docs/examples/first-job/snr-vs-distance.png

aestra plot ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc \
  docs/examples/first-job/throughput-falloff-snr.vl.json \
  --project "$ROOT/project" --format png \
  --output docs/examples/first-job/throughput-falloff-snr.png

aestra plot ecf4c62c-6c18-4d1e-a4b8-5403c8ddb7fc \
  docs/examples/first-job/goodput-transition.vl.json \
  --project "$ROOT/project" --format png \
  --output docs/examples/first-job/goodput-transition.png
```

Re-running the same Job id and spec reproduces the PNG bytes identically. Substitute your
own Job id when reproducing from a fresh `aestra run`. The saved spec stores no rows; the
CLI binds the CSV rows in a temporary file passed to `vl-convert` and removes it afterward.

![Move Away SNR vs horizontal distance](snr-vs-distance.png)

![Throughput Falloff SNR vs horizontal distance](throughput-falloff-snr.png)

![Throughput Falloff seeded per-tick goodput, 1620–1860 m](goodput-transition.png)
