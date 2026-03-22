"""MediaPipe hand tracking with derived hand features.

Uses the new mediapipe.tasks.vision.HandLandmarker API (v0.10.14+).
"""

import os
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path

import mediapipe as mp
import numpy as np

# MediaPipe hand landmark indices
WRIST = 0
THUMB_CMC = 1
THUMB_MCP = 2
THUMB_IP = 3
THUMB_TIP = 4
INDEX_MCP = 5
INDEX_PIP = 6
INDEX_DIP = 7
INDEX_TIP = 8
MIDDLE_MCP = 9
MIDDLE_PIP = 10
MIDDLE_DIP = 11
MIDDLE_TIP = 12
RING_MCP = 13
RING_PIP = 14
RING_DIP = 15
RING_TIP = 16
PINKY_MCP = 17
PINKY_PIP = 18
PINKY_DIP = 19
PINKY_TIP = 20

# Finger landmark groups: (MCP, PIP, DIP, TIP)
FINGER_LANDMARKS = [
    (THUMB_MCP, THUMB_IP, THUMB_TIP, THUMB_TIP),
    (INDEX_MCP, INDEX_PIP, INDEX_DIP, INDEX_TIP),
    (MIDDLE_MCP, MIDDLE_PIP, MIDDLE_DIP, MIDDLE_TIP),
    (RING_MCP, RING_PIP, RING_DIP, RING_TIP),
    (PINKY_MCP, PINKY_PIP, PINKY_DIP, PINKY_TIP),
]

# Hand connections for drawing (matches old mp.solutions.hands.HAND_CONNECTIONS)
HAND_CONNECTIONS = [
    (0, 1), (1, 2), (2, 3), (3, 4),       # thumb
    (0, 5), (5, 6), (6, 7), (7, 8),       # index
    (0, 9), (9, 10), (10, 11), (11, 12),  # middle  (extra 0→9 for palm)
    (0, 13), (13, 14), (14, 15), (15, 16), # ring
    (0, 17), (17, 18), (18, 19), (19, 20), # pinky
    (5, 9), (9, 13), (13, 17),            # palm cross-connections
]

MODEL_URL = "https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task"
MODEL_DIR = Path(__file__).parent.parent.parent / "models"
MODEL_PATH = MODEL_DIR / "hand_landmarker.task"


def _ensure_model() -> str:
    """Download the hand landmarker model if not present."""
    if MODEL_PATH.exists():
        return str(MODEL_PATH)
    MODEL_DIR.mkdir(parents=True, exist_ok=True)
    print(f"Downloading hand landmarker model to {MODEL_PATH}...")
    urllib.request.urlretrieve(MODEL_URL, MODEL_PATH)
    print("Done.")
    return str(MODEL_PATH)


@dataclass
class Landmark:
    x: float
    y: float
    z: float

    def as_array(self) -> np.ndarray:
        return np.array([self.x, self.y, self.z])


@dataclass
class HandResult:
    landmarks: list[Landmark]
    handedness: str
    confidence: float

    palm_center: np.ndarray = field(default_factory=lambda: np.zeros(3))
    palm_normal: np.ndarray = field(default_factory=lambda: np.zeros(3))
    finger_curls: list[float] = field(default_factory=lambda: [0.0] * 5)
    hand_openness: float = 0.0
    thumb_index_distance: float = 0.0
    finger_spread: float = 0.0
    wrist_flexion: float = 0.0     # -1 (flexed down) to +1 (extended up)
    wrist_deviation: float = 0.0   # -1 (ulnar/pinky side) to +1 (radial/thumb side)
    hand_distance: float = 0.5     # 0 (far) to 1 (close), from landmark bbox scale


def _angle_between(v1: np.ndarray, v2: np.ndarray) -> float:
    n1 = np.linalg.norm(v1)
    n2 = np.linalg.norm(v2)
    if n1 < 1e-6 or n2 < 1e-6:
        return 0.0
    cos_angle = np.clip(np.dot(v1, v2) / (n1 * n2), -1.0, 1.0)
    angle = np.arccos(cos_angle)
    return float(angle / np.pi)


