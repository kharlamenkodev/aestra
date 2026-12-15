"""Generate the boresight-crossing template scenario (UE crosses perpendicular).

Offline generator: the gNodeB radiates along +x, and the UE moves along the
perpendicular y-axis at fixed x, passing directly in front of the gNodeB. The
distance and off-boresight angle are both symmetric about the crossing, so SNR
against the lateral position is a parabola peaked at y = 0. Run it to
(re)produce ``boresight-crossing.toml``:

    python3 generate.py

Tunable constants (top of file): fixed along-boresight distance, lateral start
and end, speed, and subcarrier spacing (the slot length follows the SCS).
"""
from pathlib import Path

X_M = 100.0         # UE fixed distance along the boresight (+x), metres
Y_START_M = -150.0  # UE start lateral position (perpendicular to boresight), metres
Y_END_M = 150.0     # UE end lateral position, metres
SPEED_M_S = 10.0    # constant speed, metres per second
SCS_HZ = 15000      # 15 kHz subcarrier spacing -> 1 ms slot

ROOT = Path(__file__).parent
TARGET = ROOT / "boresight-crossing.toml"


def slot_seconds() -> float:
    """Slot duration for the configured subcarrier spacing, seconds."""
    return 0.001 / (SCS_HZ / 15000)


def ticks() -> int:
    """Slots covering the lateral traverse at the configured speed."""
    return round((Y_END_M - Y_START_M) / (SPEED_M_S * slot_seconds()))


class Tick:
    """One slot-aligned tick of the perpendicular UE traverse."""

    def __init__(self, index: int, total: int):
        self._index = index
        self._total = total

    def y_m(self) -> float:
        """Lateral position at this tick; exact start/end endpoints."""
        return Y_START_M + (Y_END_M - Y_START_M) * (self._index / (self._total - 1))

    def frame(self) -> dict:
        identity = {"bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0}
        return {"gnb": {"position_m": [0, 0, 25], "orientation": dict(identity)},
                "ue": {"position_m": [X_M, self.y_m(), 1.5], "orientation": dict(identity)}}


class Scenario:
    """The boresight-crossing scenario document, emitted as taplo-canonical TOML."""

    def __init__(self, total: int):
        self._total = total

    def lines(self) -> list[str]:
        header = [
            "schema_version = 3", 'kind = "link.uma-los.timeline"',
            "carrier_hz = 3500000000", 'polarization = "matched-single"', "",
            "[model]", 'id = "uma-los-link-budget"', 'revision = "uma-los-timeline-v4"', "",
            "[radio]", f"subcarrier_spacing_hz = {SCS_HZ}", "channel_bandwidth_hz = 20000000",
            "source_temperature_k = 290", "",
            "[radio.downlink]", "tx_power_dbm = 46", "rx_noise_figure_db = 7", "",
            "[radio.uplink]", "tx_power_dbm = 23", "rx_noise_figure_db = 5", "",
            "# The reference trajectory's link-budget SNR lies above the generated BLER",
            "# grid (-10..30 dB), where every lookup is rejected; the load stays below",
            "# the one-block-per-slot capacity, so this scenario offers no whole",
            "# transport blocks and fabricates no out-of-grid verdict.",
            "[phy.downlink]", 'channel = "pdsch"', "mcs = 3", "tbs_bits = 1024", "seed = 42",
            "bitrate_bps = 1000000", "",
            "[phy.uplink]", 'channel = "pusch"', "mcs = 3", "tbs_bits = 1024", "seed = 42",
            "bitrate_bps = 1000000", "",
            "[nodes.gnb]", "[nodes.gnb.panel]", "rows = 4", "columns = 4",
            "horizontal_spacing_wavelengths = 0.5", "vertical_spacing_wavelengths = 0.5", "",
            "[nodes.ue]", "[nodes.ue.panel]", "rows = 1", "columns = 1",
            "horizontal_spacing_wavelengths = 0.5", "vertical_spacing_wavelengths = 0.5", "",
        ]
        for index in range(self._total):
            frame = Tick(index, self._total).frame()
            for node in ["gnb", "ue"]:
                position = ", ".join(repr(c) for c in frame[node]["position_m"])
                header += ["[[ticks]]" if node == "gnb" else "", f"[ticks.{node}]",
                           f"position_m = [{position}]",
                           "orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }"]
            header.append("")
        return header

    def write(self) -> None:
        TARGET.write_text("\n".join(self.lines()))
        print(f"{TARGET}: {self._total} ticks")


if __name__ == "__main__":
    Scenario(ticks()).write()
