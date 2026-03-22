"""Hand calibration for normalizing palm position to grid coordinates."""

import json
from dataclasses import dataclass
from pathlib import Path

import numpy as np


@dataclass
class CalibrationData:
    palm_scale: float = 1.0
    x_min: float = 0.1
    x_max: float = 0.9
    y_min: float = 0.1
    y_max: float = 0.9

    def normalize(self, palm_x: float, palm_y: float) -> tuple[float, float]:
        """Normalize raw palm position to 0..1 grid coordinates."""
        nx = (palm_x - self.x_min) / max(self.x_max - self.x_min, 0.01)
        ny = (palm_y - self.y_min) / max(self.y_max - self.y_min, 0.01)
        return (
            float(np.clip(nx, 0.0, 1.0)),
            float(np.clip(ny, 0.0, 1.0)),
        )

    def save(self, path: Path) -> None:
        data = {
            "palm_scale": self.palm_scale,
            "x_min": self.x_min,
            "x_max": self.x_max,
            "y_min": self.y_min,
            "y_max": self.y_max,
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data, indent=2))

    @classmethod
    def load(cls, path: Path) -> "CalibrationData":
        if not path.exists():
            return cls()
        data = json.loads(path.read_text())
        return cls(**data)


class HandCalibrator:
    """Interactive calibration for hand tracking grid bounds."""

    def __init__(self):
        self.data = CalibrationData()
        self._collecting = False
        self._positions: list[tuple[float, float]] = []

    def start_calibration(self) -> None:
        self._collecting = True
        self._positions = []

    def add_sample(self, palm_x: float, palm_y: float) -> None:
        if self._collecting:
            self._positions.append((palm_x, palm_y))

    def finish_calibration(self) -> CalibrationData:
        self._collecting = False
        if len(self._positions) < 10:
            return self.data

        xs = [p[0] for p in self._positions]
        ys = [p[1] for p in self._positions]

        # Use 5th and 95th percentile for robust bounds
        self.data.x_min = float(np.percentile(xs, 5))
        self.data.x_max = float(np.percentile(xs, 95))
        self.data.y_min = float(np.percentile(ys, 5))
        self.data.y_max = float(np.percentile(ys, 95))

        return self.data
