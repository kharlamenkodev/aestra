"""Independent 70-digit UE-to-gNodeB (PUSCH) uplink link-budget reference.

Offline only: never run by tests or CI. Regenerates ``independent.json`` beside
this script with the frozen reference interpreter (mpmath 1.3.0):

    /tmp/sls06-reference/bin/python docs/science/reference/uplink-budget/generate.py

The route is independent of the Rust runtime: it reuses the analytic rotation
and separable Dirichlet array-factor oracle from ``link-budget/generate.py``
in the UE-as-transmitter (1x1 local boresight) and gNodeB-as-receiver (4x4
geometric receive steering) direction, with the UMa LOS Decimal path loss and
exact SI noise arithmetic at 23 dBm UE conducted power and 5 dB gNodeB NF.
"""
import copy
import importlib
import json
import sys
from decimal import Decimal, localcontext
from pathlib import Path
from typing import Protocol

from mpmath import mp

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
Endpoint = importlib.import_module("link-budget.generate").Endpoint

ROOT = Path(__file__).parent


class Observation(Protocol):
    def observation(self) -> dict: ...


class UplinkBudget(Observation):
    """One reciprocal UMa LOS link budget in the UE-to-gNodeB direction."""

    def __init__(self, configuration: dict, arithmetic):
        self._configuration = configuration
        self._arithmetic = arithmetic

    def observation(self) -> dict:
        m = self._arithmetic
        c = self._configuration
        gnb = m.matrix(c["gnb"]["position_m"])
        ue = m.matrix(c["ue"]["position_m"])
        look = gnb - ue
        distance = m.norm(look)
        tx = Endpoint(c["ue"], look / distance, 1, "local-boresight", m).observation()
        rx = Endpoint(c["gnb"], -look / distance, 4, "geometric", m).observation()
        with localcontext() as context:
            context.prec = 70
            x, y, z = [Decimal(str(v)) for v in (look[0], look[1], look[2])]
            d2 = x * x + y * y + z * z
            f = Decimal(str(c["carrier_hz"]))
            b = Decimal(96) * (Decimal(str(gnb[2])) - 1) * f / Decimal(300000000)
            loss = Decimal(28) + 20 * (f / Decimal(10) ** 9).log10() + 11 * d2.log10()
            if (x * x + y * y).sqrt() > b:
                loss += 9 * (d2 / (b * b + z * z)).log10()
        radio = c.get("radio", {})
        scope = radio.get("uplink", radio)
        pt = m.mpf(scope.get("tx_power_dbm", 23))
        bandwidth = m.mpf(radio.get("channel_bandwidth_hz", 20000000))
        temperature = m.mpf(radio.get("source_temperature_k", 290))
        nf = m.mpf(scope.get("rx_noise_figure_db", 5))
        noise = m.mpf("1.380649e-23") * bandwidth * (temperature + 290 * (m.power(10, nf / 10) - 1))
        received = pt + tx["total_gain_dbi"] + rx["total_gain_dbi"] - m.mpf(str(loss))
        ndb = 10 * m.log10(noise) + 30
        return {"path_loss_db": m.mpf(str(loss)), "ue_tx": tx, "gnb_rx": rx,
                "received_signal_dbm": received, "received_signal_w": m.power(10, (received - 30) / 10),
                "noise_dbm": ndb, "noise_w": noise, "snr_db": received - ndb}


def cases() -> list[tuple[str, dict]]:
    base = {"kind": "link.uma-los.uplink-reference", "carrier_hz": 3500000000,
            "gnb": {"position_m": [0, 0, 25]},
            "ue": {"position_m": [35, 0, 1.5],
                   "orientation": {"bearing_deg": 180, "downtilt_deg": 0, "slant_deg": 0}},
            "radio": {"channel_bandwidth_hz": 20000000, "subcarrier_spacing_hz": 30000,
                      "source_temperature_k": 290,
                      "downlink": {"tx_power_dbm": 46, "rx_noise_figure_db": 7},
                      "uplink": {"tx_power_dbm": 23, "rx_noise_figure_db": 5}}}
    variants = [
        ("reference", {}),
        ("move-away-start", {"/ue/position_m/0": 100}),
        ("move-away-end", {"/ue/position_m/0": 200}),
        ("off-axis-receive-steering", {"/ue/position_m": [60, 80, 1.5],
                                       "/ue/orientation/bearing_deg": -126.86989764584402}),
        ("ue-off-boresight", {"/ue/orientation/bearing_deg": 0}),
    ]
    for name, changes in variants:
        config = copy.deepcopy(base)
        for path, value in changes.items():
            target = config
            keys = path.strip("/").split("/")
            for key in keys[:-1]:
                target = target[int(key)] if isinstance(target, list) else target[key]
            key = int(keys[-1]) if isinstance(target, list) else keys[-1]
            target[key] = value
        yield name, config


class Artifact:
    def __init__(self, target: Path):
        self._target = target

    def write(self) -> None:
        arithmetic = mp.clone()
        arithmetic.dps = 70
        rows = [{"name": name, "configuration": config,
                 "expected": UplinkBudget(config, arithmetic).observation()}
                for name, config in cases()]
        document = {
            "precision_digits": 70,
            "arithmetic": "mpmath 1.3.0 70-digit; independent UE-tx local-boresight / "
                          "gNB-rx geometric Dirichlet factors + Decimal UMa LOS + exact SI noise",
            "tolerance_db": "1e-8",
            "cases": rows,
        }
        self._target.write_text(json.dumps(document, indent=2, default=str, allow_nan=False) + "\n")


if __name__ == "__main__":
    Artifact(ROOT / "independent.json").write()
