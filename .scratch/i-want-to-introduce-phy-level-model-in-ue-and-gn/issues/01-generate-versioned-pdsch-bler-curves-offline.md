# 01: Generate versioned PDSCH BLER curves offline

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

> **Read first (your source of truth for the existing code):**
>
> - `docs/science/reference/link-budget/generate.py` — the `Observation` / `Budget` / `Artifact` Protocol pattern and the byte-reproducible JSON writer (`Artifact.write()` ends with `json.dump(..., indent=2, default=str) + '\n'`).
> - `docs/science/reference/link-budget/README.md` — the "Optional reproduction outside normal Rust tests" + license-note convention.
> - `docs/science/reference/two-ue/generate.py` — the multi-artifact generator (`StaticIdentity`, `ReferenceArtifact`, `Publication.write()`).
> - `docs/science/reference/scenario/generate.py` — the single-`ReferenceArtifact` pattern with `allow_nan=False`.
> - `mise.toml` — tasks `fmt` (runs `dprint fmt`, which formats JSON and Markdown) and `ci` (runs `.config/ci/pipeline.sh`).
> - `dprint.json` — JSON/Markdown plugins; `lineWidth: 100`, `indentWidth: 2`, LF newlines; committed JSON must be dprint-formatted.
> - `deny.toml` — license allowlist `MIT` / `Apache-2.0` / `Unicode-3.0` (Sionna is Apache-2.0; the committed JSON is factual data, not vendored code).
> - `docs/science/link-budget-contract.md` — the accepted style for recording primary references, receiver assumptions, and tolerances.
> - `.scratch/phy-layer-pdsch/spec.md` — the scope for this ticket (TS 38.214 Table 5.1.3.1-1, TS 38.212 LDPC, Sionna offline, channel `PDSCH`, provenance, out-of-range rejection).

## Goal & non-goals

**Goal:** Add a pinned Sionna (Apache-2.0) generator that produces the versioned AWGN BLER-vs-SNR
dataset for the PDSCH channel — TS 38.214 Table 1 MCS (QPSK / 16-QAM / 64-QAM) across a small fixed
TBS set and an SNR grid — and commit it under the offline reference convention
(`docs/science/reference/pdsch-bler/`) with recorded provenance, byte-for-byte reproducibility, and
a subset cross-checked against an independent analytic bound. Python is used only at generation
time.

**Non-goals:** No Rust code, no HTTP/CLI/UI change, no runtime curve loading (ticket 02), no
multi-UE or server integration (tickets 03/04), no CBR traffic source (ticket 03), no full
independent-reference acceptance against a published AWGN BLER dataset (ticket 06, US31). The
generator is never run by `mise run ci` and adds no Python dependency to the Rust build, runtime, or
`mise.toml` tools.

## Architecture

This mirrors the existing offline-reference layout: a dedicated directory with a standalone Python
generator (`generate.py`), its committed artifact (`bler-curves.json`), an independent cross-check
script (`validate.py` + `spot-checks.json`), and a `README.md` recording provenance and
reproduction. The shared MCS table lives in `mcs_table.py` so the two scripts don't duplicate it and
`validate.py` avoids importing TensorFlow/Sionna.

The committed `bler-curves.json` is the "curve data" that ticket 02's `BlerCurveRepository` will
load. Its top-level `provenance` object is the authority for the channel, generator/Sionna version,
MCS table, coding, receiver assumptions, TBS set, SNR grid, Monte Carlo budget, and tolerance. Each
curve entry is `{channel, mcs, qm, tbs_bits, snr_db[], bler[]}` with parallel `snr_db` / `bler`
arrays.

Key shapes (exact, as written in the files below):

```python
# mcs_table.py
MCS_TABLE_1: list[tuple[int, int]]          # [(modulation order qm, target code rate x 1024), ...]

# generate.py
def snr_grid() -> list[float]                # -10.0 .. 30.0 dB step 1.0 dB
class Link:
    def __init__(self, mcs: int, tbs_bits: int): ...
    def _codeword_length(self) -> int: ...   # valid NR LDPC n for (tbs, rate, qm)
    def estimate_bler(self, snr_db: float) -> float:
class CurveArtifact:
    def write(self) -> None:                 # writes bler-curves.json

# validate.py
def load_curves() -> list[dict]
def waterfall_snr_db(curve: dict, target: float = 0.1) -> float
def capacity_snr_db(mcs: int) -> float       # 10*log10(2**(rate*qm) - 1)
class SpotChecks:
    def write(self) -> None:                 # writes spot-checks.json
```

