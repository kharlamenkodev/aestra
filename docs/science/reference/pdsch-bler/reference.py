"""Independent analytic anchor observations for the PDSCH BLER lookup acceptance.

Offline only: never run by tests or CI. Regenerates ``reference-observations.json``
beside this script with the Python standard library alone::

    /tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/reference.py
    cmp docs/science/reference/pdsch-bler/reference-observations.json \\
        /tmp/reference-observations.committed.json

The route is analytic and shares no code, model, or Monte Carlo with the Sionna
generator or with the production lookup. At the two endpoints of the generated
SNR grid every generated (MCS, TBS) operating point lies far on one side of the
AWGN capacity of its coded spectral efficiency, so the delivery probability is
pinned by information theory alone: below capacity the strong converse forces
every transport block to error, and far above capacity a vanishing block error
probability is achievable (Shannon 1948; the finite-blocklength refinement of
Polyanskiy, Poor and Verdu, 2010, quantifies how far). No receiver, however
implemented, can deviate from these anchors, so agreement between the committed
Monte Carlo curves and these observations is evidence about the curve data and
the lookup, never a self-comparison.

Each point records the saturated BLER (1.0 at the grid floor, 0.0 at the grid
ceiling). The ``certification`` section records, per endpoint, the tightest
spectral-efficiency margin over all 78 operating points and the corresponding
Gaussian Q-function upper bound Q(x) <= exp(-x^2/2) / (x * sqrt(2*pi)) on the
deviation from the saturated limit; the generation refuses to write the
artifact unless every point's bound sits two orders of magnitude under the
committed tolerance.

The only input shared with the Sionna route is ``mcs_table.py``, the pinned
TS 38.214 Table 5.1.3.1-1 operating-point table: both routes must describe the
same standardized points for the comparison to mean anything. The codeword
length rule (TS 38.212 rate matching to the smallest whole-symbol codeword
covering the block at the target rate) is restated here from the specification,
not imported from the Sionna generator.
"""
import json
import math
from pathlib import Path

from mcs_table import MCS_TABLE_1

ROOT = Path(__file__).parent
TARGET = ROOT / "reference-observations.json"

CHANNEL = "pdsch"
MCS_INDICES = list(range(3, 29))
TBS_SET_BITS = [1024, 2048, 3072]
SNR_MIN_DB = -10.0
SNR_MAX_DB = 30.0
TOLERANCE_ABS = 1e-6
CERTIFICATION_HEADROOM = 100.0

SOURCE = (
    "analytic AWGN capacity anchors: Shannon capacity with the strong converse, "
    "quantified by the Polyanskiy-Poor-Verdu finite-blocklength normal "
    "approximation and its Gaussian Q-function upper bound, evaluated on the "
    "TS 38.214 Table 1 operating points with the Python standard library; "
    "no Sionna code, model, or Monte Carlo and no production lookup equations"
)


def channel_uses(mcs: int, tbs_bits: int) -> float:
    # TS 38.212 rate matching: the smallest codeword covering the transport
    # block at the target code rate, rounded up to a whole number of
    # modulation symbols, divided into complex QAM channel uses.
    qm, rate_x1024 = MCS_TABLE_1[mcs]
    coded_bits = -(-(tbs_bits * 1024) // rate_x1024)
    coded_bits += (qm - coded_bits % qm) % qm
    return coded_bits / qm


def capacity_bits_per_use(snr_db: float) -> float:
    # Complex AWGN capacity at Es/N0: C = log2(1 + Es/N0) bits per channel use.
    return math.log2(1.0 + 10.0 ** (snr_db / 10.0))


def q_log10_upper_bound(z: float) -> float:
    # log10 of the standard bound Q(z) <= exp(-z^2/2) / (z * sqrt(2*pi)) for
    # z > 0; computed in the logarithm so deep tails never underflow.
    return -(z * z) / (2.0 * math.log(10.0)) - math.log10(z * math.sqrt(2.0 * math.pi))


def deviation_log10_bound(mcs: int, tbs_bits: int, snr_db: float) -> float:
    # Normal-approximation distance from the saturated limit, as a log10 upper
    # bound: z = sqrt(n) * |C - R| / sqrt(V) with the complex-AWGN dispersion
    # V = (1 - (1 + snr)^-2) * (log2 e)^2.
    snr = 10.0 ** (snr_db / 10.0)
    n = channel_uses(mcs, tbs_bits)
    margin = abs(capacity_bits_per_use(snr_db) - tbs_bits / n)
    dispersion = (1.0 - (1.0 + snr) ** -2) * math.log2(math.e) ** 2
    return q_log10_upper_bound(math.sqrt(n) * margin / math.sqrt(dispersion))


def anchor(mcs: int, tbs_bits: int, snr_db: float, bler: float) -> dict:
    return {"mcs": mcs, "tbs": tbs_bits, "snr_db": snr_db, "bler": bler}


def certification(snr_db: float) -> dict:
    # The tightest margin over all operating points certifies every point at
    # this SNR endpoint: a larger margin only deepens the tail.
    worst = min(
        (
            {
                "mcs": mcs,
                "tbs": tbs_bits,
                "margin_bits_per_use": abs(
                    capacity_bits_per_use(snr_db) - tbs_bits / channel_uses(mcs, tbs_bits)
                ),
                "log10_deviation_bound": deviation_log10_bound(mcs, tbs_bits, snr_db),
            }
            for mcs in MCS_INDICES
            for tbs_bits in TBS_SET_BITS
        ),
        key=lambda point: point["margin_bits_per_use"],
    )
    if worst["log10_deviation_bound"] > -math.log10(TOLERANCE_ABS * CERTIFICATION_HEADROOM):
        raise SystemExit(
            f"the {snr_db} dB anchor is not certified: deviation bound "
            f"10^{worst['log10_deviation_bound']:.1f} exceeds the "
            f"{CERTIFICATION_HEADROOM}x headroom under the {TOLERANCE_ABS} tolerance"
        )
    return {"snr_db": snr_db, "worst_margin": worst}


def main() -> None:
    points = [
        anchor(mcs, tbs_bits, SNR_MIN_DB, 1.0)
        for mcs in MCS_INDICES
        for tbs_bits in TBS_SET_BITS
    ] + [
        anchor(mcs, tbs_bits, SNR_MAX_DB, 0.0)
        for mcs in MCS_INDICES
        for tbs_bits in TBS_SET_BITS
    ]
    artifact = {
        "schema_version": 1,
        "channel": CHANNEL,
        "source": SOURCE,
        "tolerance": {"bler_abs": TOLERANCE_ABS},
        "certification": {
            "criterion": "every operating point's Gaussian Q-function upper bound on the "
            "deviation from the saturated limit sits at least two orders of magnitude "
            "under the committed absolute tolerance",
            "snr_grid_floor": certification(SNR_MIN_DB),
            "snr_grid_ceiling": certification(SNR_MAX_DB),
        },
        "points": points,
    }
    TARGET.write_text(json.dumps(artifact, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    main()
