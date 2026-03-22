"""UDP packet sender for gesture data to the Rust audio engine."""

import socket
import time

import msgpack


class GesturePacket:
    """Gesture data packet matching the Rust GesturePacket struct."""

    __slots__ = (
        "timestamp_ms",
        "hand_id",
        "palm_x",
        "palm_y",
        "palm_z",
        "velocity_x",
        "velocity_y",
        "velocity_z",
        "hand_openness",
        "thumb_index_dist",
        "finger_spread",
        "wrist_flexion",
        "wrist_deviation",
        "hand_distance",
        "finger_index",
        "finger_middle",
        "finger_ring",
        "finger_pinky",
        "gesture",
        "active",
    )

    def __init__(self) -> None:
        self.timestamp_ms: int = 0
        self.hand_id: int = 0
        self.palm_x: float = 0.5
        self.palm_y: float = 0.5
        self.palm_z: float = 0.0
        self.velocity_x: float = 0.0
        self.velocity_y: float = 0.0
        self.velocity_z: float = 0.0
        self.hand_openness: float = 0.0
        self.thumb_index_dist: float = 0.0
        self.finger_spread: float = 0.0
        self.wrist_flexion: float = 0.0
        self.wrist_deviation: float = 0.0
        self.hand_distance: float = 0.5
        self.finger_index: float = 0.0
        self.finger_middle: float = 0.0
        self.finger_ring: float = 0.0
        self.finger_pinky: float = 0.0
        self.gesture: int = 0  # GestureType enum
        self.active: bool = True

    def to_dict(self) -> dict:
        return {k: getattr(self, k) for k in self.__slots__}

    def pack(self) -> bytes:
        return msgpack.packb(self.to_dict(), use_bin_type=True)

    @classmethod
    def from_dict(cls, d: dict) -> "GesturePacket":
        pkt = cls()
        for key in cls.__slots__:
            if key in d:
                setattr(pkt, key, d[key])
        return pkt


class GestureSender:
    """Fire-and-forget UDP sender for gesture packets."""

    def __init__(self, host: str = "127.0.0.1", port: int = 9000):
        self.host = host
        self.port = port
        self._sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self._sock.setblocking(False)

    def send(self, packet: GesturePacket) -> None:
        """Send a gesture packet. Silently drops on failure."""
        try:
            data = packet.pack()
            self._sock.sendto(data, (self.host, self.port))
        except (OSError, socket.error):
            pass  # Fire and forget

    def close(self) -> None:
        self._sock.close()

    def __enter__(self) -> "GestureSender":
        return self

    def __exit__(self, *args) -> None:
        self.close()