## Files to change

- **new** `docs/science/reference/pdsch-bler/mcs_table.py` — shared MCS Table 1 data.
- **new** `docs/science/reference/pdsch-bler/generate.py` — the Sionna BLER curve generator.
- **new** `docs/science/reference/pdsch-bler/validate.py` — structural + independent cross-check.
- **new** `docs/science/reference/pdsch-bler/bler-curves.json` — generated, committed curve data.
- **new** `docs/science/reference/pdsch-bler/spot-checks.json` — generated, committed cross-check report.
- **new** `docs/science/reference/pdsch-bler/README.md` — provenance + reproduction + license.

## Code to write

`docs/science/reference/pdsch-bler/mcs_table.py`:

```python
"""TS 38.214 Table 5.1.3.1-1 rows 0..28: (modulation order qm, target code rate x 1024).

Rows 29..31 are reserved and excluded. Verify every row against the pinned
TS 38.214 V19.2.0 PDF before committing.
"""

MCS_TABLE_1 = [
    (2, 120), (2, 157), (2, 193), (2, 251), (2, 308),
    (2, 379), (2, 449), (2, 526), (2, 602), (2, 679),
    (4, 378), (4, 434), (4, 490), (4, 553), (4, 616),
    (4, 658), (4, 699), (6, 438), (6, 466), (6, 517),
    (6, 567), (6, 616), (6, 666), (6, 719), (6, 772),
    (6, 822), (6, 873), (6, 910), (6, 948),
]
```

`docs/science/reference/pdsch-bler/generate.py`:

