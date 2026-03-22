"""Gesture classifier: derives six expression dimensions from hand features.

Expression dimensions:
  1. STRIKE — velocity-sensitive downward hit
  2. SWAY   — horizontal phrasing (velocity)
  3. PULSE  — vertical rhythmic modulation
  4. GLIDE  — smooth horizontal position
  5. PRESS  — proximity/pinch intensity
  6. SCULPT — two-hand shaping
"""

import time
from collections import deque
from dataclasses import dataclass, field

import numpy as np

from .tracker import HandResult

# Gesture type enum (matches Rust)
GESTURE_NONE = 0
GESTURE_STRIKE = 1
GESTURE_SWAY = 2
GESTURE_PULSE = 3
GESTURE_GLIDE = 4
GESTURE_PRESS = 5
GESTURE_SCULPT = 6


@dataclass
class GestureConfig:
    """Configurable thresholds for gesture detection."""

    strike_velocity_threshold: float = 0.15
    strike_min_hand_closure: float = 0.3
    sway_velocity_threshold: float = 0.05
    pulse_min_frequency: float = 2.0  # Hz
    pulse_max_frequency: float = 8.0  # Hz
    press_pinch_threshold: float = 0.1
    press_closeness_threshold: float = 0.7
    sculpt_min_hand_distance: float = 0.1
    sculpt_max_hand_distance: float = 0.8
    smoothing_alpha: float = 0.4
    max_strike_velocity: float = 0.5


@dataclass
class ExpressionValues:
    """Current expression state for one hand."""

    strike_intensity: float = 0.0
    sway_value: float = 0.0
    pulse_rate: float = 0.0
    glide_position_x: float = 0.5
    glide_position_y: float = 0.5
    press_value: float = 0.0
    sculpt_spread: float = 0.0
    sculpt_avg_y: float = 0.5
    sculpt_relative_y: float = 0.0
    primary_gesture: int = GESTURE_NONE


@dataclass
class _VelocityTracker:
    """Circular buffer of positions + timestamps for velocity computation."""

    positions: deque = field(default_factory=lambda: deque(maxlen=5))
    timestamps: deque = field(default_factory=lambda: deque(maxlen=5))

    def add(self, pos: np.ndarray, t: float) -> None:
        self.positions.append(pos.copy())
        self.timestamps.append(t)

    def velocity(self, n: int = 3) -> np.ndarray:
        """Compute velocity using n-frame window. Returns (vx, vy, vz)."""
        if len(self.positions) < n + 1:
            return np.zeros(3)
        dt = self.timestamps[-1] - self.timestamps[-(n + 1)]
        if dt < 1e-6:
            return np.zeros(3)
        dp = self.positions[-1] - self.positions[-(n + 1)]
        return dp / dt

    def instantaneous_velocity(self) -> np.ndarray:
        """Single-frame velocity for strike detection."""
        return self.velocity(n=1)

    def has_glitch(self) -> bool:
        """Detect tracking glitch (position jump > 0.3 in one frame)."""
        if len(self.positions) < 2:
            return False
        dp = np.linalg.norm(self.positions[-1] - self.positions[-2])
        return dp > 0.3


