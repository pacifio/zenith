use std::net::UdpSocket;
use std::time::{Duration, Instant};

use tracing::{info, warn};

use crate::protocol::GesturePacket;
use crate::ringbuf::GestureRingBuf;

/// Connection state for the gesture receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    WaitingForVision,
    Connected,
    HandLost,
}

/// Non-blocking UDP receiver for gesture packets.
pub struct GestureReceiver {
    socket: UdpSocket,
    pub ring_buf: GestureRingBuf,
    recv_buf: [u8; 512],
    last_packet_time: Option<Instant>,
    pub state: ConnectionState,
}

impl GestureReceiver {
    pub fn new(port: u16) -> anyhow::Result<Self> {
        let addr = format!("127.0.0.1:{port}");
        let socket = UdpSocket::bind(&addr)?;
        socket.set_nonblocking(true)?;
        info!("Gesture receiver listening on {addr}");

        Ok(Self {
            socket,
            ring_buf: GestureRingBuf::new(4),
            recv_buf: [0u8; 512],
            last_packet_time: None,
            state: ConnectionState::WaitingForVision,
        })
    }

    /// Poll for new packets. Non-blocking.
    /// Returns the number of packets received this call.
    pub fn poll(&mut self) -> usize {
        let mut count = 0;
        loop {
            match self.socket.recv_from(&mut self.recv_buf) {
                Ok((len, _addr)) => {
                    match GesturePacket::deserialize(&self.recv_buf[..len]) {
                        Ok(pkt) => {
                            self.ring_buf.push(pkt);
                            self.last_packet_time = Some(Instant::now());
                            if self.state != ConnectionState::Connected {
                                info!("Vision connected");
                                self.state = ConnectionState::Connected;
                            }
                            count += 1;
                        }
                        Err(e) => {
                            warn!("Malformed gesture packet: {e}");
                        }
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    break;
                }
                Err(e) => {
                    warn!("UDP recv error: {e}");
                    break;
                }
            }
        }

        // Update connection state based on timeout
        self.update_connection_state();
        count
    }

    fn update_connection_state(&mut self) {
        if let Some(last_time) = self.last_packet_time {
            let elapsed = last_time.elapsed();
            if elapsed > Duration::from_millis(5000) {
                if self.state != ConnectionState::WaitingForVision {
                    warn!("Waiting for vision... (no packets for 5s)");
                    self.state = ConnectionState::WaitingForVision;
                }
            } else if elapsed > Duration::from_millis(500) {
                if self.state == ConnectionState::Connected {
                    info!("Hand lost (no packets for 500ms)");
                    self.state = ConnectionState::HandLost;
                }
            }
        }
    }

    /// Get the latest gesture state, or None if no data.
    pub fn latest(&mut self) -> Option<&GesturePacket> {
        self.ring_buf.latest()
    }

    /// Duration since last valid packet.
    pub fn time_since_last_packet(&self) -> Option<Duration> {
        self.last_packet_time.map(|t| t.elapsed())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket as StdUdpSocket;

    #[test]
    fn test_receiver_basic() {
        // Use a random high port to avoid conflicts
        let receiver = GestureReceiver::new(0);
        if receiver.is_err() {
            eprintln!("Skipping receiver test: cannot bind");
            return;
        }
        let mut receiver = receiver.unwrap();
        let port = receiver.socket.local_addr().unwrap().port();

        // Send a mock packet
        let sender = StdUdpSocket::bind("127.0.0.1:0").unwrap();
        let pkt = GesturePacket {
            timestamp_ms: 100,
            hand_id: 0,
            palm_x: 0.5,
            palm_y: 0.3,
            palm_z: 0.1,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            hand_openness: 0.2,
            thumb_index_dist: 0.1,
            finger_spread: 0.3,
            wrist_flexion: 0.2,
            wrist_deviation: -0.1,
            hand_distance: 0.6,
            finger_index: 0.5,
            finger_middle: 0.3,
            finger_ring: 0.2,
            finger_pinky: 0.0,
            gesture: 4,
            active: true,
        };
        let data = pkt.serialize().unwrap();
        sender
            .send_to(&data, format!("127.0.0.1:{port}"))
            .unwrap();

        // Small sleep to let the packet arrive
        std::thread::sleep(Duration::from_millis(10));

        let count = receiver.poll();
        assert_eq!(count, 1);
        assert_eq!(receiver.state, ConnectionState::Connected);

        let latest = receiver.latest().unwrap();
        assert_eq!(latest.timestamp_ms, 100);
        assert!((latest.palm_x - 0.5).abs() < 1e-5);
    }

    #[test]
    fn test_receiver_timeout() {
        let receiver = GestureReceiver::new(0);
        if receiver.is_err() {
            return;
        }
        let mut receiver = receiver.unwrap();

        // No packets → should stay in WaitingForVision
        receiver.poll();
        assert_eq!(receiver.state, ConnectionState::WaitingForVision);
    }
}
