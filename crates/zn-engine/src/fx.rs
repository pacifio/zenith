/// Simple biquad low-pass filter for real-time audio.
/// Operates in the audio callback — no allocations.
#[derive(Debug, Clone)]
pub struct BiquadLpf {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl BiquadLpf {
    pub fn new(cutoff: f32, resonance: f32, sample_rate: f32) -> Self {
        let mut f = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        };
        f.set_params(cutoff, resonance, sample_rate);
        f
    }

    pub fn set_params(&mut self, cutoff: f32, resonance: f32, sample_rate: f32) {
        // Clamp cutoff well below Nyquist to prevent filter instability
        let safe_cutoff = cutoff.clamp(20.0, sample_rate * 0.45);
        let w0 = std::f32::consts::TAU * safe_cutoff / sample_rate;
        let sin_w0 = w0.sin();
        let cos_w0 = w0.cos();
        let alpha = sin_w0 / (2.0 * resonance.max(0.1));

        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - cos_w0) / 2.0) / a0;
        self.b1 = (1.0 - cos_w0) / a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        // Guard against NaN/Inf — reset filter state if corrupted
        if !output.is_finite() {
            self.reset();
            return input;
        }
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Simple delay line with feedback.
#[derive(Debug, Clone)]
pub struct DelayLine {
    buffer: Vec<f32>,
    write_pos: usize,
    delay_samples: usize,
    feedback: f32,
    mix: f32,
}

impl DelayLine {
    pub fn new(max_delay_ms: f32, sample_rate: f32) -> Self {
        let max_samples = (max_delay_ms * 0.001 * sample_rate) as usize + 1;
        Self {
            buffer: vec![0.0; max_samples],
            write_pos: 0,
            delay_samples: (300.0 * 0.001 * sample_rate) as usize, // default 300ms
            feedback: 0.4,
            mix: 0.3,
        }
    }

    pub fn set_delay_ms(&mut self, ms: f32, sample_rate: f32) {
        self.delay_samples =
            ((ms * 0.001 * sample_rate) as usize).min(self.buffer.len() - 1);
    }

    pub fn set_feedback(&mut self, fb: f32) {
        self.feedback = fb.clamp(0.0, 0.95);
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let read_pos = (self.write_pos + self.buffer.len() - self.delay_samples) % self.buffer.len();
        let delayed = self.buffer[read_pos];

        self.buffer[self.write_pos] = input + delayed * self.feedback;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();

        input * (1.0 - self.mix) + delayed * self.mix
    }
}

/// Simple Schroeder reverb approximation.
#[derive(Debug, Clone)]
pub struct SimpleReverb {
    combs: [CombFilter; 4],
    allpasses: [AllpassFilter; 2],
    mix: f32,
}

#[derive(Debug, Clone)]
struct CombFilter {
    buffer: Vec<f32>,
    pos: usize,
    feedback: f32,
}

