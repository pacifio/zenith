use serde::{Deserialize, Serialize};

/// Gesture data packet — shared format between Python sender and Rust receiver.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GesturePacket {
    pub timestamp_ms: u64,
    pub hand_id: u8,
    pub palm_x: f32,
    pub palm_y: f32,
    pub palm_z: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub hand_openness: f32,
    pub thumb_index_dist: f32,
    pub finger_spread: f32,
    #[serde(default)]
    pub wrist_flexion: f32,
    #[serde(default)]
    pub wrist_deviation: f32,
    #[serde(default)]
    pub hand_distance: f32,
    #[serde(default)]
    pub finger_index: f32,
    #[serde(default)]
    pub finger_middle: f32,
    #[serde(default)]
    pub finger_ring: f32,
    #[serde(default)]
    pub finger_pinky: f32,
    pub gesture: u8,
    pub active: bool,
}

impl GesturePacket {
    pub fn empty() -> Self {
        Self {
            timestamp_ms: 0,
            hand_id: 0,
            palm_x: 0.5,
            palm_y: 0.5,
            palm_z: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            hand_openness: 0.0,
            thumb_index_dist: 0.0,
            finger_spread: 0.0,
            wrist_flexion: 0.0,
            wrist_deviation: 0.0,
            hand_distance: 0.5,
            finger_index: 0.0,
            finger_middle: 0.0,
            finger_ring: 0.0,
            finger_pinky: 0.0,
            gesture: 0,
            active: false,
        }
    }

    pub fn serialize(&self) -> Result<Vec<u8>, rmp_serde::encode::Error> {
        // Use named-map format to match Python's msgpack.packb(dict)
        rmp_serde::to_vec_named(self)
    }

    pub fn deserialize(data: &[u8]) -> Result<Self, rmp_serde::decode::Error> {
        rmp_serde::from_slice(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_roundtrip() {
        let pkt = GesturePacket {
            timestamp_ms: 12345,
            hand_id: 0,
            palm_x: 0.3,
            palm_y: 0.7,
            palm_z: 0.1,
            velocity_x: -0.5,
            velocity_y: 0.2,
            velocity_z: 1.0,
            hand_openness: 0.8,
            thumb_index_dist: 0.05,
            finger_spread: 0.3,
            wrist_flexion: 0.4,
            wrist_deviation: -0.2,
            hand_distance: 0.6,
            finger_index: 0.8,
            finger_middle: 0.3,
            finger_ring: 0.5,
            finger_pinky: 0.1,
            gesture: 4,
            active: true,
        };

        let data = pkt.serialize().unwrap();
        let decoded = GesturePacket::deserialize(&data).unwrap();

        assert_eq!(decoded.timestamp_ms, 12345);
        assert!((decoded.palm_x - 0.3).abs() < 1e-5);
        assert!((decoded.wrist_flexion - 0.4).abs() < 1e-5);
        assert!((decoded.wrist_deviation - (-0.2)).abs() < 1e-5);
        assert!((decoded.hand_distance - 0.6).abs() < 1e-5);
        assert!((decoded.finger_index - 0.8).abs() < 1e-5);
        assert!((decoded.finger_middle - 0.3).abs() < 1e-5);
        assert!(decoded.active);
    }

    #[test]
    fn test_packet_size() {
        let pkt = GesturePacket::empty();
        let data = pkt.serialize().unwrap();
        assert!(data.len() < 512, "Packet too large: {} bytes", data.len());
    }
}