class HandTracker:
    """Wraps MediaPipe HandLandmarker (tasks API) with derived features."""

    def __init__(
        self,
        max_hands: int = 2,
        min_detection_confidence: float = 0.7,
        min_tracking_confidence: float = 0.5,
    ):
        model_path = _ensure_model()

        base_options = mp.tasks.BaseOptions(model_asset_path=model_path)
        options = mp.tasks.vision.HandLandmarkerOptions(
            base_options=base_options,
            running_mode=mp.tasks.vision.RunningMode.VIDEO,
            num_hands=max_hands,
            min_hand_detection_confidence=min_detection_confidence,
            min_tracking_confidence=min_tracking_confidence,
        )
        self._landmarker = mp.tasks.vision.HandLandmarker.create_from_options(options)
        self._frame_ts = 0

    def track(self, frame_rgb: np.ndarray) -> list[HandResult]:
        """Process an RGB frame and return hand results with derived features."""
        mp_image = mp.Image(image_format=mp.ImageFormat.SRGB, data=frame_rgb)
        self._frame_ts += 33  # ~30fps in ms
        result = self._landmarker.detect_for_video(mp_image, self._frame_ts)

        if not result.hand_landmarks:
            return []

        hand_results = []
        for i, hand_landmarks in enumerate(result.hand_landmarks):
            landmarks = [
                Landmark(lm.x, lm.y, lm.z) for lm in hand_landmarks
            ]

            handedness = "Right"
            confidence = 0.0
            if result.handedness and i < len(result.handedness):
                cat = result.handedness[i][0]
                handedness = cat.category_name
                confidence = cat.score

            hr = HandResult(
                landmarks=landmarks,
                handedness=handedness,
                confidence=confidence,
            )
            self._compute_features(hr)
            hand_results.append(hr)

        return hand_results

    def _compute_features(self, result: HandResult) -> None:
        lm = result.landmarks

        palm_indices = [WRIST, INDEX_MCP, MIDDLE_MCP, RING_MCP, PINKY_MCP]
        palm_points = np.array([lm[i].as_array() for i in palm_indices])
        result.palm_center = palm_points.mean(axis=0)

        v1 = lm[INDEX_MCP].as_array() - lm[WRIST].as_array()
        v2 = lm[PINKY_MCP].as_array() - lm[WRIST].as_array()
        normal = np.cross(v1, v2)
        norm = np.linalg.norm(normal)
        result.palm_normal = normal / norm if norm > 1e-6 else np.zeros(3)

        result.finger_curls = []
        for mcp, pip, dip, tip in FINGER_LANDMARKS:
            v_mcp_pip = lm[pip].as_array() - lm[mcp].as_array()
            v_pip_tip = lm[tip].as_array() - lm[dip].as_array()
            raw_curl = _angle_between(v_mcp_pip, v_pip_tip)
            # Remap: raw range is ~0.02 (extended) to ~0.45 (curled).
            # Normalize to 0..1 with clamp.
            curl = float(np.clip((raw_curl - 0.03) / 0.35, 0.0, 1.0))
            result.finger_curls.append(curl)

        result.hand_openness = sum(result.finger_curls) / len(result.finger_curls)

        thumb_tip = lm[THUMB_TIP].as_array()
        index_tip = lm[INDEX_TIP].as_array()
        result.thumb_index_distance = float(np.linalg.norm(thumb_tip - index_tip))

        pinky_tip = lm[PINKY_TIP].as_array()
        result.finger_spread = float(np.linalg.norm(index_tip - pinky_tip))

        # ── Wrist flexion (bending forward/backward) ─────────────
        # Compare fingertip average Y vs wrist Y.
        # Positive = wrist extended (fingers higher), negative = flexed (fingers lower).
        wrist_y = lm[WRIST].y
        tips_y = np.mean([lm[i].y for i in [INDEX_TIP, MIDDLE_TIP, RING_TIP, PINKY_TIP]])
        # In MediaPipe, Y increases downward, so tips below wrist = flexion
        raw_flex = (wrist_y - tips_y)  # positive = extension, negative = flexion
        result.wrist_flexion = float(np.clip(raw_flex * 5.0, -1.0, 1.0))

        # ── Wrist deviation (radial vs ulnar) ────────────────────
        # Compare the lateral angle: index MCP vs pinky MCP relative to wrist.
        # Radial deviation = tilting toward thumb side.
        wrist_pos = lm[WRIST].as_array()[:2]  # just x, y
        mid_mcp = lm[MIDDLE_MCP].as_array()[:2]
        forearm_dir = mid_mcp - wrist_pos
        forearm_len = np.linalg.norm(forearm_dir)
        if forearm_len > 1e-6:
            forearm_dir /= forearm_len
        # Perpendicular component: how much the hand deviates laterally
        idx_mcp = lm[INDEX_MCP].as_array()[:2]
        pnk_mcp = lm[PINKY_MCP].as_array()[:2]
        hand_lateral = idx_mcp - pnk_mcp
        lateral_len = np.linalg.norm(hand_lateral)
        if lateral_len > 1e-6:
            hand_lateral /= lateral_len
        # Cross product Z component gives signed deviation
        deviation = float(forearm_dir[0] * hand_lateral[1] - forearm_dir[1] * hand_lateral[0])
        result.wrist_deviation = float(np.clip(deviation * 3.0, -1.0, 1.0))

        # ── Hand distance from camera ────────────────────────────
        # Approximate from bounding box size of all landmarks.
        # Larger bbox = closer to camera.
        all_x = [l.x for l in lm]
        all_y = [l.y for l in lm]
        bbox_w = max(all_x) - min(all_x)
        bbox_h = max(all_y) - min(all_y)
        bbox_diag = float(np.sqrt(bbox_w**2 + bbox_h**2))
        # Typical range: ~0.1 (far) to ~0.5 (close). Normalize to 0..1.
        result.hand_distance = float(np.clip((bbox_diag - 0.08) / 0.4, 0.0, 1.0))

    def close(self) -> None:
        self._landmarker.close()

    def __enter__(self) -> "HandTracker":
        return self

    def __exit__(self, *args) -> None:
        self.close()