impl CombFilter {
    fn new(delay_samples: usize, feedback: f32) -> Self {
        Self {
            buffer: vec![0.0; delay_samples],
            pos: 0,
            feedback,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = self.buffer[self.pos];
        self.buffer[self.pos] = input + output * self.feedback;
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

#[derive(Debug, Clone)]
struct AllpassFilter {
    buffer: Vec<f32>,
    pos: usize,
    coefficient: f32,
}

impl AllpassFilter {
    fn new(delay_samples: usize, coefficient: f32) -> Self {
        Self {
            buffer: vec![0.0; delay_samples],
            pos: 0,
            coefficient,
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.buffer[self.pos];
        let output = -input * self.coefficient + delayed;
        self.buffer[self.pos] = input + delayed * self.coefficient;
        self.pos = (self.pos + 1) % self.buffer.len();
        output
    }
}

impl SimpleReverb {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sample_rate as usize;
        Self {
            combs: [
                CombFilter::new(sr * 1116 / 44100, 0.84),
                CombFilter::new(sr * 1188 / 44100, 0.84),
                CombFilter::new(sr * 1277 / 44100, 0.84),
                CombFilter::new(sr * 1356 / 44100, 0.84),
            ],
            allpasses: [
                AllpassFilter::new(sr * 225 / 44100, 0.5),
                AllpassFilter::new(sr * 556 / 44100, 0.5),
            ],
            mix: 0.2,
        }
    }

    pub fn set_mix(&mut self, mix: f32) {
        self.mix = mix.clamp(0.0, 1.0);
    }

    pub fn process(&mut self, input: f32) -> f32 {
        // Sum of comb filters
        let mut wet: f32 = self.combs.iter_mut().map(|c| c.process(input)).sum();
        wet /= self.combs.len() as f32;

        // Through allpass filters
        for ap in &mut self.allpasses {
            wet = ap.process(wet);
        }

        input * (1.0 - self.mix) + wet * self.mix
    }
}

/// Brickwall limiter to prevent clipping.
#[derive(Debug, Clone)]
pub struct Limiter {
    threshold: f32,
    attack_coeff: f32,
    release_coeff: f32,
    envelope: f32,
}

impl Limiter {
    pub fn new(threshold_db: f32, sample_rate: f32) -> Self {
        Self {
            threshold: 10.0_f32.powf(threshold_db / 20.0),
            attack_coeff: (-1.0 / (0.0001 * sample_rate)).exp(),  // 0.1ms attack
            release_coeff: (-1.0 / (0.05 * sample_rate)).exp(),   // 50ms release
            envelope: 0.0,
        }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let abs_input = input.abs();
        if abs_input > self.envelope {
            self.envelope = self.attack_coeff * self.envelope
                + (1.0 - self.attack_coeff) * abs_input;
        } else {
            self.envelope = self.release_coeff * self.envelope
                + (1.0 - self.release_coeff) * abs_input;
        }

        if self.envelope > self.threshold {
            input * self.threshold / self.envelope
        } else {
            input
        }
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }
}

/// Chorus effect: modulated delay line for thick, shimmery doubling.
/// The Weeknd / 80s synthwave signature sound.
#[derive(Debug, Clone)]
pub struct Chorus {
    buffer: Vec<f32>,
    write_pos: usize,
    pub lfo_phase: f32,
    pub rate: f32,   // LFO rate in Hz (0.3–2.0)
    pub depth: f32,  // Modulation depth in samples (0–40)
    pub mix: f32,    // Wet/dry (0–1)
}

impl Chorus {
    pub fn new(sample_rate: f32) -> Self {
        let max_delay = (sample_rate * 0.05) as usize; // 50ms max
        Self {
            buffer: vec![0.0; max_delay],
            write_pos: 0,
            lfo_phase: 0.0,
            rate: 0.8,
            depth: 15.0,
            mix: 0.0,
        }
    }

    pub fn process(&mut self, input: f32, sample_rate: f32) -> f32 {
        if self.mix < 0.01 {
            // Still write to buffer to keep state fresh
            self.buffer[self.write_pos] = input;
            self.write_pos = (self.write_pos + 1) % self.buffer.len();
            return input;
        }

        // Write input
        self.buffer[self.write_pos] = input;

        // LFO modulates the read position
        let lfo = (self.lfo_phase * std::f32::consts::TAU).sin();
        self.lfo_phase += self.rate / sample_rate;
        self.lfo_phase -= self.lfo_phase.floor();

        // Modulated delay time: center ~10ms + LFO modulation
        let center_delay = 480.0; // ~10ms at 48kHz
        let mod_delay = center_delay + lfo * self.depth;
        let delay_samples = mod_delay.clamp(1.0, (self.buffer.len() - 1) as f32);

        // Linear interpolation for sub-sample accuracy
        let read_pos_f = self.write_pos as f32 - delay_samples;
        let read_pos_f = if read_pos_f < 0.0 {
            read_pos_f + self.buffer.len() as f32
        } else {
            read_pos_f
        };
        let idx0 = read_pos_f as usize % self.buffer.len();
        let idx1 = (idx0 + 1) % self.buffer.len();
        let frac = read_pos_f - read_pos_f.floor();
        let delayed = self.buffer[idx0] * (1.0 - frac) + self.buffer[idx1] * frac;

        self.write_pos = (self.write_pos + 1) % self.buffer.len();

        // Mix: dry + wet chorus
        input * (1.0 - self.mix * 0.5) + delayed * self.mix * 0.5
    }
}

/// Tremolo: amplitude modulation for pulsating movement.
/// Creates the hypnotic, breathing quality in dark pop/synthwave.
#[derive(Debug, Clone)]
pub struct Tremolo {
    phase: f32,
    pub rate: f32,  // Hz (2–8 for musical tremolo)
    pub depth: f32, // 0–1 (0=no effect, 1=full volume cut)
}

impl Tremolo {
    pub fn new() -> Self {
        Self {
            phase: 0.0,
            rate: 4.0,
            depth: 0.0,
        }
    }

    pub fn process(&mut self, input: f32, sample_rate: f32) -> f32 {
        if self.depth < 0.01 {
            return input;
        }
        // Sine-shaped amplitude modulation
        let mod_val = (self.phase * std::f32::consts::TAU).sin() * 0.5 + 0.5; // 0..1
        self.phase += self.rate / sample_rate;
        self.phase -= self.phase.floor();

        // Modulate amplitude: at depth=1, volume swings from 0 to 1
        let gain = 1.0 - self.depth * (1.0 - mod_val);
        input * gain
    }
}

/// Stereo widener via Haas effect: slight delay on one channel.
/// Creates width and space without reverb.
#[derive(Debug, Clone)]
pub struct StereoWidener {
    buffer: Vec<f32>,
    write_pos: usize,
    pub width: f32, // 0=mono, 1=wide (20ms Haas delay)
}

impl StereoWidener {
    pub fn new(sample_rate: f32) -> Self {
        let max_delay = (sample_rate * 0.025) as usize; // 25ms max
        Self {
            buffer: vec![0.0; max_delay],
            write_pos: 0,
            width: 0.0,
        }
    }

    /// Returns (left, right) from a mono input.
    pub fn process(&mut self, input: f32, sample_rate: f32) -> (f32, f32) {
        self.buffer[self.write_pos] = input;

        if self.width < 0.01 {
            self.write_pos = (self.write_pos + 1) % self.buffer.len();
            return (input, input);
        }

        // Haas delay: 1–20ms on the right channel
        let delay_ms = self.width * 18.0 + 2.0; // 2..20ms
        let delay_samples = (delay_ms * 0.001 * sample_rate) as usize;
        let delay_samples = delay_samples.min(self.buffer.len() - 1);

        let read_pos = (self.write_pos + self.buffer.len() - delay_samples) % self.buffer.len();
        let right = self.buffer[read_pos];

        self.write_pos = (self.write_pos + 1) % self.buffer.len();

        (input, right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_biquad_lpf() {
        let mut lpf = BiquadLpf::new(1000.0, 0.707, 48000.0);
        // Process some samples — should not panic or produce NaN
        for _ in 0..1000 {
            let out = lpf.process(1.0);
            assert!(out.is_finite());
        }
    }

    #[test]
    fn test_delay_line() {
        let mut delay = DelayLine::new(500.0, 48000.0);
        delay.set_feedback(0.0);
        delay.set_mix(1.0); // fully wet

        // Send an impulse
        let _ = delay.process(1.0);
        // Should get silence for a while, then the impulse
        let mut found_impulse = false;
        for _ in 0..48000 {
            let out = delay.process(0.0);
            if out > 0.5 {
                found_impulse = true;
                break;
            }
        }
        assert!(found_impulse, "Delay line should produce delayed output");
    }

    #[test]
    fn test_limiter() {
        let mut limiter = Limiter::new(-1.0, 48000.0);
        // Loud signal
        for _ in 0..1000 {
            let out = limiter.process(2.0);
            assert!(out.is_finite());
            // After settling, should be limited
        }
        let out = limiter.process(2.0);
        assert!(out <= 1.0, "Limiter should reduce loud signals, got {out}");
    }

    #[test]
    fn test_chorus() {
        let mut chorus = Chorus::new(48000.0);
        chorus.mix = 0.5;

        // Process audio — should not produce NaN or explosion
        for _ in 0..1000 {
            let out = chorus.process(0.5, 48000.0);
            assert!(out.is_finite(), "Chorus output must be finite");
            assert!(out.abs() < 2.0, "Chorus output too loud: {out}");
        }

        // With mix=0, should be passthrough
        chorus.mix = 0.0;
        let out = chorus.process(0.7, 48000.0);
        assert!((out - 0.7).abs() < 0.01);
    }

    #[test]
    fn test_tremolo() {
        let mut trem = Tremolo::new();
        trem.depth = 1.0;
        trem.rate = 4.0;

        let mut min_val = 1.0_f32;
        let mut max_val = 0.0_f32;
        for _ in 0..48000 {
            let out = trem.process(1.0, 48000.0);
            min_val = min_val.min(out);
            max_val = max_val.max(out);
        }
        // At full depth, should swing between ~0 and ~1
        assert!(min_val < 0.1, "Tremolo should dip near zero, got {min_val}");
        assert!(max_val > 0.9, "Tremolo should reach near 1, got {max_val}");
    }

}

// ── Strike impact effect ────────────────────────────────────────

/// DJ-style impact hit: sub bass drop + filtered noise burst.
/// Triggered on fast hand movement for a percussive accent.
#[derive(Debug, Clone)]
pub struct StrikeImpact {
    /// Time in samples since trigger.
    time: f32,
    /// Whether the impact is currently playing.
    active: bool,
    /// Intensity of the current hit (0..1).
    intensity: f32,
    /// Sub oscillator phase.
    sub_phase: f32,
    /// Noise filter state.
    noise_z1: f32,
    /// PRNG for noise.
    rng: u32,
    /// Previous strike value for rising-edge detection.
    prev_strike: f32,
}

impl StrikeImpact {
    pub fn new() -> Self {
        Self {
            time: 0.0,
            active: false,
            intensity: 0.0,
            sub_phase: 0.0,
            noise_z1: 0.0,
            rng: 0xBAAD_F00D,
            prev_strike: 0.0,
        }
    }

    /// Call every buffer with the current strike envelope value.
    /// Triggers on rising edge above threshold.
    pub fn update_trigger(&mut self, strike: f32) {
        if strike > 0.3 && self.prev_strike <= 0.3 {
            self.active = true;
            self.time = 0.0;
            self.intensity = strike;
            self.sub_phase = 0.0;
        }
        self.prev_strike = strike;
    }

    /// Generate one sample of the impact effect.
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        if !self.active {
            return 0.0;
        }

        let t = self.time / sample_rate; // time in seconds
        self.time += 1.0;

        // Kill after 800ms
        if t > 0.8 {
            self.active = false;
            return 0.0;
        }

        // ── Sub bass drop: sine sweep from ~150Hz down to ~35Hz ──
        let sub_freq = 35.0 + 115.0 * (-t * 6.0).exp(); // exponential sweep
        self.sub_phase += sub_freq / sample_rate;
        self.sub_phase -= self.sub_phase.floor();
        let sub = (self.sub_phase * std::f32::consts::TAU).sin();
        // Sub envelope: fast attack, ~400ms decay
        let sub_env = (-t * 5.0).exp();
        let sub_out = sub * sub_env * 0.6;

        // ── Noise burst: filtered white noise, fast decay ────────
        // Simple xorshift noise
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        let noise = (self.rng as f32 / u32::MAX as f32) * 2.0 - 1.0;
        // One-pole lowpass at ~3kHz for a "thud" quality
        let lp_coeff = (std::f32::consts::TAU * 3000.0 / sample_rate).min(0.99);
        self.noise_z1 += (noise - self.noise_z1) * lp_coeff;
        // Noise envelope: very fast decay (~80ms)
        let noise_env = (-t * 25.0).exp();
        let noise_out = self.noise_z1 * noise_env * 0.35;

        // ── Combine ──────────────────────────────────────────────
        (sub_out + noise_out) * self.intensity
    }
}

impl Default for StrikeImpact {
    fn default() -> Self {
        Self::new()
    }
}
