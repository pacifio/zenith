/// Arpeggiator — steps through chord notes one at a time, synced to BPM.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpPattern {
    Up,
    Down,
    UpDown,
    Random,
}

impl ArpPattern {
    pub const ALL: [ArpPattern; 4] = [
        ArpPattern::Up,
        ArpPattern::Down,
        ArpPattern::UpDown,
        ArpPattern::Random,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Up => "Up",
            Self::Down => "Down",
            Self::UpDown => "Up/Down",
            Self::Random => "Random",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArpDivision {
    Quarter,
    Eighth,
    Sixteenth,
    Triplet,
}

impl ArpDivision {
    pub const ALL: [ArpDivision; 4] = [
        ArpDivision::Quarter,
        ArpDivision::Eighth,
        ArpDivision::Sixteenth,
        ArpDivision::Triplet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::Triplet => "1/8T",
        }
    }

    /// Steps per beat (quarter note).
    pub fn steps_per_beat(self) -> f32 {
        match self {
            Self::Quarter => 1.0,
            Self::Eighth => 2.0,
            Self::Sixteenth => 4.0,
            Self::Triplet => 3.0,
        }
    }
}

/// Audio-rate arpeggiator. Call `tick()` once per sample.
pub struct Arpeggiator {
    /// Current chord notes (sorted low→high).
    notes: Vec<f32>,
    pub pattern: ArpPattern,
    pub division: ArpDivision,
    pub enabled: bool,
    pub velocity: u8,

    step_index: usize,
    direction: i8, // 1 or -1 for UpDown bounce
    sample_counter: f32,
    samples_per_step: f32,
    rng_state: u32,
}

impl Arpeggiator {
    pub fn new() -> Self {
        Self {
            notes: Vec::new(),
            pattern: ArpPattern::Up,
            division: ArpDivision::Eighth,
            enabled: false,
            velocity: 100,
            step_index: 0,
            direction: 1,
            sample_counter: 0.0,
            samples_per_step: 12000.0, // 120bpm, 1/8th
            rng_state: 0xDEAD_BEEF,
        }
    }

    /// Update the chord notes the arp cycles through.
    /// Resets the step counter so the first note plays immediately.
    pub fn set_chord(&mut self, freqs: &[f32]) {
        let mut sorted: Vec<f32> = freqs.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if sorted != self.notes {
            self.notes = sorted;
            if !self.notes.is_empty() {
                self.step_index = self.step_index % self.notes.len();
            }
            // Trigger immediately on chord change — don't wait for next step
            self.sample_counter = self.samples_per_step;
        }
    }

    /// Update timing from BPM.
    pub fn set_bpm(&mut self, bpm: f32, sample_rate: f32) {
        let steps_per_sec = bpm / 60.0 * self.division.steps_per_beat();
        self.samples_per_step = if steps_per_sec > 0.0 {
            sample_rate / steps_per_sec
        } else {
            sample_rate // fallback: 1 step/sec
        };
    }

    /// Tick the arpeggiator (call once per sample).
    /// Returns `Some(freq)` when it's time to trigger the next note.
    pub fn tick(&mut self) -> Option<f32> {
        if !self.enabled || self.notes.is_empty() {
            return None;
        }

        self.sample_counter += 1.0;
        if self.sample_counter >= self.samples_per_step {
            self.sample_counter -= self.samples_per_step;
            let freq = self.notes[self.step_index];
            self.advance();
            Some(freq)
        } else {
            None
        }
    }

    fn advance(&mut self) {
        let n = self.notes.len();
        if n <= 1 {
            return;
        }

        match self.pattern {
            ArpPattern::Up => {
                self.step_index = (self.step_index + 1) % n;
            }
            ArpPattern::Down => {
                self.step_index = if self.step_index == 0 {
                    n - 1
                } else {
                    self.step_index - 1
                };
            }
            ArpPattern::UpDown => {
                let next = self.step_index as i8 + self.direction;
                if next < 0 {
                    self.direction = 1;
                    self.step_index = 1.min(n - 1);
                } else if next >= n as i8 {
                    self.direction = -1;
                    self.step_index = if n >= 2 { n - 2 } else { 0 };
                } else {
                    self.step_index = next as usize;
                }
            }
            ArpPattern::Random => {
                // Simple xorshift RNG (no allocation, audio-safe)
                self.rng_state ^= self.rng_state << 13;
                self.rng_state ^= self.rng_state >> 17;
                self.rng_state ^= self.rng_state << 5;
                self.step_index = (self.rng_state as usize) % n;
            }
        }
    }

