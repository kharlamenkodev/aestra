"""Generate the out-and-back template scenario (UE 100 m -> 300 m -> 100 m).

Offline generator for a reusable time-evolving template: the UE starts 100 m
from the gNodeB, moves away to 300 m, then returns to the start point at a
constant speed. Run it to (re)produce ``out-and-back.toml``:

    python3 generate.py

Tunable constants (top of file): start/far distance, speed, and subcarrier
spacing (the slot length follows the SCS).
"""
from pathlib import Path

START_M = 100.0    # UE start distance from the gNodeB, metres
FAR_M = 300.0      # farthest distance, metres
SPEED_M_S = 10.0   # constant speed, metres per second
SCS_HZ = 15000     # 15 kHz subcarrier spacing -> 1 ms slot

ROOT = Path(__file__).parent
TARGET = ROOT / "out-and-back.toml"


def slot_seconds() -> float:
    """Slot duration for the configured subcarrier spacing, seconds."""
    return 0.001 / (SCS_HZ / 15000)


def leg_ticks() -> int:
    """Slots spent covering one leg (start->far) at the configured speed."""
    return round((FAR_M - START_M) / (SPEED_M_S * slot_seconds()))


class Tick:
    """One slot-aligned tick of the out-and-back UE trajectory."""

    def __init__(self, index: int, leg_ticks: int):
        self._index = index
        self._leg_ticks = leg_ticks

    def x_m(self) -> float:
        """Distance from the gNodeB at this tick; exact 100/300/100 endpoints."""
        amplitude = FAR_M - START_M
        if self._index < self._leg_ticks:
            return START_M + amplitude * (self._index / (self._leg_ticks - 1))
        return FAR_M - amplitude * ((self._index - self._leg_ticks) / (self._leg_ticks - 1))

    def frame(self) -> dict:
        return {"ue": {"position_m": [self.x_m(), 0.0, 1.5],
                       "orientation": {"bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0}}}


class Scenario:
    """The out-and-back scenario document, emitted as taplo-canonical TOML."""

    def __init__(self, ticks: int):
        self._ticks = ticks

    def lines(self) -> list[str]:
        header = [
            "schema_version = 1", 'kind = "link.uma-los.timeline"',
            "carrier_hz = 3500000000", 'polarization = "matched-single"', "",
            "[model]", 'id = "uma-los-link-budget"', 'revision = "uma-los-timeline-v1"', "",
            "[radio]", f"subcarrier_spacing_hz = {SCS_HZ}", "channel_bandwidth_hz = 20000000",
            "total_conducted_power_dbm = 46", "source_temperature_k = 290",
            "ue_noise_figure_db = 7", "",
            "[nodes.gnb]", "position_m = [0, 0, 25]",
            "orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }",
            "[nodes.gnb.panel]", "rows = 4", "columns = 4",
            "horizontal_spacing_wavelengths = 0.5", "vertical_spacing_wavelengths = 0.5", "",
            "[nodes.ue]", "[nodes.ue.panel]", "rows = 1", "columns = 1",
            "horizontal_spacing_wavelengths = 0.5", "vertical_spacing_wavelengths = 0.5", "",
        ]
        legs = leg_ticks()
        for index in range(self._ticks):
            position = ", ".join(repr(c) for c in Tick(index, legs).frame()["ue"]["position_m"])
            header += ["[[ticks]]", "[ticks.ue]", f"position_m = [{position}]",
                       "orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }", ""]
        return header

    def write(self) -> None:
        TARGET.write_text("\n".join(self.lines()))
        print(f"{TARGET}: {self._ticks} ticks")


if __name__ == "__main__":
    Scenario(2 * leg_ticks()).write()
