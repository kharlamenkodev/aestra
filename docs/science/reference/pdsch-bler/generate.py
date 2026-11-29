"""Versioned PDSCH AWGN BLER-vs-SNR curve generation, pinned to Sionna 2.2.0.

Offline only: never run by tests or CI. Regenerates ``bler-curves.json`` beside
this script from a frozen Sionna environment. Sionna is Apache-2.0; the committed
JSON is factual curve data, not vendored code.

    python -m venv /tmp/sls-bler-reference
    /tmp/sls-bler-reference/bin/pip install "sionna==2.2.0"
    cp docs/science/reference/pdsch-bler/bler-curves.json /tmp/bler-curves.committed.json
    /tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/generate.py
    cmp /tmp/bler-curves.committed.json docs/science/reference/pdsch-bler/bler-curves.json

Every (MCS, SNR, TBS) point draws from its own deterministic seed, so the output
is byte-for-byte reproducible across runs in the pinned environment regardless of
worker scheduling. Curves are simulated by a pool of single-threaded workers; a
checkpoint file beside this script makes an interrupted run resumable and is
deleted after a successful write.
"""
import json
import time
from multiprocessing import get_context
from pathlib import Path

import torch

from mcs_table import MCS_TABLE_1

ROOT = Path(__file__).parent
TARGET = ROOT / "bler-curves.json"
CHECKPOINT = ROOT / ".bler-curves.checkpoint.json"

CHANNEL = "PDSCH"
GENERATOR_VERSION = "pdsch-bler-v1"
SIONNA_VERSION = "2.2.0"
MCS_TABLE = "TS 38.214 V19.2.0 Table 5.1.3.1-1"
CODING = "TS 38.212 V19.4.0 LDPC base graphs, AWGN, hard-decision belief-propagation decoder"

# MCS 0..2 target code rates (120, 157, 193 x 1024) fall below the 1/5 coderate
# floor of the pinned encoder, which implements no outer repetition coding, so
# the generated family starts at MCS 3. Every TBS is at most 3072 bits so that
# the lowest-rate included MCS (3, rate 251/1024) still fits the base graph 2
# information limit of 3840 bits; larger blocks at those rates are unsupported
# by the pinned encoder.
MCS_INDICES = list(range(3, 29))
TBS_SET_BITS = [1024, 2048, 3072]
SNR_MIN_DB = -10.0
SNR_MAX_DB = 30.0
SNR_STEP_DB = 1.0
MIN_BLOCKS = 200
MAX_BLOCKS = 1000
TAIL_BLOCKS = 200
TARGET_ERRORS = 50
DECODER_ITERATIONS = 20
BATCH_BLOCKS = 200
WORKERS = 6
SEED = 20261128
NOISE_SEED_OFFSET = 0x9E3779B97F4A7C15


def snr_grid() -> list[float]:
    points = round((SNR_MAX_DB - SNR_MIN_DB) / SNR_STEP_DB) + 1
    return [SNR_MIN_DB + i * SNR_STEP_DB for i in range(points)]


