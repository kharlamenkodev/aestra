"""Offline SNR-versus-distance plot for the out-and-back template scenario.

Reads any CSV exported from a completed timeline job (the public
``/export?format=csv`` route) and writes ``snr-vs-distance.png`` beside this
script. Never run by tests or CI. The out and back legs overlap because SNR
depends only on distance, so the curve is traced twice.

    /tmp/sls06-reference/bin/python docs/examples/out-and-back/plot.py export.csv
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
        rows = list(csv.DictReader(stream))
    if not rows:
        raise SystemExit(f"exported CSV {source} has no rows")
    figure, axis = plt.subplots(figsize=(8, 4.5))
    axis.plot(
        series(rows, "propagation_horizontal_distance_m [m]"),
        series(rows, "snr_db [dB]"),
        linewidth=1,
    )
    axis.set_xlabel("horizontal distance [m]")
    axis.set_ylabel("SNR [dB]")
    axis.set_title("Out-and-back template: UE 100 m -> 300 m -> 100 m at 10 m/s, 3.5 GHz UMa LOS")
    axis.grid(True, alpha=0.3)
    figure.tight_layout()
    target = ROOT/"snr-vs-distance.png"
    figure.savefig(target, dpi=150)
    print(target)


if __name__ == "__main__":
    main()