```python
"""Versioned PDSCH AWGN BLER-vs-SNR curve generation, pinned to Sionna 2.2.0.

Offline only: never run by tests or CI. Regenerates ``bler-curves.json`` beside
this script from a frozen Sionna environment. Sionna is Apache-2.0; the committed
JSON is factual curve data, not vendored code.

    python -m venv /tmp/sls-bler-reference
    /tmp/sls-bler-reference/bin/pip install "sionna==2.2.0"
    /tmp/sls-bler-reference/bin/python docs/science/reference/pdsch-bler/generate.py
    cmp docs/science/reference/pdsch-bler/bler-curves.json /tmp/sls-bler-reference/bler-curves.json
"""
import json
import math
from pathlib import Path

import tensorflow as tf
from sionna.phy.channel import AWGN
from sionna.phy.fec.ldpc.decoding import LDPC5GDecoder
from sionna.phy.fec.ldpc.encoding import LDPC5GEncoder
from sionna.phy.mapping import Demapper, Mapper
from sionna.phy.utils import BinarySource

from mcs_table import MCS_TABLE_1

ROOT = Path(__file__).parent
TARGET = ROOT / "bler-curves.json"

CHANNEL = "PDSCH"
GENERATOR_VERSION = "pdsch-bler-v1"
SIONNA_VERSION = "2.2.0"
MCS_TABLE = "TS 38.214 V19.2.0 Table 5.1.3.1-1"
CODING = "TS 38.212 V19.4.0 LDPC base graphs, AWGN, belief-propagation decoder"

TBS_SET_BITS = [1024, 4096, 8192]
SNR_MIN_DB = -10.0
SNR_MAX_DB = 30.0
SNR_STEP_DB = 1.0
MIN_BLOCKS = 500
MAX_BLOCKS = 20000
TARGET_ERRORS = 100
DECODER_ITERATIONS = 40


def snr_grid() -> list[float]:
    points = round((SNR_MAX_DB - SNR_MIN_DB) / SNR_STEP_DB) + 1
    return [SNR_MIN_DB + i * SNR_STEP_DB for i in range(points)]


class Link:
    """One coded-modulation AWGN link for a fixed (MCS, TBS)."""

    def __init__(self, mcs: int, tbs_bits: int):
        self._mcs = mcs
        self._tbs_bits = tbs_bits
        self._qm, rate_x1024 = MCS_TABLE_1[mcs]
        self._rate = rate_x1024 / 1024.0
        self._n = self._codeword_length()

    def _codeword_length(self) -> int:
        # NR base graph 1 (22 lifting columns) for large blocks or high rate,
        # base graph 2 (10 columns) otherwise; n must be a multiple of the column
        # count, cover the info bits at the target rate, and be a whole number of
        # modulation symbols (n % qm == 0).
        columns = 22 if (self._tbs_bits > 3824 or self._rate > 2.0 / 3.0) else 10
        minimum = math.ceil(self._tbs_bits / self._rate)
        n = math.ceil(minimum / columns) * columns
        while n % self._qm != 0:
            n += columns
        return n

    def _model(self):
        encoder = LDPC5GEncoder(self._tbs_bits, self._n)
        decoder = LDPC5GDecoder(encoder, num_iter=DECODER_ITERATIONS, hard_out=True)
        mapper = Mapper("qam", num_bits_per_symbol=self._qm)
        demapper = Demapper("app", constellation_type="qam", num_bits_per_symbol=self._qm)
        return encoder, decoder, mapper, demapper

    def estimate_bler(self, snr_db: float) -> float:
        encoder, decoder, mapper, demapper = self._model()
        source = BinarySource()
        channel = AWGN()
        no = tf.constant(10.0 ** (-snr_db / 10.0), dtype=tf.float32)
        errors = 0
        blocks = 0
        while blocks < MAX_BLOCKS:
            batch = min(MAX_BLOCKS - blocks, 200)
            bits = source([batch, self._tbs_bits])
            codewords = encoder(bits)
            symbols = mapper(codewords)
            received = channel([symbols, no])
            llrs = demapper([received, no])
            decoded = decoder(llrs)
            wrong = tf.reduce_any(bits != decoded, axis=1)
            errors += int(tf.reduce_sum(tf.cast(wrong, tf.int32)).numpy())
            blocks += batch
            if blocks >= MIN_BLOCKS and errors >= TARGET_ERRORS:
                break
        return errors / blocks


class CurveArtifact:
    """Writes the versioned BLER curve dataset byte-for-byte."""

    def write(self) -> None:
        grid = snr_grid()
        curves = []
        for mcs, (qm, _) in enumerate(MCS_TABLE_1):
            for tbs_bits in TBS_SET_BITS:
                link = Link(mcs, tbs_bits)
                bler = [link.estimate_bler(snr_db) for snr_db in grid]
                curves.append({"channel": CHANNEL, "mcs": mcs, "qm": qm,
                               "tbs_bits": tbs_bits, "snr_db": grid, "bler": bler})
        artifact = {
            "schema_version": 1,
            "channel": CHANNEL,
            "provenance": {
                "generator_version": GENERATOR_VERSION,
                "sionna_version": SIONNA_VERSION,
                "mcs_table": MCS_TABLE,
                "coding": CODING,
                "channel_model": "AWGN",
                "receiver": "ideal channel knowledge, single codeword, no HARQ, "
                            f"hard-decision BP decoder {DECODER_ITERATIONS} iterations",
                "tbs_set_bits": TBS_SET_BITS,
                "snr_db": {"min": SNR_MIN_DB, "max": SNR_MAX_DB, "step": SNR_STEP_DB},
                "monte_carlo": {"min_blocks": MIN_BLOCKS, "max_blocks": MAX_BLOCKS,
                                "target_errors": TARGET_ERRORS},
                "tolerance": "BLER points are Monte Carlo estimates; reproducibility is "
                             "byte-for-byte across the pinned environment",
            },
            "curves": curves,
        }
        TARGET.write_text(json.dumps(artifact, indent=2, allow_nan=False) + "\n")


if __name__ == "__main__":
    CurveArtifact().write()
```

`docs/science/reference/pdsch-bler/validate.py`:

```python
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
    return all(curve["bler"][i + 1] <= curve["bler"][i] + 1e-9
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
        group.sort(key=lambda curve: curve["tbs_bits"], reverse=True)
        waterfalls = [waterfall_snr_db(curve) for curve in group]
        if any(waterfalls[i + 1] > waterfalls[i] + 1e-6
               for i in range(len(waterfalls) - 1)):
            return False
    return True


def check_shannon_lower_bound(curve: dict, margin_db: float = 1.0) -> bool:
    return waterfall_snr_db(curve) >= capacity_snr_db(curve["mcs"]) - margin_db


class SpotChecks:
    def write(self) -> None:
        curves = load_curves()
        subset = [curve for curve in curves
                  if curve["tbs_bits"] == 4096 and curve["mcs"] in (0, 13, 28)]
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
```

