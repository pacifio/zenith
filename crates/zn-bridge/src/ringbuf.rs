use crossbeam::queue::ArrayQueue;

use crate::protocol::GesturePacket;

/// SPSC ring buffer for gesture packets.
/// Small capacity (4) because we always want the latest state.
/// If full, the producer overwrites (pops oldest, pushes new).
pub struct GestureRingBuf {
    queue: ArrayQueue<GesturePacket>,
    last: Option<GesturePacket>,
}

impl GestureRingBuf {
    pub fn new(capacity: usize) -> Self {
        Self {
            queue: ArrayQueue::new(capacity),
            last: None,
        }
    }

    /// Push a packet. If full, drop the oldest.
    pub fn push(&self, packet: GesturePacket) {
        if self.queue.push(packet.clone()).is_err() {
            // Queue full — pop oldest and retry
            let _ = self.queue.pop();
            let _ = self.queue.push(packet);
        }
    }

    /// Pop the latest packet. If no new packets, returns None.
    pub fn try_pop(&mut self) -> Option<GesturePacket> {
        // Drain all, keep the last one (most recent)
        let mut latest = None;
        while let Some(pkt) = self.queue.pop() {
            latest = Some(pkt);
        }
        if latest.is_some() {
            self.last = latest.clone();
        }
        latest
    }

    /// Get the most recent packet (either just popped or previously held).
    pub fn latest(&mut self) -> Option<&GesturePacket> {
        if let Some(pkt) = self.try_pop() {
            self.last = Some(pkt);
        }
        self.last.as_ref()
    }

    /// Get the last known packet without popping.
    pub fn last_known(&self) -> Option<&GesturePacket> {
        self.last.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_buffer_latest() {
        let mut buf = GestureRingBuf::new(4);

        // Push 10 items
        for i in 0..10u64 {
            let mut pkt = GesturePacket::empty();
            pkt.timestamp_ms = i;
            buf.push(pkt);
        }

        // Should get the latest
        let latest = buf.try_pop().unwrap();
        assert_eq!(latest.timestamp_ms, 9);
    }

    #[test]
    fn test_ring_buffer_empty() {
        let mut buf = GestureRingBuf::new(4);
        assert!(buf.try_pop().is_none());
    }

    #[test]
    fn test_ring_buffer_hold_last() {
        let mut buf = GestureRingBuf::new(4);

        let mut pkt = GesturePacket::empty();
        pkt.timestamp_ms = 42;
        buf.push(pkt);

        // First pop gets it
        let _ = buf.try_pop();
        // Second pop returns None (no new data)
        assert!(buf.try_pop().is_none());
        // But last_known still has it
        assert_eq!(buf.last_known().unwrap().timestamp_ms, 42);
    }
}