    /// Number of notes currently loaded.
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    /// Reset step position (e.g., when chord changes or arp toggled on).
    pub fn reset(&mut self) {
        self.step_index = 0;
        self.direction = 1;
        self.sample_counter = 0.0;
    }
}

impl Default for Arpeggiator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arp_up_pattern() {
        let mut arp = Arpeggiator::new();
        arp.enabled = true;
        arp.pattern = ArpPattern::Up;
        arp.set_chord(&[261.6, 329.6, 392.0]); // C E G
        arp.samples_per_step = 1.0; // trigger every sample for testing

        let mut notes = Vec::new();
        for _ in 0..9 {
            if let Some(f) = arp.tick() {
                notes.push(f);
            }
        }
        // Should cycle: C E G C E G C E G
        assert_eq!(notes.len(), 9);
        assert!((notes[0] - 261.6).abs() < 0.1);
        assert!((notes[1] - 329.6).abs() < 0.1);
        assert!((notes[2] - 392.0).abs() < 0.1);
        assert!((notes[3] - 261.6).abs() < 0.1); // wraps
    }

    #[test]
    fn test_arp_down_pattern() {
        let mut arp = Arpeggiator::new();
        arp.enabled = true;
        arp.pattern = ArpPattern::Down;
        arp.set_chord(&[261.6, 329.6, 392.0]);
        arp.samples_per_step = 1.0;

        let mut notes = Vec::new();
        for _ in 0..6 {
            if let Some(f) = arp.tick() {
                notes.push(f);
            }
        }
        // Starts at index 0 (C), goes down: C→G→E→C→G→E
        assert!((notes[0] - 261.6).abs() < 0.1); // C
        assert!((notes[1] - 392.0).abs() < 0.1); // wraps to G
        assert!((notes[2] - 329.6).abs() < 0.1); // E
    }

    #[test]
    fn test_arp_updown_pattern() {
        let mut arp = Arpeggiator::new();
        arp.enabled = true;
        arp.pattern = ArpPattern::UpDown;
        arp.set_chord(&[100.0, 200.0, 300.0, 400.0]);
        arp.samples_per_step = 1.0;

        let mut notes = Vec::new();
        for _ in 0..8 {
            if let Some(f) = arp.tick() {
                notes.push(f);
            }
        }
        // 100 200 300 400 300 200 100 200
        assert!((notes[0] - 100.0).abs() < 0.1);
        assert!((notes[1] - 200.0).abs() < 0.1);
        assert!((notes[2] - 300.0).abs() < 0.1);
        assert!((notes[3] - 400.0).abs() < 0.1);
        assert!((notes[4] - 300.0).abs() < 0.1); // bounces
        assert!((notes[5] - 200.0).abs() < 0.1);
    }

    #[test]
    fn test_arp_disabled_returns_none() {
        let mut arp = Arpeggiator::new();
        arp.enabled = false;
        arp.set_chord(&[261.6, 329.6, 392.0]);
        arp.samples_per_step = 1.0;
        assert!(arp.tick().is_none());
    }

    #[test]
    fn test_arp_bpm_timing() {
        let mut arp = Arpeggiator::new();
        arp.division = ArpDivision::Eighth;
        arp.set_bpm(120.0, 48000.0);
        // 120bpm, 1/8 = 4 steps/sec = 12000 samples/step
        assert!((arp.samples_per_step - 12000.0).abs() < 1.0);

        arp.division = ArpDivision::Sixteenth;
        arp.set_bpm(120.0, 48000.0);
        // 120bpm, 1/16 = 8 steps/sec = 6000 samples/step
        assert!((arp.samples_per_step - 6000.0).abs() < 1.0);
    }

    #[test]
    fn test_arp_chord_change_preserves_position() {
        let mut arp = Arpeggiator::new();
        arp.enabled = true;
        arp.pattern = ArpPattern::Up;
        arp.set_chord(&[100.0, 200.0, 300.0]);
        arp.samples_per_step = 1.0;

        // Advance to step 2
        arp.tick(); // step 0
        arp.tick(); // step 1

        // Change chord — step_index should stay valid
        arp.set_chord(&[400.0, 500.0, 600.0, 700.0]);
        let f = arp.tick().unwrap();
        assert!((f - 600.0).abs() < 0.1); // index 2 in new chord
    }
}
