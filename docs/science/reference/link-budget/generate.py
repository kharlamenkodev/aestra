"""Independent analytic budgets; optional mpmath 1.3.0, BSD-3-Clause."""
import copy
import json
import sys
from decimal import Decimal, localcontext
from typing import Protocol
from mpmath import mp


class Observation(Protocol):
    def observation(self): ...


class Endpoint(Observation):
    def __init__(self, row, look, dimension, steering, arithmetic):
        self._arithmetic = arithmetic
        self._row = row
        self._look = look
        self._dimension = dimension
        self._steering = steering

    def _local(self, vector):
        m = self._arithmetic
        o = self._row.get("orientation", {})
        a, b, c = [m.radians(o.get(key, 0)) for key in
                   ("bearing_deg", "downtilt_deg", "slant_deg")]
        rz = m.matrix([[m.cos(a), -m.sin(a), 0], [m.sin(a), m.cos(a), 0], [0, 0, 1]])
        ry = m.matrix([[m.cos(b), 0, m.sin(b)], [0, 1, 0], [-m.sin(b), 0, m.cos(b)]])
        rx = m.matrix([[1, 0, 0], [0, m.cos(c), -m.sin(c)], [0, m.sin(c), m.cos(c)]])
        return (rz * ry * rx).T * vector

    def observation(self):
        m = self._arithmetic
        v = self._local(self._look)
        theta = m.degrees(m.acos(v[2]))
        phi = m.degrees(m.atan2(v[1], v[0]))
        p = self._row.get("element_parameters", {})
        gain = p.get("peak_gain_dbi", 8) - min(
            min(12*((theta-90)/p.get("vertical_3db_beamwidth_deg", 65))**2,
                p.get("vertical_sidelobe_attenuation_db", 30)) +
            min(12*(phi/p.get("horizontal_3db_beamwidth_deg", 65))**2,
                p.get("maximum_attenuation_db", 30)), p.get("maximum_attenuation_db", 30))
        panel = self._row.get("panel", {})
        rows, cols = [panel.get(k, self._dimension) for k in ("rows", "columns")]
        steering = self._row.get("steering", {"mode": self._steering})
        s = m.matrix([1, 0, 0])
        if steering["mode"] == "geometric":
            s = v
        elif steering["mode"] == "global-direction":
            t, f = [m.radians(steering[k]) for k in ("zenith_deg", "azimuth_deg")]
            s = self._local(m.matrix([m.sin(t)*m.cos(f), m.sin(t)*m.sin(f), m.cos(t)]))
        power = m.mpf(rows*cols)
        for count, delta, spacing in [(rows, v[2]-s[2], panel.get("vertical_spacing_wavelengths", .5)),
                                      (cols, v[1]-s[1], panel.get("horizontal_spacing_wavelengths", .5))]:
            x = m.pi * delta * spacing
            if abs(m.sin(x)) > m.mpf('1e-65'):
                power *= (m.sin(count*x)/(count*m.sin(x)))**2
        return {"element_gain_dbi": m.mpf(gain), "array_power_gain_linear": power,
                "total_gain_dbi": gain+10*m.log10(power)}


class Budget(Observation):
    def __init__(self, configuration, arithmetic):
        self._arithmetic = arithmetic
        self._configuration = configuration

    def observation(self):
        m = self._arithmetic
        c = self._configuration
        tx, rx = [m.matrix(e["position_m"]) for e in (c["gnb"], c["ue"])]
        vector = rx-tx
        distance = m.norm(vector)
        gnb = Endpoint(c["gnb"], vector/distance, 4, "geometric", m).observation()
        ue = Endpoint(c["ue"], -vector/distance, 1, "local-boresight", m).observation()
        with localcontext() as context:
            context.prec = 70
            x, y, z = [Decimal(str(v)) for v in vector]
            d2 = x*x+y*y+z*z
            f = Decimal(str(c["carrier_hz"]))
            b = Decimal(96)*(Decimal(str(rx[2]))-1)*f/Decimal(300000000)
            loss = Decimal(28)+20*(f/Decimal(10)**9).log10()+11*d2.log10()
            if (x*x+y*y).sqrt() > b:
                loss += 9*(d2/(b*b+z*z)).log10()
        radio = c.get("radio", {})
        pt = m.mpf(radio.get("total_conducted_power_dbm", 46))
        bandwidth = m.mpf(radio.get("channel_bandwidth_hz", 20000000))
        temperature = m.mpf(radio.get("source_temperature_k", 290))
        nf = m.mpf(radio.get("ue_noise_figure_db", 7))
        noise = m.mpf('1.380649e-23')*bandwidth*(temperature+290*(m.power(10,nf/10)-1))
        received = pt + gnb["total_gain_dbi"]+ue["total_gain_dbi"]-m.mpf(str(loss))
        ndb = 10*m.log10(noise)+30
        return {"path_loss_db": m.mpf(str(loss)), "gnb": gnb, "ue": ue,
                "received_signal_dbm": received, "received_signal_w": m.power(10,(received-30)/10),
                "noise_dbm": ndb, "noise_w": noise, "snr_db": received-ndb}


