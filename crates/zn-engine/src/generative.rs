/// Generative chord progression engine using Markov chains.
///
/// Generates musically coherent chord progressions based on transition
/// probabilities derived from common pop, electronic, and lofi patterns.
/// The "tension" parameter biases toward consonant (low) or adventurous (high)
/// progressions.

/// Markov-chain chord progression generator.
/// Operates on scale degrees (0-6) and outputs the next degree based on
/// weighted transition probabilities.
pub struct ChordGenerator {
    current_degree: usize,
    /// Samples until next chord change.
    samples_remaining: f32,
    /// Samples per chord (derived from BPM and bars_per_chord).
    samples_per_chord: f32,
    /// Beats per chord change (1 = every beat, 4 = every bar).
    pub beats_per_chord: f32,
    /// 0..1: low = consonant/predictable, high = adventurous/surprising.
    pub tension: f32,
    /// Number of scale degrees (usually 7).
    pub num_degrees: usize,
    /// Simple PRNG state (audio-safe, no allocation).
    rng: u32,
    /// Whether the generator is active.
    pub enabled: bool,
    /// Set to true when a new chord should be triggered.
    pub pending_change: bool,
    /// The next degree to play.
    pub next_degree: usize,
}

// Transition matrices: rows = current degree, cols = next degree.
// Values are relative weights (higher = more likely).
//
// CONSONANT matrix: common pop/electronic progressions
// I→IV, I→V, I→vi are strong; V→I resolution; ii→V→I cadences
#[rustfmt::skip]
const CONSONANT: [[u8; 7]; 7] = [
    // I:   favor IV, V, vi
    [0, 2, 3, 8, 7, 6, 1],
    // ii:  favor V strongly (ii-V-I)
    [2, 0, 1, 2, 8, 1, 2],
    // iii: favor IV, vi
    [2, 1, 0, 5, 2, 5, 1],
    // IV:  favor V, I (plagal cadence)
    [6, 2, 1, 0, 7, 2, 1],
    // V:   favor I strongly (authentic cadence), vi (deceptive)
    [9, 1, 1, 2, 0, 4, 1],
    // vi:  favor IV, V, ii
    [2, 4, 1, 6, 5, 0, 1],
    // vii: favor I (leading tone resolution)
    [7, 1, 2, 1, 2, 1, 0],
];

// ADVENTUROUS matrix: more chromatic movement, modal interchange
#[rustfmt::skip]
const ADVENTUROUS: [[u8; 7]; 7] = [
    // I:   spread more evenly, favor iii and vi
    [0, 3, 5, 4, 3, 5, 3],
    // ii:  more options open
    [3, 0, 3, 3, 4, 3, 3],
    // iii: favor vi, vii (unusual)
    [2, 2, 0, 3, 2, 5, 4],
    // IV:  favor ii, vi, vii
    [3, 4, 2, 0, 3, 4, 4],
    // V:   weaker I resolution, more vi, iii
    [4, 2, 4, 3, 0, 5, 3],
    // vi:  favor iii, vii (modal)
    [3, 3, 4, 3, 3, 0, 4],
    // vii: more spread
    [3, 3, 3, 3, 3, 3, 0],
];

impl ChordGenerator {
    pub fn new(num_degrees: usize) -> Self {
        Self {
            current_degree: 0, // start on I
            samples_remaining: 0.0,
            samples_per_chord: 48000.0, // 1 second default
            beats_per_chord: 4.0,
            tension: 0.3,
            num_degrees: num_degrees.min(7),
            rng: 0xCAFE_BABE,
            enabled: false,
            pending_change: false,
            next_degree: 0,
        }
    }

    /// Update timing from BPM.
    pub fn set_bpm(&mut self, bpm: f32, sample_rate: f32) {
        let beats_per_sec = bpm / 60.0;
        let secs_per_chord = self.beats_per_chord / beats_per_sec;
        self.samples_per_chord = secs_per_chord * sample_rate;
    }

    /// Tick once per sample. Returns `Some(degree)` when it's time to change chord.
    pub fn tick(&mut self) -> Option<usize> {
        if !self.enabled {
            return None;
        }

        self.samples_remaining -= 1.0;
        if self.samples_remaining <= 0.0 {
            self.samples_remaining += self.samples_per_chord;
            let next = self.pick_next();
            self.current_degree = next;
            self.next_degree = next;
            self.pending_change = true;
            Some(next)
        } else {
            None
        }
    }

