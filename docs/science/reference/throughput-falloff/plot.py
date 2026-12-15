"""Offline delivered-bitrate-versus-distance plot for the throughput-falloff scenario.

Reads the job-owned CSV result of a completed throughput-falloff job (one
downlink and one uplink row per tick, with a leading ``# key: <json>``
metadata section), bins the downlink rows only, and writes
``goodput-vs-distance.png`` beside this script: the distance-binned mean
delivered downlink bitrate against horizontal distance, falling from the
one-block-per-slot rate (6.144 Mbps) to zero as the link SNR crosses the
MCS 28 BLER threshold. Never run by tests or CI.

    /tmp/sls17-plot/bin/python docs/science/reference/throughput-falloff/plot.py <job>.csv
"""
import csv
import sys
from collections import defaultdict
from pathlib import Path

import matplotlib.pyplot as plt

ROOT = Path(__file__).parent
SLOT_S = 0.0005
BIN_M = 25.0


def rows(source: Path) -> list[dict]:
    with source.open(newline="", encoding="utf-8") as stream:
        return [row for row in csv.DictReader(line for line in stream if not line.startswith("# "))
                if row.get("direction") == "downlink"]


def main() -> None:
    source = Path(sys.argv[1])
    data = rows(source)
    if not data:
        raise SystemExit(f"result CSV {source} has no rows")
    bins: dict[int, list[float]] = defaultdict(list)
    for row in data:
        distance = float(row["propagation_horizontal_distance_m [m]"])
        goodput = float(row["phy_goodput_bits [bit]"])
        key = round(distance / BIN_M)
        bins[key].append(goodput / SLOT_S / 1e6)
    ordered = sorted(bins.items())
    x = [key * BIN_M for key, _ in ordered]
    y = [sum(values) / len(values) for _, values in ordered]
    figure, axis = plt.subplots(figsize=(8, 4.5))
    axis.plot(x, y, linewidth=2)
    axis.axhline(3072 / SLOT_S / 1e6, color="grey", linewidth=1, linestyle="--")
    axis.set_xlabel("horizontal distance [m]")
    axis.set_ylabel("delivered bitrate [Mbps]")
    axis.set_title(
        "Throughput falloff: UE moving 1000 m to 2500 m, MCS 28, 6.144 Mbps full load"
    )
    axis.grid(True, alpha=0.3)
    figure.tight_layout()
    target = ROOT / "goodput-vs-distance.png"
    figure.savefig(target, dpi=150)
    print(target)


if __name__ == "__main__":
    main()
