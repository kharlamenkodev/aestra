"""Structural + independent analytic cross-checks for the committed BLER curves.

Offline only: never run by tests or CI. Reads ``bler-curves.json`` and writes
``spot-checks.json`` beside this script:

    /tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/validate.py
"""
import json
import math
from pathlib import Path

from mcs_table import MCS_TABLE_1

ROOT = Path(__file__).parent
SOURCE = ROOT / "bler-curves.json"
OUTPUT = ROOT / "spot-checks.json"
CROSS_BLER = 0.1
# Monte Carlo tolerance for the monotonicity check: adjacent SNR points are
# independent seeded estimates, so a small upward jitter is statistical noise,
# not a broken waterfall. 0.02 absolute covers points estimated from as few as
# TAIL_BLOCKS blocks; the relative term covers the steep transition region.
MONOTONIC_ABSOLUTE_SLACK = 0.02
MONOTONIC_RELATIVE_SLACK = 0.3
# The TBS coding-gain ordering at these block sizes is smaller than the
# waterfall-position noise of the recorded Monte Carlo budget (plus the fixed
# 20-iteration decoder, which slightly penalizes longer codewords), so the
# cross-TBS ordering check tolerates 0.5 dB and guards against gross family
# or block-size mix-ups rather than sub-decibel effects.
TBS_ORDERING_SLACK_DB = 0.5


def load_curves() -> list[dict]:
    return json.loads(SOURCE.read_text())["curves"]


def waterfall_snr_db(curve: dict, target: float = CROSS_BLER) -> float:
    snrs, blers = curve["snr_db"], curve["bler"]
    for i in range(len(blers) - 1):
        if blers[i] >= target >= blers[i + 1]:
            fraction = (target - blers[i]) / (blers[i + 1] - blers[i])
            return snrs[i] + fraction * (snrs[i + 1] - snrs[i])
    raise ValueError("curve never crosses the target BLER")


def capacity_snr_db(mcs: int) -> float:
    qm, rate_x1024 = MCS_TABLE_1[mcs]
    return 10.0 * math.log10(2.0 ** (qm * rate_x1024 / 1024.0) - 1.0)


def check_monotonic(curve: dict) -> bool:
    return all(curve["bler"][i + 1] <= curve["bler"][i] + MONOTONIC_ABSOLUTE_SLACK
               + MONOTONIC_RELATIVE_SLACK * curve["bler"][i]
               for i in range(len(curve["bler"]) - 1))


def check_unit_interval(curve: dict) -> bool:
    return all(0.0 <= value <= 1.0 for value in curve["bler"])


def check_waterfall_ordering_mcs(curves: list[dict]) -> bool:
    by_tbs: dict[int, list[dict]] = {}
    for curve in curves:
        by_tbs.setdefault(curve["tbs_bits"], []).append(curve)
    for group in by_tbs.values():
        group.sort(key=lambda curve: curve["mcs"])
        waterfalls = [waterfall_snr_db(curve) for curve in group]
        if any(waterfalls[i + 1] < waterfalls[i] - 1e-6
               for i in range(len(waterfalls) - 1)):
            return False
    return True


def check_waterfall_ordering_tbs(curves: list[dict]) -> bool:
    by_mcs: dict[int, list[dict]] = {}
    for curve in curves:
        by_mcs.setdefault(curve["mcs"], []).append(curve)
    for group in by_mcs.values():
        # Larger transport blocks code closer to capacity, so sorted by
        # decreasing TBS the waterfall SNR must be non-decreasing.
        group.sort(key=lambda curve: curve["tbs_bits"], reverse=True)
        waterfalls = [waterfall_snr_db(curve) for curve in group]
        if any(waterfalls[i + 1] < waterfalls[i] - TBS_ORDERING_SLACK_DB
               for i in range(len(waterfalls) - 1)):
            return False
    return True


def check_shannon_lower_bound(curve: dict, margin_db: float = 1.0) -> bool:
    return waterfall_snr_db(curve) >= capacity_snr_db(curve["mcs"]) - margin_db


class SpotChecks:
    def write(self) -> None:
        curves = load_curves()
        subset = [curve for curve in curves
                  if curve["tbs_bits"] == 2048 and curve["mcs"] in (3, 16, 28)]
        spot = [{"mcs": curve["mcs"], "qm": curve["qm"], "tbs_bits": curve["tbs_bits"],
                 "waterfall_snr_db": waterfall_snr_db(curve),
                 "capacity_snr_db": capacity_snr_db(curve["mcs"])} for curve in subset]
        checks = {
            "monotonic_non_increasing": all(check_monotonic(curve) for curve in curves),
            "bler_within_unit_interval": all(check_unit_interval(curve) for curve in curves),
            "waterfall_ordered_by_mcs": check_waterfall_ordering_mcs(curves),
            "waterfall_ordered_by_tbs": check_waterfall_ordering_tbs(curves),
            "shannon_lower_bound_holds": all(check_shannon_lower_bound(curve)
                                             for curve in curves),
        }
        OUTPUT.write_text(json.dumps({"checks": checks, "subset": spot},
                                     indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    SpotChecks().write()
