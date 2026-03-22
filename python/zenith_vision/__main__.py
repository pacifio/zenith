"""Entry point: python -m zenith_vision

Opens webcam feed with MediaPipe hand tracking, sends gesture packets via UDP,
shows debug overlay. Press 'q' to quit, 'd' to toggle debug.
"""

import time

import cv2

from .capture import WebcamCapture
from .classifier import GestureClassifier
from .sender import GesturePacket, GestureSender
from .smoother import LandmarkSmoother
from .tracker import HandTracker
from .visualizer import DebugVisualizer


def main() -> None:
    capture = WebcamCapture()
    tracker = HandTracker()
    classifier = GestureClassifier()
    sender = GestureSender()
    smoother_primary = LandmarkSmoother(alpha=0.4)
    smoother_secondary = LandmarkSmoother(alpha=0.4)
    visualizer = DebugVisualizer()

    if not capture.is_opened:
        print("Error: cannot open webcam")
        return

    with capture, sender:
        print("Zenith vision — press 'q' to quit, 'd' to toggle debug")
        while True:
            frame = capture.frame
            if frame is None:
                continue

            # Track hands
            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            hands = tracker.track(rgb)
            now = time.monotonic()

            # Smooth landmarks
            if hands:
                primary = hands[0]
                smoothed = smoother_primary.smooth(primary.landmarks)
                if smoothed:
                    primary.landmarks = smoothed
                    tracker._compute_features(primary)

                if len(hands) > 1:
                    secondary = hands[1]
                    smoothed = smoother_secondary.smooth(secondary.landmarks)
                    if smoothed:
                        secondary.landmarks = smoothed
                        tracker._compute_features(secondary)
            else:
                smoother_primary.smooth(None)
                smoother_secondary.smooth(None)

            # Classify gestures
            expr = classifier.classify(hands, timestamp=now)

            # Send gesture packet
            for i, hand in enumerate(hands[:2]):
                pkt = GesturePacket()
                pkt.timestamp_ms = int(now * 1000)
                pkt.hand_id = i
                pkt.palm_x = float(hand.palm_center[0])
                pkt.palm_y = float(hand.palm_center[1])
                pkt.palm_z = float(hand.palm_center[2])
                pkt.velocity_x = expr.sway_value if i == 0 else 0.0
                pkt.velocity_y = 0.0
                pkt.velocity_z = expr.strike_intensity if i == 0 else 0.0
                pkt.hand_openness = hand.hand_openness
                pkt.thumb_index_dist = hand.thumb_index_distance
                pkt.finger_spread = hand.finger_spread
                pkt.wrist_flexion = hand.wrist_flexion
                pkt.wrist_deviation = hand.wrist_deviation
                pkt.hand_distance = hand.hand_distance
                pkt.finger_index = hand.finger_curls[1]
                pkt.finger_middle = hand.finger_curls[2]
                pkt.finger_ring = hand.finger_curls[3]
                pkt.finger_pinky = hand.finger_curls[4]
                pkt.gesture = expr.primary_gesture
                pkt.active = True
                sender.send(pkt)

            # Send inactive packet if no hands detected
            if not hands:
                pkt = GesturePacket()
                pkt.timestamp_ms = int(now * 1000)
                pkt.active = False
                sender.send(pkt)

            # Update visualizer (continuous mapping: Y→degree, X→octave)
            if hands:
                # Rescale from typical range to 0..1
                px = max(0.0, min(1.0, (hands[0].palm_center[0] - 0.15) / 0.70))
                py = max(0.0, min(1.0, (hands[0].palm_center[1] - 0.10) / 0.80))
                # Y inverted: 7 scale degrees, X: 5 octaves
                degree = int((1.0 - py) * 6.999)
                octave = int(px * 4.999)
                visualizer.set_active_cell(degree, octave)

            frame = visualizer.draw(frame, hands, fps=capture.fps)

            cv2.imshow("Zenith", frame)

            key = cv2.waitKey(1) & 0xFF
            if key == ord("q"):
                break
            elif key == ord("d"):
                visualizer.enabled = not visualizer.enabled

    tracker.close()
    cv2.destroyAllWindows()


if __name__ == "__main__":
    main()
