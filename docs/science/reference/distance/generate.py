"""Optional independent high-precision and executed pinned-tool distance evidence."""
import hashlib
import importlib
import inspect
import json
from pathlib import Path
import sys
from typing import Protocol

import numpy as np
from mpmath import mp
from scipy.constants import Boltzmann

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from sweep.generate import ReferenceCase

Budget = importlib.import_module("link-budget.generate").Budget
Reference = importlib.import_module("uma-los.generate").Reference
SionnaReference = importlib.import_module("uma-los.generate").SionnaReference


class Configuration(Protocol):
    def configuration(self): ...


class Observation(Protocol):
    def observation(self): ...


class Publication(Protocol):
    def write(self): ...


class Geometry(Configuration):
    def __init__(self, distance, azimuth, height, arithmetic):
        self._distance = distance
        self._azimuth = azimuth
        self._height = height
        self._arithmetic = arithmetic

    def configuration(self):
        m = self._arithmetic
        phi = m.radians(self._azimuth)
        return {"kind": "link.uma-los.evaluate", "schema_version": 1,
                "model": {"id": "uma-los-link-budget"}, "carrier_hz": 3500000000,
                "gnb": {"position_m": [0, 0, 25]},
                "ue": {"position_m": [float(self._distance*m.cos(phi)),
                                        float(self._distance*m.sin(phi)), self._height]}}


class ToolBudget(Observation):
    def __init__(self, configuration, arithmetic):
        self._configuration = configuration
        self._arithmetic = arithmetic

    def observation(self):
        c = self._configuration
        m = self._arithmetic
        vector = m.matrix(c["ue"]["position_m"])-m.matrix(c["gnb"]["position_m"])
        horizontal = m.sqrt(vector[0]**2+vector[1]**2)
        theta, phi = float(m.degrees(m.acos(vector[2]/m.norm(vector)))), float(m.degrees(m.atan2(vector[1], vector[0])))
        antenna = ReferenceCase({"dimensions": [[4, 4], [1, 1]],
                    "rotations": [[0, 0, 0], [0, 0, 0]],
                    "steering": ["geometric", "local-boresight"],
                    "directions_deg": [[theta, phi]]}).observations()["rows"][0]
        inputs = [{"distance_m": float(horizontal), "carrier_hz": c["carrier_hz"],
                   "ut_height_m": c["ue"]["position_m"][2]}]
        raw = SionnaReference(inputs).observations()[0]
        spatial = SionnaReference(inputs).observations(True)[0]
        reference = Reference(str(horizontal), str(c["carrier_hz"]), str(c["ue"]["position_m"][2]))
        si = reference.observation("299792458")["attenuation_db"]
        rounded = reference.observation("300000000")["attenuation_db"]
        adapted = spatial + rounded - si
        gains = [element[2]+10*np.log10(np.dot(factor, factor))
                 for element, factor in zip(antenna["elements"], antenna["factors"])]
        noise_w = Boltzmann*290*20000000*np.power(10.0, 7/10)
        signal_w = 0.001*np.power(10.0, 46/10)*np.prod(np.power(10.0, np.array(gains)/10))*np.power(10.0, -adapted/10)
        return {"antenna": antenna, "original_loss_db": raw, "spatial_si_loss_db": spatial,
                "decimal_si_loss_db": si, "rounded_adapted_loss_db": adapted,
                "received_signal_w": float(signal_w), "noise_w": float(noise_w),
                "received_signal_dbm": float(10*np.log10(signal_w/0.001)),
                "noise_dbm": float(10*np.log10(noise_w/0.001)),
                "snr_db": float(10*np.log10(signal_w/noise_w))}


class Artifact(Publication):
    def __init__(self, target):
        self._target = target

    def write(self):
        m = mp.clone()
        m.dps = 70
        root = Path(__file__).parent
        configuration = json.loads((root/"configuration.json").read_text())
        definitions = [(35+5*i, 0, 1.5) for i in range(194)]
        definitions += [(d, 0, 1.5) for d in [559.999, 560, 560.001]]
        definitions += [(d, a, h) for d, a, h in [(35, -75, 2.5), (270, 32.5, 12), (1000, 179, 1.5)]]
        rows = []
        for distance, azimuth, height in definitions:
            c = Geometry(distance, azimuth, height, m).configuration()
            rows.append({"distance_m": distance, "azimuth_deg": azimuth, "height_m": height,
                         "configuration": c, "expected": Budget(c, m).observation(),
                         "tool": ToolBudget(c, m).observation()})
        from sionna.phy.channel.tr38901 import PanelArray
        from sionna.phy.channel.tr38901.uma_scenario import UMaScenario
        from sionna.phy.channel.tr38901.system_level_scenario import SystemLevelScenario
        from sionna.phy.channel.tr38901.channel_coefficients import ChannelCoefficientsGenerator
        sources = [PanelArray, UMaScenario, SystemLevelScenario, ChannelCoefficientsGenerator]
        hashes = {Path(inspect.getfile(source)).name:
                  hashlib.sha256(Path(inspect.getfile(source)).read_bytes()).hexdigest() for source in sources}
        artifact = {"configuration": configuration, "precision_digits": 70,
                    "upstream_commit": "20d2bcaec8d43ec38f8ab6da6c390b5f84c237b4",
                    "source_sha256": hashes, "rows": rows}
        Path(self._target).write_text(json.dumps(artifact, default=str, indent=2, allow_nan=False)+'\n')


if __name__ == '__main__':
    Artifact(sys.argv[1]).write()
