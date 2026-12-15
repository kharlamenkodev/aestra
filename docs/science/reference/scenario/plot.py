"""Offline SNR-versus-distance plot for the committed evaluation scenario.

Reads the job-owned CSV result of a completed timeline job (one downlink and
one uplink row per tick, with a leading ``# key: <json>`` metadata section),
plots the downlink series, and writes ``snr-vs-distance.png`` beside this
script. Never run by tests or CI.

    /tmp/sls17-plot/bin/python docs/science/reference/scenario/plot.py <job>.csv
"""
import csv
import sys
from pathlib import Path

import matplotlib.pyplot as plt

ROOT = Path(__file__).parent


def series(rows: list[dict], column: str) -> list[float]:
    return [float(row[column]) for row in rows]


def main() -> None:
    source = Path(sys.argv[1])
    with source.open(newline="", encoding="utf-8") as stream:
        rows = [row for row in csv.DictReader(line for line in stream if not line.startswith("# "))
                if row.get("direction") == "downlink"]
    if not rows:
        raise SystemExit(f"result CSV {source} has no downlink rows")
    figure, axis = plt.subplots(figsize=(8, 4.5))
    axis.plot(
        series(rows, "propagation_horizontal_distance_m [m]"),
        series(rows, "snr_db [dB]"),
        linewidth=1,
    )
    axis.set_xlabel("horizontal distance [m]")
    axis.set_ylabel("SNR [dB]")
    axis.set_title("Evaluation scenario: UE moving 100 m along +x at 10 m/s, 3.5 GHz UMa LOS")
    axis.grid(True, alpha=0.3)
    figure.tight_layout()
    target = ROOT/"snr-vs-distance.png"
    figure.savefig(target, dpi=150)
    print(target)


if __name__ == "__main__":
    main()