class GestureClassifier:
    """Classifies hand landmarks into six expression dimensions."""

    def __init__(self, config: GestureConfig | None = None):
        self.config = config or GestureConfig()
        self._vel_trackers: dict[int, _VelocityTracker] = {}
        self._strike_decay: dict[int, float] = {}
        self._strike_last_time: dict[int, float] = {}
        self._pulse_zero_crossings: deque = deque(maxlen=30)
        self._last_vy_sign: int = 0
        self._smoothed_sway: float = 0.0

    def classify(
        self,
        hands: list[HandResult],
        timestamp: float | None = None,
    ) -> ExpressionValues:
        """Classify gesture from hand results. Returns expression values."""
        if timestamp is None:
            timestamp = time.monotonic()

        expr = ExpressionValues()

        if not hands:
            return expr

        primary = hands[0]
        hand_id = 0 if primary.handedness == "Right" else 1

        # Update velocity tracker
        if hand_id not in self._vel_trackers:
            self._vel_trackers[hand_id] = _VelocityTracker()
        vt = self._vel_trackers[hand_id]

        # Check for tracking glitch
        vt.add(primary.palm_center, timestamp)
        if vt.has_glitch():
            return expr

        vel = vt.velocity(n=3)
        vel_instant = vt.instantaneous_velocity()

        # ── STRIKE ──────────────────────────────────────────────
        # Triggered on sharp downward motion (velocity_z > threshold)
        vz = vel_instant[2]  # z velocity (toward camera)
        if (
            vz > self.config.strike_velocity_threshold
            and primary.hand_openness > self.config.strike_min_hand_closure
        ):
            intensity = float(
                np.clip(vz / self.config.max_strike_velocity, 0.0, 1.0)
            )
            expr.strike_intensity = intensity
            self._strike_decay[hand_id] = intensity
            self._strike_last_time[hand_id] = timestamp
        elif hand_id in self._strike_decay:
            # Decay over 100ms
            elapsed = timestamp - self._strike_last_time.get(hand_id, 0)
            decay = max(0.0, self._strike_decay[hand_id] - elapsed * 10.0)
            expr.strike_intensity = decay
            self._strike_decay[hand_id] = decay

        # ── SWAY ────────────────────────────────────────────────
        # Horizontal velocity, smoothed with EMA
        raw_sway = float(np.clip(vel[0] * 2.0, -1.0, 1.0))
        alpha = self.config.smoothing_alpha
        self._smoothed_sway = alpha * raw_sway + (1.0 - alpha) * self._smoothed_sway
        expr.sway_value = self._smoothed_sway

        # ── PULSE ───────────────────────────────────────────────
        # Detect rhythmic vertical motion via zero crossings
        vy = vel[1]
        vy_sign = 1 if vy > 0.02 else (-1 if vy < -0.02 else 0)
        if vy_sign != 0 and vy_sign != self._last_vy_sign:
            self._pulse_zero_crossings.append(timestamp)
            self._last_vy_sign = vy_sign

        # Compute pulse rate from zero crossings
        if len(self._pulse_zero_crossings) >= 4:
            dt = self._pulse_zero_crossings[-1] - self._pulse_zero_crossings[0]
            if dt > 0:
                freq = (len(self._pulse_zero_crossings) - 1) / (2.0 * dt)  # Hz
                if self.config.pulse_min_frequency <= freq <= self.config.pulse_max_frequency:
                    expr.pulse_rate = float(freq)

        # ── GLIDE ───────────────────────────────────────────────
        # Smooth position (always computed)
        expr.glide_position_x = float(primary.palm_center[0])
        expr.glide_position_y = float(primary.palm_center[1])

        # ── PRESS ───────────────────────────────────────────────
        # Combined pinch + proximity
        palm_z_norm = float(np.clip(primary.palm_center[2] + 0.5, 0.0, 1.0))
        pinch_norm = float(
            np.clip(1.0 - primary.thumb_index_distance / 0.15, 0.0, 1.0)
        )
        expr.press_value = 0.6 * (1.0 - palm_z_norm) + 0.4 * pinch_norm

        # ── SCULPT ──────────────────────────────────────────────
        if len(hands) >= 2:
            secondary = hands[1]
            dist = float(
                np.linalg.norm(primary.palm_center - secondary.palm_center)
            )
            spread_range = (
                self.config.sculpt_max_hand_distance
                - self.config.sculpt_min_hand_distance
            )
            expr.sculpt_spread = float(
                np.clip(
                    (dist - self.config.sculpt_min_hand_distance) / max(spread_range, 0.01),
                    0.0,
                    1.0,
                )
            )
            expr.sculpt_avg_y = float(
                (primary.palm_center[1] + secondary.palm_center[1]) / 2.0
            )
            expr.sculpt_relative_y = float(
                primary.palm_center[1] - secondary.palm_center[1]
            )

        # ── Primary gesture selection ───────────────────────────
        cfg = self.config
        if expr.strike_intensity > 0.3:
            expr.primary_gesture = GESTURE_STRIKE
        elif len(hands) >= 2 and expr.sculpt_spread > 0.1:
            expr.primary_gesture = GESTURE_SCULPT
        elif pinch_norm > 0.5 or palm_z_norm > cfg.press_closeness_threshold:
            expr.primary_gesture = GESTURE_PRESS
        elif expr.pulse_rate > 0:
            expr.primary_gesture = GESTURE_PULSE
        elif abs(self._smoothed_sway) > cfg.sway_velocity_threshold:
            expr.primary_gesture = GESTURE_SWAY
        else:
            expr.primary_gesture = GESTURE_GLIDE

        return expr
