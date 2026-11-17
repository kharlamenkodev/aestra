"""Offline SNR-versus-lateral-position plot for the boresight-crossing scenario.

Reads any CSV exported from a completed timeline job (the public
``/export?format=csv`` route) and writes ``snr-vs-lateral.png`` beside this
script. Never run by tests or CI. Because the UE moves perpendicular to the
boresight, SNR is a parabola peaked at the crossing.

    /tmp/sls06-reference/bin/python docs/examples/boresight-crossing/plot.py export.csv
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
        series(rows, "ue_position_m_y [m]"),
        series(rows, "snr_db [dB]"),
        linewidth=1,
    )
    axis.set_xlabel("lateral position y [m]")
    axis.set_ylabel("SNR [dB]")
    axis.set_title("Boresight crossing: UE traverses y = -150 -> 150 m at x = 100 m, 3.5 GHz UMa LOS")
    axis.grid(True, alpha=0.3)
    figure.tight_layout()
    target = ROOT/"snr-vs-lateral.png"
    figure.savefig(target, dpi=150)
    print(target)


if __name__ == "__main__":
    main()
