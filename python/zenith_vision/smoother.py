"""Exponential moving average smoothing for hand landmarks."""

import numpy as np

from .tracker import Landmark


class LandmarkSmoother:
    """Per-landmark EMA smoother with hand loss detection."""

    def __init__(self, alpha: float = 0.4, loss_threshold: int = 5):
        self.alpha = alpha
        self.loss_threshold = loss_threshold
        self._state: list[np.ndarray] | None = None
        self._frames_lost = 0

    def smooth(self, landmarks: list[Landmark] | None) -> list[Landmark] | None:
        """Apply EMA smoothing to landmarks. Returns None if no hand detected."""
        if landmarks is None:
            self._frames_lost += 1
            if self._frames_lost > self.loss_threshold:
                self._state = None
            return None

        self._frames_lost = 0
        current = [lm.as_array() for lm in landmarks]

        if self._state is None:
            self._state = current
        else:
            self._state = [
                self.alpha * c + (1.0 - self.alpha) * s
                for c, s in zip(current, self._state)
            ]

        return [Landmark(s[0], s[1], s[2]) for s in self._state]

    def reset(self) -> None:
        self._state = None
        self._frames_lost = 0