def codeword_length(mcs: int, tbs_bits: int) -> int:
    # Smallest codeword covering the transport block at the target code rate,
    # rounded up to a whole number of modulation symbols. The encoder selects
    # the base graph and lifting size itself and rate-matches to this length.
    qm, rate_x1024 = MCS_TABLE_1[mcs]
    n = -(-(tbs_bits * 1024) // rate_x1024)
    return n + (qm - n % qm) % qm


def point_seed(mcs: int, tbs_bits: int, snr_index: int) -> int:
    return (SEED * 1000003 + mcs * 100003 + tbs_bits * 1009 + snr_index) % (2 ** 63)


class Link:
    """One coded-modulation AWGN link for a fixed (MCS, TBS)."""

    def __init__(self, mcs: int, tbs_bits: int):
        from sionna.phy import config
        from sionna.phy.channel import AWGN
        from sionna.phy.fec.ldpc.decoding import LDPC5GDecoder
        from sionna.phy.fec.ldpc.encoding import LDPC5GEncoder
        from sionna.phy.mapping import Demapper, Mapper

        self._k = tbs_bits
        encoder = LDPC5GEncoder(tbs_bits, codeword_length(mcs, tbs_bits))
        self._encoder = encoder
        self._decoder = LDPC5GDecoder(encoder, num_iter=DECODER_ITERATIONS, hard_out=True)
        self._mapper = Mapper("qam", num_bits_per_symbol=MCS_TABLE_1[mcs][0])
        self._demapper = Demapper(
            "app", constellation_type="qam", num_bits_per_symbol=MCS_TABLE_1[mcs][0])
        self._channel = AWGN()
        # Sionna draws channel noise from its own per-device generator, not the
        # torch global RNG, so both generators are reseeded per point below.
        self._noise_rng = config.torch_rng()

    def estimate_bler(self, mcs: int, snr_index: int, budget: int) -> tuple[float, int]:
        snr_db = snr_grid()[snr_index]
        seed = point_seed(mcs, self._k, snr_index)
        torch.manual_seed(seed)
        self._noise_rng.manual_seed((seed + NOISE_SEED_OFFSET) % (2 ** 63))
        no = 10.0 ** (-snr_db / 10.0)
        errors = 0
        blocks = 0
        while blocks < budget:
            batch = min(BATCH_BLOCKS, budget - blocks)
            bits = torch.randint(0, 2, (batch, self._k))
            received = self._channel(self._mapper(self._encoder(bits)), no)
            decoded = self._decoder(self._demapper(received, no))
            errors += int((bits != decoded).any(dim=1).sum())
            blocks += batch
            if blocks >= MIN_BLOCKS and errors >= TARGET_ERRORS:
                break
        return errors / blocks, errors


def simulate_curve(mcs: int, tbs_bits: int) -> list[float]:
    # Sweep the SNR grid upwards. Once a point observes zero errors the curve
    # has reached its tail; later points use the smaller tail budget, so the
    # recorded resolution there is 1/TAIL_BLOCKS rather than 1/MAX_BLOCKS.
    link = Link(mcs, tbs_bits)
    bler = []
    clean = False
    for index in range(len(snr_grid())):
        value, errors = link.estimate_bler(mcs, index, TAIL_BLOCKS if clean else MAX_BLOCKS)
        if errors == 0:
            clean = True
        bler.append(value)
    return bler


def _init_worker() -> None:
    torch.set_num_threads(1)


def _run_curve(job: tuple[int, int]) -> tuple[int, int, list[float], float]:
    mcs, tbs_bits = job
    started = time.time()
    return mcs, tbs_bits, simulate_curve(mcs, tbs_bits), time.time() - started


class CurveArtifact:
    """Writes the versioned BLER curve dataset byte-for-byte."""

    def _load_checkpoint(self) -> dict:
        if CHECKPOINT.exists():
            return json.loads(CHECKPOINT.read_text())
        return {}

    def _save_checkpoint(self, done: dict) -> None:
        CHECKPOINT.write_text(json.dumps(done))

    def write(self) -> None:
        jobs = sorted(
            [(mcs, tbs) for mcs in MCS_INDICES for tbs in TBS_SET_BITS],
            key=lambda job: -codeword_length(*job),
        )
        done = self._load_checkpoint()
        pending = [job for job in jobs if f"{job[0]}:{job[1]}" not in done]
        started = time.time()
        with get_context("fork").Pool(WORKERS, initializer=_init_worker) as pool:
            for mcs, tbs_bits, bler, elapsed in pool.imap_unordered(_run_curve, pending):
                done[f"{mcs}:{tbs_bits}"] = bler
                self._save_checkpoint(done)
                print(f"[pdsch-bler] mcs={mcs} tbs={tbs_bits} took {elapsed:.0f}s "
                      f"({len(done)}/{len(jobs)} curves, {time.time() - started:.0f}s elapsed)",
                      flush=True)
        grid = snr_grid()
        curves = []
        for mcs in MCS_INDICES:
            for tbs_bits in TBS_SET_BITS:
                curves.append({"channel": CHANNEL, "mcs": mcs, "qm": MCS_TABLE_1[mcs][0],
                               "tbs_bits": tbs_bits, "snr_db": grid,
                               "bler": done[f"{mcs}:{tbs_bits}"]})
        artifact = {
            "schema_version": 1,
            "channel": CHANNEL,
            "provenance": {
                "generator_version": GENERATOR_VERSION,
                "sionna_version": SIONNA_VERSION,
                "mcs_table": MCS_TABLE,
                "coding": CODING,
                "channel_model": "AWGN",
                "receiver": "ideal channel knowledge, single codeword per transport block, "
                            "no HARQ, hard-decision BP decoder "
                            f"{DECODER_ITERATIONS} iterations, APP demapper",
                "snr_definition": "Es/N0 in dB over unit-average-energy QAM symbols; "
                                  "noise variance 10**(-snr_db/10) per complex symbol",
                "mcs_indices": MCS_INDICES,
                "tbs_set_bits": TBS_SET_BITS,
                "snr_db": {"min": SNR_MIN_DB, "max": SNR_MAX_DB, "step": SNR_STEP_DB},
                "monte_carlo": {"min_blocks": MIN_BLOCKS, "max_blocks": MAX_BLOCKS,
                                "tail_blocks": TAIL_BLOCKS, "target_errors": TARGET_ERRORS,
                                "batch_blocks": BATCH_BLOCKS, "seed": SEED},
                "tolerance": "BLER points are seeded Monte Carlo estimates; reproducibility "
                             "is byte-for-byte across the pinned environment",
            },
            "curves": curves,
        }
        TARGET.write_text(json.dumps(artifact, indent=2, allow_nan=False) + "\n")
        CHECKPOINT.unlink(missing_ok=True)


if __name__ == "__main__":
    CurveArtifact().write()