    /// Pick the next degree using the Markov chain + tension blend.
    fn pick_next(&mut self) -> usize {
        let n = self.num_degrees;
        if n == 0 {
            return 0;
        }

        let row = self.current_degree % 7;

        // Blend consonant and adventurous matrices based on tension
        let t = self.tension.clamp(0.0, 1.0);
        let mut weights = [0.0_f32; 7];
        for i in 0..n {
            let c = CONSONANT[row][i] as f32;
            let a = ADVENTUROUS[row][i] as f32;
            weights[i] = c * (1.0 - t) + a * t;
        }

        // Weighted random selection
        let total: f32 = weights[..n].iter().sum();
        if total <= 0.0 {
            return (self.current_degree + 1) % n;
        }

        let threshold = self.rand_float() * total;
        let mut cumulative = 0.0;
        for i in 0..n {
            cumulative += weights[i];
            if cumulative >= threshold {
                return i;
            }
        }
        n - 1
    }

    /// Simple xorshift PRNG (audio-safe, zero allocation).
    fn rand_float(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng as f32) / (u32::MAX as f32)
    }

    /// Reset to degree I.
    pub fn reset(&mut self) {
        self.current_degree = 0;
        self.next_degree = 0;
        self.samples_remaining = 0.0;
        self.pending_change = false;
    }

    pub fn current_degree(&self) -> usize {
        self.current_degree
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generator_produces_valid_degrees() {
        let mut cgen = ChordGenerator::new(7);
        cgen.enabled = true;
        cgen.samples_per_chord = 100.0; // fast for testing

        let mut degrees = Vec::new();
        for _ in 0..10000 {
            if let Some(deg) = cgen.tick() {
                degrees.push(deg);
            }
        }

        assert!(!degrees.is_empty(), "should produce chord changes");
        for &d in &degrees {
            assert!(d < 7, "degree {} out of range", d);
        }
    }

    #[test]
    fn test_generator_consonant_favors_common_progressions() {
        let mut cgen = ChordGenerator::new(7);
        cgen.enabled = true;
        cgen.tension = 0.0; // fully consonant
        cgen.samples_per_chord = 1.0;

        // Start on V (degree 4), count how often we go to I (degree 0)
        cgen.current_degree = 4;
        let mut total = 0u32;
        let mut to_one = 0u32;
        for _ in 0..10000 {
            if let Some(deg) = cgen.tick() {
                total += 1;
                if deg == 0 {
                    to_one += 1;
                }
                cgen.current_degree = 4;
            }
        }
        // V→I should be the most common (weight 9 out of 18 total)
        assert!(total > 0);
        assert!(to_one > total / 4, "V→I should be frequent at low tension");
    }

    #[test]
    fn test_generator_disabled_returns_none() {
        let mut cgen = ChordGenerator::new(7);
        cgen.enabled = false;
        cgen.samples_per_chord = 1.0;
        for _ in 0..100 {
            assert!(cgen.tick().is_none());
        }
    }

    #[test]
    fn test_generator_pentatonic() {
        let mut cgen = ChordGenerator::new(5);
        cgen.enabled = true;
        cgen.samples_per_chord = 1.0;

        let mut degrees = Vec::new();
        for _ in 0..1000 {
            if let Some(deg) = cgen.tick() {
                degrees.push(deg);
            }
        }

        for &d in &degrees {
            assert!(d < 5, "degree {} out of pentatonic range", d);
        }
    }

    #[test]
    fn test_generator_bpm_timing() {
        let mut cgen = ChordGenerator::new(7);
        cgen.beats_per_chord = 4.0;
        cgen.set_bpm(120.0, 48000.0);
        // 120bpm, 4 beats per chord = 2 seconds = 96000 samples
        assert!((cgen.samples_per_chord - 96000.0).abs() < 1.0);
    }

    #[test]
    fn test_tension_affects_distribution() {
        // At low tension, V→I should dominate. At high tension, it should be more spread.
        let mut low_tension_to_one = 0u32;
        let mut high_tension_to_one = 0u32;
        let trials = 5000;

        for tension in [0.0_f32, 1.0] {
            let mut cgen = ChordGenerator::new(7);
            cgen.enabled = true;
            cgen.tension = tension;
            cgen.samples_per_chord = 1.0;
            cgen.current_degree = 4; // start on V

            let mut count = 0u32;
            for _ in 0..trials {
                cgen.current_degree = 4; // reset to V each time
                if let Some(deg) = cgen.tick() {
                    if deg == 0 {
                        count += 1;
                    }
                }
            }
            if tension == 0.0 {
                low_tension_to_one = count;
            } else {
                high_tension_to_one = count;
            }
        }

        // Low tension should have MORE V→I resolutions than high tension
        assert!(
            low_tension_to_one > high_tension_to_one,
            "low tension V→I ({}) should exceed high tension V→I ({})",
            low_tension_to_one,
            high_tension_to_one
        );
    }
}
