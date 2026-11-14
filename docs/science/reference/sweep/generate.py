"""Optional offline Sionna 1.2.1 adapter; never imported by the Rust runtime/tests."""
import hashlib
import importlib.metadata
import inspect
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np
import tensorflow as tf
from sionna.phy.channel.tr38901 import PanelArray
from sionna.phy.channel.tr38901.channel_coefficients import ChannelCoefficientsGenerator


class ReferenceCase:
    def __init__(self, definition):
        self.definition = definition

    def observations(self):
        case = self.definition
        panels = [PanelArray(num_rows_per_panel=r, num_cols_per_panel=c,
                  polarization="single", polarization_type="V", antenna_pattern="38.901",
                  carrier_frequency=599584916.0, element_vertical_spacing=0.5,
                  element_horizontal_spacing=0.5, precision="double") for r, c in case["dimensions"]]
        generator = ChannelCoefficientsGenerator(599584916.0, *panels, False, precision="double")
        topology = SimpleNamespace(tx_orientations=tf.constant(np.deg2rad([case["rotations"][0]]).reshape(1, 1, 3)),
                                   rx_orientations=tf.constant(np.deg2rad([case["rotations"][1]]).reshape(1, 1, 3)))
        rows = []
        for theta, phi in case["directions_deg"]:
            rays = [(theta, phi), (180-theta, phi-180 if phi >= 0 else phi+180)]
            elements = []
            factors = []
            phasors = []
            for endpoint, (t, p) in enumerate(rays):
                rotation = tf.constant(np.deg2rad(case["rotations"][endpoint]))
                lt, lp = generator._gcs_to_lcs(rotation, tf.constant(np.deg2rad(t)), tf.constant(np.deg2rad(p)))
                lt, lp = float(lt.numpy()), float(lp.numpy())
                # Sionna leaves pole azimuth undefined. Apply the documented canonical meridian.
                if t in (0, 180) and case["rotations"][endpoint] == [0, 0, 0]:
                    lp = 0.0
                fields = panels[endpoint].ant_pol1.field(tf.constant(lt, tf.float64), tf.constant(lp, tf.float64))
                gain = 10*np.log10(sum(float(f.numpy())**2 for f in fields))
                elements.append([np.rad2deg(lt), (np.rad2deg(lp)+180)%360-180, gain])
                # Execute Sionna's rotated element positions and unit sphere vectors.
                positions = (generator._step_11_get_tx_antenna_positions(topology) if endpoint == 0
                             else generator._step_11_get_rx_antenna_positions(topology)).numpy().reshape(-1, 3)
                vector = generator._unit_sphere_vector(tf.constant(np.deg2rad(t)), tf.constant(np.deg2rad(p))).numpy().reshape(3)
                # Ordering adapter only; spatial phasors below also come from Sionna's step 11.
                r, c = case["dimensions"][endpoint]
                order = [(r-1-i)+j*r for i in range(r) for j in range(c)]
                positions = positions[order]
                mode = case["steering"][endpoint]
                if mode == "geometric":
                    aim = vector
                elif mode == "local-boresight":
                    aim = generator._rot_pos(tf.constant(np.deg2rad(case["rotations"][endpoint])), tf.constant([[1.0], [0.0], [0.0]], tf.float64)).numpy().reshape(3)
                else:
                    aim = generator._unit_sphere_vector(tf.constant(np.deg2rad(mode[0])), tf.constant(np.deg2rad(mode[1]))).numpy().reshape(3)
                # Unit-norm beam contraction of independently generated positions; no Rust code/equations imported.
                response = np.exp(2j*np.pi*(positions @ vector)/0.5)
                weights = np.exp(-2j*np.pi*(positions @ aim)/0.5)/np.sqrt(r*c)
                factor = response @ weights
                factors.append([float(factor.real), float(factor.imag)])
            tensors = [tf.constant(np.full((1,1,1,1,1), np.deg2rad(v))) for v in [rays[1][1], rays[0][1], rays[1][0], rays[0][0]]]
            spatial = generator._step_11_array_offsets(topology, *tensors).numpy().reshape(np.prod(case["dimensions"][1]), np.prod(case["dimensions"][0]))
            orders = [[(r-1-i)+j*r for i in range(r) for j in range(c)] for r,c in case["dimensions"]]
            spatial = spatial[np.ix_(orders[1], orders[0])]
            phasors = [[[float(z.real), float(z.imag)] for z in row] for row in spatial]
            rows.append({"direction_deg":[theta,phi], "elements":elements, "factors":factors, "spatial_phasors":phasors})
        return {"definition":case, "rows":rows}


class ReferenceArtifact:
    def __init__(self, definitions, destination):
        self.definitions = definitions
        self.destination = destination

    def write(self):
        module = sys.modules[ChannelCoefficientsGenerator.__module__]
        antenna_module = sys.modules[PanelArray.__module__]
        versions = {name: importlib.metadata.version(name) for name in ["sionna", "tensorflow", "numpy"]}
        hashes = {Path(inspect.getfile(m)).name: hashlib.sha256(Path(inspect.getfile(m)).read_bytes()).hexdigest() for m in [module, antenna_module]}
        artifact = {"tool_versions":versions, "source_sha256":hashes,
                    "cases":[ReferenceCase(case).observations() for case in self.definitions]}
        self.destination.write_text(json.dumps(artifact, indent=2, allow_nan=False)+"\n")


if __name__ == "__main__":
    ReferenceArtifact(json.loads(Path(sys.argv[1]).read_text()), Path(sys.argv[2])).write()
