"""Offline independent decimal derivation and pinned Sionna observations."""
import json
import sys
from decimal import Decimal, localcontext


class Reference:
    def __init__(self, distance, frequency, height):
        self._distance = distance
        self._frequency = frequency
        self._height = height

    def observation(self, speed):
        with localcontext() as context:
            context.prec = 70
            d, f, h = map(Decimal, (self._distance, self._frequency, self._height))
            delta = Decimal(25) - h
            squared = d * d + delta * delta
            breakpoint = Decimal(96) * (h - 1) * f / Decimal(speed)
            common = Decimal(28) + Decimal(20) * (f / Decimal(10) ** 9).log10()
            loss = common + Decimal(11) * squared.log10()
            if d > breakpoint:
                loss = common + Decimal(20) * squared.log10() - Decimal(9) * (
                    breakpoint * breakpoint + delta * delta
                ).log10()
            return {"distance_m": float(d), "carrier_hz": float(f), "ut_height_m": float(h),
                    "spatial_m": float(squared.sqrt()), "breakpoint_m": float(breakpoint),
                    "attenuation_db": float(loss), "decimal_db": str(loss)}


class SionnaReference:
    def __init__(self, records):
        self._records = records

    def observations(self, spatial=False):
        import tensorflow as tf
        from sionna.phy.channel.tr38901 import PanelArray
        from sionna.phy.channel.tr38901.uma_scenario import UMaScenario
        class SpatialUmaScenario(UMaScenario):
            @property
            def distance_3d(self):
                return tf.linalg.norm(self.ut_loc[:, None, :, :] - self.bs_virtual_loc, axis=-1)

        observations = []
        for row in self._records:
            frequency = row["carrier_hz"]
            panel = PanelArray(1, 1, "single", "V", "38.901", frequency, precision="double")
            scenario_type = SpatialUmaScenario if spatial else UMaScenario
            scenario = scenario_type(frequency, "low", panel, panel, "downlink",
                                   enable_shadow_fading=False, precision="double")
            zero = tf.zeros([1, 1, 3], tf.float64)
            scenario.set_topology(
                ut_loc=tf.constant([[[row["distance_m"], 0, row["ut_height_m"]]]], tf.float64),
                bs_loc=tf.constant([[[0, 0, 25]]], tf.float64), ut_orientations=zero,
                bs_orientations=zero, ut_velocities=zero,
                in_state=tf.constant([[False]]), los=True)
            observations.append(float(scenario.basic_pathloss.numpy()[0, 0, 0]))
        return observations


class Artifact:
    def __init__(self, target):
        self._target = target

    def write(self):
        inputs = [(d, "3500000000", "1.5") for d in
                  ["10", "35", "100", "559.999", "560", "560.001", "1000", "5000"]]
        inputs += [("10", "500000001", "1.5"), ("5000", "99999999999", "1.5"),
                   ("1000", "3500000000", "12.999"), ("100", "1000000000", "2.5")]
        primary = [Reference(*row).observation("300000000") for row in inputs]
        si = [Reference(*row).observation("299792458") for row in inputs]
        sionna = SionnaReference(primary).observations()
        with open(self._target, "w", encoding="utf-8") as target:
            json.dump({"precision_digits": 70, "primary": primary, "exact_si": si,
                       "sionna_1_2_1": sionna,
                       "sionna_spatial_adapter": SionnaReference(primary).observations(True)}, target, indent=2)
            target.write("\n")


if __name__ == "__main__":
    Artifact(sys.argv[1]).write()