class Artifact:
    def __init__(self, target):
        self._target = target

    def write(self):
        arithmetic = mp.clone()
        arithmetic.dps = 70
        base = {"kind": "link.uma-los.evaluate", "schema_version": 1,
                "model": {"id": "uma-los-link-budget"}, "carrier_hz": 3500000000,
                "gnb": {"position_m": [0, 0, 25]}, "ue": {"position_m": [35, 0, 1.5]}}
        cases = []
        variants = [("reference", {})]
        variants += [("distance-"+str(d), {"/ue/position_m/0": d}) for d in [559.999, 560, 560.001, 1000]]
        variants += [(name, {"/radio": radio}) for name, radio in [
            ("power-plus3", {"total_conducted_power_dbm": 49}),
            ("double-bandwidth", {"channel_bandwidth_hz": 40000000}),
            ("double-temperature", {"source_temperature_k": 580}),
            ("ideal-receiver", {"ue_noise_figure_db": 0}),
            ("ideal-double-temperature", {"ue_noise_figure_db": 0, "source_temperature_k": 580}),
            ("nf10", {"ue_noise_figure_db": 10}),
            ("scs60", {"subcarrier_spacing_hz": 60000}),
            ("minimum-radio", {"total_conducted_power_dbm": -100, "channel_bandwidth_hz": 1000000,
                               "source_temperature_k": 1, "ue_noise_figure_db": 0}),
            ("maximum-radio", {"total_conducted_power_dbm": 100, "channel_bandwidth_hz": 400000000,
                               "source_temperature_k": 2000, "ue_noise_figure_db": 40})]]
        variants += [("single", {"/gnb/panel": {"rows": 1, "columns": 1,
                       "horizontal_spacing_wavelengths": .5, "vertical_spacing_wavelengths": .5}}),
                     ("off-steering", {"/gnb/steering": {"mode": "local-boresight"}}),
                     ("pattern", {"/gnb/orientation": {"bearing_deg": 32.5, "downtilt_deg": 0, "slant_deg": 0}}),
                     ("ue-facing", {"/ue/orientation": {"bearing_deg": 180, "downtilt_deg": 0, "slant_deg": 0}}),
                     ("ue-array", {"/ue/panel": {"rows": 2, "columns": 2,
                       "horizontal_spacing_wavelengths": .5, "vertical_spacing_wavelengths": .5}}),
                     ("translated", {"/gnb/position_m/0": 100, "/ue/position_m/0": 135})]
        for name, changes in variants:
            config = copy.deepcopy(base)
            for path, value in changes.items():
                target = config
                keys = path.strip('/').split('/')
                for key in keys[:-1]:
                    target = target[int(key)] if isinstance(target, list) else target[key]
                key = int(keys[-1]) if isinstance(target, list) else keys[-1]
                target[key] = value
            observed = Budget(config, arithmetic).observation()
            cases.append({"name": name, "configuration": config, "expected": observed})
        with open(self._target, 'w', encoding='utf-8') as output:
            json.dump({"precision_digits": 70, "cases": cases}, output,
                      default=lambda value: str(value), indent=2)
            output.write('\n')


if __name__ == '__main__':
    Artifact(sys.argv[1]).write()