**Notes for the implementer**

- Confirm the exact Sionna 2.2.0 import paths and call shapes (`LDPC5GEncoder(k, n)`,
  `LDPC5GDecoder(encoder, num_iter=..., hard_out=True)`, `Mapper("qam", num_bits_per_symbol=...)`,
  `Demapper("app", constellation_type="qam", ...)`, `AWGN`, `BinarySource`) against the pinned docs;
  the code follows Sionna's "5G Channel Coding" tutorial.
- Confirm `_codeword_length` returns a valid NR LDPC codeword length: `n = 22·Zc` (BG1) or `10·Zc`
  (BG2) with `Zc` from TS 38.212 Table 5.3.2-1, and `n % qm == 0`. `LDPC5GEncoder` raises on an
  invalid `n`, so round up to the next valid length if Sionna rejects one.
- Confirm the AWGN noise convention (`no = 10**(-snr_db/10)` for unit-energy QAM symbols) against
  Sionna's `AWGN`; pass the same `no` to the demapper.
- Verify all 29 Table 5.1.3.1-1 rows against the pinned TS 38.214 V19.2.0 PDF (rows 29–31 are
  reserved and excluded).
- The three Python files are not formatted by any repo tool (no Python formatter here); keep them
  in the existing `generate.py` style (4-space indent, snake_case, class-based `write()`).
- `mise run fmt` (dprint) will reformat the committed JSON and the README; commit its output.
- The Monte Carlo budget (29 MCS × 3 TBS × 41 SNR ≈ 3567 points) may take hours on CPU; TensorFlow
  uses a GPU automatically when one is available.
- Record the exact `pip freeze` (or at least Sionna + TensorFlow versions) in the README.
- Do not add Sionna/Python to `Cargo.toml`, `mise.toml` tools, or CI; generation stays manual.

## Tests to write

All in `validate.py`, one assertion per check, written to `spot-checks.json`:

- `check_monotonic` — each curve's `bler` is non-increasing in `snr_db` (within `1e-9`).
- `check_unit_interval` — every `bler` value lies in `[0, 1]`.
- `check_waterfall_ordering_mcs` — for a fixed TBS, the BLER=0.1 SNR is non-decreasing in MCS index.
- `check_waterfall_ordering_tbs` — for a fixed MCS, the BLER=0.1 SNR is non-increasing in TBS (larger
  TBS → lower waterfall).
- `check_shannon_lower_bound` — every curve's BLER=0.1 SNR is not below the AWGN capacity SNR
  `10*log10(2**(rate*qm) - 1)` minus a `1.0 dB` margin (a code can never beat capacity).
- Reproducibility (manual, not CI): regenerate and `cmp` byte-for-byte, as in the generator docstring.

## Implementation order

1. Create `docs/science/reference/pdsch-bler/` and write `mcs_table.py`.
2. Write `generate.py` and `validate.py`.
3. Create the frozen environment and run the generator and validator once.
4. Write `README.md` (provenance, reproduction, license, the exact `pip freeze`).
5. Run `mise run fmt` (formats the committed JSON + Markdown via dprint).
6. Verify byte-reproducibility: regenerate and `cmp bler-curves.json` clean; rerun `validate.py` and
   confirm every check is `true`.
7. Run `mise run ci` (must stay green; no Rust code changed).

## Acceptance criteria & definition of done

- [ ] `mcs_table.py`, `generate.py`, `validate.py`, and `README.md` exist under `docs/science/reference/pdsch-bler/`.
- [ ] `bler-curves.json` is committed, dprint-formatted, and byte-reproducible (`cmp` clean after regeneration).
- [ ] `spot-checks.json` is committed and every check in `checks` is `true`.
- [ ] Provenance records generator version, Sionna version, MCS table, coding, `channel = "PDSCH"`, receiver assumptions, TBS set, SNR grid, Monte Carlo budget, and tolerance.
- [ ] No Python/Sionna dependency is added to `Cargo.toml`, `mise.toml` tools, or CI; generation is manual only.
- [ ] `mise run fmt` and `mise run ci` both pass.
