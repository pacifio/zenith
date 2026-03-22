#!/usr/bin/env python3
"""Record gesture data from the vision process for replay/testing.

Usage: python scripts/record_session.py [output.msgpack]
"""

import socket
import sys
import time

import msgpack


def main():
    output_path = sys.argv[1] if len(sys.argv) > 1 else "recorded_gestures.msgpack"
    port = 9000

    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind(("127.0.0.1", port))
    sock.settimeout(1.0)

    packets = []
    start_time = time.monotonic()

    print(f"Recording gesture data on port {port}... Press Ctrl+C to stop.")

    try:
        while True:
            try:
                data, _ = sock.recvfrom(256)
                pkt = msgpack.unpackb(data, raw=False)
                pkt["_recorded_at"] = time.monotonic() - start_time
                packets.append(pkt)

                if len(packets) % 30 == 0:
                    elapsed = time.monotonic() - start_time
                    print(f"  {len(packets)} packets ({elapsed:.1f}s)", end="\r")
            except socket.timeout:
                continue
    except KeyboardInterrupt:
        pass

    print(f"\nRecorded {len(packets)} packets.")

    with open(output_path, "wb") as f:
        f.write(msgpack.packb(packets, use_bin_type=True))

    print(f"Saved to {output_path}")
    sock.close()


if __name__ == "__main__":
    main()
