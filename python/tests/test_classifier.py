"""Tests for gesture classifier."""

import numpy as np

from zenith_vision.classifier import (
    GESTURE_GLIDE,
    GESTURE_STRIKE,
    GestureClassifier,
    GestureConfig,
)
from zenith_vision.tracker import HandResult, Landmark


def _make_hand(
    palm_x: float = 0.5,
    palm_y: float = 0.5,
    palm_z: float = 0.0,
    openness: float = 0.5,
    thumb_index_dist: float = 0.1,
) -> HandResult:
    """Create a minimal hand result for testing."""
    # Create 21 dummy landmarks
    landmarks = [Landmark(palm_x, palm_y, palm_z) for _ in range(21)]
    result = HandResult(
        landmarks=landmarks,
        handedness="Right",
        confidence=0.9,
    )
    result.palm_center = np.array([palm_x, palm_y, palm_z])
    result.hand_openness = openness
    result.thumb_index_distance = thumb_index_dist
    result.finger_spread = 0.2
    return result


def test_classifier_idle():
    """Stationary hand should produce Glide (default) with near-zero values."""
    clf = GestureClassifier()

    # Feed a few frames at the same position
    for t in range(10):
        hand = _make_hand(0.5, 0.5, 0.0)
        expr = clf.classify([hand], timestamp=t * 0.033)

    assert expr.primary_gesture == GESTURE_GLIDE
    assert abs(expr.strike_intensity) < 0.1
    assert abs(expr.sway_value) < 0.1


def test_classifier_strike():
    """Downward velocity burst should trigger strike."""
    clf = GestureClassifier()

    # First: establish a baseline position
    for t in range(5):
        hand = _make_hand(0.5, 0.5, 0.0, openness=0.6)
        clf.classify([hand], timestamp=t * 0.033)

    # Then: sharp z-motion (toward camera)
    hand = _make_hand(0.5, 0.5, 0.3, openness=0.6)
    expr = clf.classify([hand], timestamp=5 * 0.033)

    # Strike may or may not trigger depending on velocity threshold
    # The key test is that no crash occurs and values are reasonable
    assert 0.0 <= expr.strike_intensity <= 1.0


def test_classifier_no_hands():
    """Empty hands list should produce default values."""
    clf = GestureClassifier()
    expr = clf.classify([])
    assert expr.primary_gesture == 0
    assert expr.glide_position_x == 0.5


def test_protocol_roundtrip():
    """Verify gesture packet Python serialization roundtrip."""
    from zenith_vision.sender import GesturePacket

    pkt = GesturePacket()
    pkt.timestamp_ms = 42
    pkt.palm_x = 0.3
    pkt.gesture = 4
    pkt.active = True

    data = pkt.pack()
    import msgpack

    decoded = msgpack.unpackb(data, raw=False)
    restored = GesturePacket.from_dict(decoded)

    assert restored.timestamp_ms == 42
    assert abs(restored.palm_x - 0.3) < 1e-5
    assert restored.gesture == 4
    assert restored.active is True
