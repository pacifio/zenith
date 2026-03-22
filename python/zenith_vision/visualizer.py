"""Debug visualizer for hand tracking overlay."""

import cv2
import numpy as np

from .tracker import HAND_CONNECTIONS, HandResult


class DebugVisualizer:
    """OpenCV overlay for development/debugging."""

    def __init__(self, grid_rows: int = 3, grid_cols: int = 4):
        self.grid_rows = grid_rows
        self.grid_cols = grid_cols
        self.enabled = True
        self._active_cell: tuple[int, int] | None = None

    def set_active_cell(self, row: int, col: int) -> None:
        self._active_cell = (row, col)

    def draw(
        self,
        frame: np.ndarray,
        hands: list[HandResult],
        fps: float = 0.0,
    ) -> np.ndarray:
        if not self.enabled:
            return frame

        h, w = frame.shape[:2]

        # Grid lines
        for i in range(1, self.grid_cols):
            x = int(w * i / self.grid_cols)
            cv2.line(frame, (x, 0), (x, h), (100, 100, 100), 1)
        for i in range(1, self.grid_rows):
            y = int(h * i / self.grid_rows)
            cv2.line(frame, (0, y), (w, y), (100, 100, 100), 1)

        # Active cell highlight
        if self._active_cell is not None:
            row, col = self._active_cell
            x1 = int(w * col / self.grid_cols)
            y1 = int(h * row / self.grid_rows)
            x2 = int(w * (col + 1) / self.grid_cols)
            y2 = int(h * (row + 1) / self.grid_rows)
            overlay = frame.copy()
            cv2.rectangle(overlay, (x1, y1), (x2, y2), (0, 255, 0), -1)
            cv2.addWeighted(overlay, 0.2, frame, 0.8, 0, frame)

        # Hand features
        for hand in hands:
            # Palm center
            cx = int(hand.palm_center[0] * w)
            cy = int(hand.palm_center[1] * h)
            cv2.circle(frame, (cx, cy), 12, (0, 255, 0), -1)

            # Skeleton
            for c0, c1 in HAND_CONNECTIONS:
                lm0 = hand.landmarks[c0]
                lm1 = hand.landmarks[c1]
                p0 = (int(lm0.x * w), int(lm0.y * h))
                p1 = (int(lm1.x * w), int(lm1.y * h))
                cv2.line(frame, p0, p1, (200, 200, 200), 1)

            for lm in hand.landmarks:
                px = int(lm.x * w)
                py = int(lm.y * h)
                cv2.circle(frame, (px, py), 3, (255, 100, 100), -1)

            # Info text
            info = (
                f"Palm: ({hand.palm_center[0]:.2f}, {hand.palm_center[1]:.2f}) "
                f"Open: {hand.hand_openness:.2f} "
                f"Pinch: {hand.thumb_index_distance:.2f} "
                f"[{hand.handedness}]"
            )
            cv2.putText(
                frame, info, (10, h - 10),
                cv2.FONT_HERSHEY_SIMPLEX, 0.4, (0, 255, 255), 1,
            )

        # FPS
        cv2.putText(
            frame, f"FPS: {fps:.1f}", (10, 20),
            cv2.FONT_HERSHEY_SIMPLEX, 0.5, (0, 255, 0), 1,
        )

        return frame
