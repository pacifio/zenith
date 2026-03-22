"""Webcam capture with threading for non-blocking frame access."""

import threading
import time

import cv2
import numpy as np


class WebcamCapture:
    """Threaded webcam capture for consistent frame delivery."""

    def __init__(
        self, device_id: int = 0, width: int = 640, height: int = 480, fps: int = 30
    ):
        self.device_id = device_id
        self.width = width
        self.height = height
        self.target_fps = fps

        self._cap = cv2.VideoCapture(device_id, cv2.CAP_AVFOUNDATION)
        if not self._cap.isOpened():
            # Fallback to default backend
            self._cap = cv2.VideoCapture(device_id)

        self._cap.set(cv2.CAP_PROP_FRAME_WIDTH, width)
        self._cap.set(cv2.CAP_PROP_FRAME_HEIGHT, height)
        self._cap.set(cv2.CAP_PROP_FPS, fps)

        self._frame: np.ndarray | None = None
        self._lock = threading.Lock()
        self._running = False
        self._thread: threading.Thread | None = None

        # FPS tracking
        self._frame_times: list[float] = []
        self._fps = 0.0

    @property
    def is_opened(self) -> bool:
        return self._cap.isOpened()

    @property
    def frame(self) -> np.ndarray | None:
        with self._lock:
            return self._frame.copy() if self._frame is not None else None

    @property
    def fps(self) -> float:
        return self._fps

    def start(self) -> "WebcamCapture":
        """Start the capture thread."""
        if self._running:
            return self
        self._running = True
        self._thread = threading.Thread(target=self._capture_loop, daemon=True)
        self._thread.start()
        return self

    def stop(self) -> None:
        """Stop the capture thread and release resources."""
        self._running = False
        if self._thread is not None:
            self._thread.join(timeout=2.0)
        self._cap.release()

    def _capture_loop(self) -> None:
        while self._running:
            ok, frame = self._cap.read()
            if not ok:
                continue

            # Mirror horizontally for natural interaction
            frame = cv2.flip(frame, 1)

            with self._lock:
                self._frame = frame

            # Track FPS
            now = time.monotonic()
            self._frame_times.append(now)
            # Keep last 30 frame timestamps
            if len(self._frame_times) > 30:
                self._frame_times = self._frame_times[-30:]
            if len(self._frame_times) >= 2:
                dt = self._frame_times[-1] - self._frame_times[0]
                if dt > 0:
                    self._fps = (len(self._frame_times) - 1) / dt

    def __enter__(self) -> "WebcamCapture":
        return self.start()

    def __exit__(self, *args) -> None:
        self.stop()
