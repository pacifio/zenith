//! Procedural drum machine with pattern sequencer.
//!
//! Generates kick, snare, hi-hat, and clap sounds entirely from synthesis
//! (no samples needed). Patterns are 16-step sequences at configurable BPM.

use std::f32::consts::TAU;

// ── Drum voice synthesis ────────────────────────────────────────────

/// Kick drum: sine wave with pitch envelope + click transient.
struct Kick {
    phase: f32,
    freq: f32,
    env: f32,
    click_env: f32,
    active: bool,
}

impl Kick {
    fn new() -> Self {
        Self { phase: 0.0, freq: 150.0, env: 0.0, click_env: 0.0, active: false }
    }

    fn trigger(&mut self) {
        self.phase = 0.0;
        self.freq = 150.0;
        self.env = 1.0;
        self.click_env = 0.8;
        self.active = true;
    }

    fn next_sample(&mut self, sr: f32) -> f32 {
        if !self.active { return 0.0; }

        // Pitch envelope: rapid drop from 150Hz to 50Hz
        self.freq *= 0.997;
        self.freq = self.freq.max(50.0);

        // Amplitude envelope
        self.env *= 0.9997;
        self.click_env *= 0.98;

        let sine = (self.phase * TAU).sin();
        self.phase += self.freq / sr;
        self.phase -= self.phase.floor();

        if self.env < 0.001 {
            self.active = false;
        }

        (sine * self.env + self.click_env * 0.6) * 1.2
    }
}

/// Hi-hat: filtered noise burst.
struct HiHat {
    env: f32,
    decay_rate: f32,
    noise_state: u32,
    active: bool,
}

impl HiHat {
    fn new() -> Self {
        Self { env: 0.0, decay_rate: 0.999, noise_state: 12345, active: false }
    }

    fn trigger(&mut self, open: bool) {
        self.env = 0.6;
        self.decay_rate = if open { 0.9998 } else { 0.998 };
        self.active = true;
    }

    fn noise(&mut self) -> f32 {
        // Simple LFSR noise
        self.noise_state ^= self.noise_state << 13;
        self.noise_state ^= self.noise_state >> 17;
        self.noise_state ^= self.noise_state << 5;
        (self.noise_state as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn next_sample(&mut self) -> f32 {
        if !self.active { return 0.0; }

        self.env *= self.decay_rate;
        if self.env < 0.001 {
            self.active = false;
        }

        // High-passed noise (simple one-pole HPF approximation)
        let n = self.noise();
        n * self.env * 0.55
    }
}

/// Snare: noise burst + sine body.
struct Snare {
    body_phase: f32,
    body_env: f32,
    noise_env: f32,
    noise_state: u32,
    active: bool,
}

impl Snare {
    fn new() -> Self {
        Self {
            body_phase: 0.0, body_env: 0.0, noise_env: 0.0,
            noise_state: 67890, active: false,
        }
    }

    fn trigger(&mut self) {
        self.body_phase = 0.0;
        self.body_env = 0.8;
        self.noise_env = 0.7;
        self.active = true;
    }

    fn noise(&mut self) -> f32 {
        self.noise_state ^= self.noise_state << 13;
        self.noise_state ^= self.noise_state >> 17;
        self.noise_state ^= self.noise_state << 5;
        (self.noise_state as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn next_sample(&mut self, sr: f32) -> f32 {
        if !self.active { return 0.0; }

        self.body_env *= 0.9995;
        self.noise_env *= 0.9990;

        let body = (self.body_phase * TAU).sin() * self.body_env;
        self.body_phase += 200.0 / sr;
        self.body_phase -= self.body_phase.floor();

        let noise = self.noise() * self.noise_env;

        if self.body_env < 0.001 && self.noise_env < 0.001 {
            self.active = false;
        }

        (body * 0.5 + noise * 0.6) * 0.9
    }
}

/// Clap: layered noise bursts.
struct Clap {
    env: f32,
    burst_count: u8,
    burst_timer: u32,
    noise_state: u32,
    active: bool,
}

impl Clap {
    fn new() -> Self {
        Self { env: 0.0, burst_count: 0, burst_timer: 0, noise_state: 11111, active: false }
    }

    fn trigger(&mut self) {
        self.env = 0.6;
        self.burst_count = 3;
        self.burst_timer = 0;
        self.active = true;
    }

    fn noise(&mut self) -> f32 {
        self.noise_state ^= self.noise_state << 13;
        self.noise_state ^= self.noise_state >> 17;
        self.noise_state ^= self.noise_state << 5;
        (self.noise_state as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn next_sample(&mut self) -> f32 {
        if !self.active { return 0.0; }

        self.burst_timer += 1;

        // Rapid repeated bursts for clap texture
        if self.burst_count > 0 && self.burst_timer % 400 == 0 {
            self.env = 0.5;
            self.burst_count -= 1;
        }

        self.env *= 0.9993;
        if self.env < 0.001 { self.active = false; }

        self.noise() * self.env * 0.6
    }
}

// ── Drum patterns (16-step) ─────────────────────────────────────────

/// Each pattern is a 16-step sequence. Bits: kick=0, snare=1, hihat=2, clap=3, open_hat=4
const TECHNO: [u8; 16] = [
    0b00101, // 1: kick + hat
    0b00100, // 2: hat
    0b00100, // 3: hat
    0b00100, // 4: hat
    0b00110, // 5: snare + hat
    0b00100, // 6: hat
    0b00100, // 7: hat
    0b10100, // 8: hat + open hat
    0b00101, // 9: kick + hat
    0b00100, // 10: hat
    0b00100, // 11: hat
    0b00100, // 12: hat
    0b01110, // 13: snare + hat + clap
    0b00100, // 14: hat
    0b00101, // 15: kick + hat
    0b10100, // 16: hat + open hat
];

const LOFI: [u8; 16] = [
    0b00001, // 1: kick
    0b00000, // 2:
    0b00100, // 3: hat
    0b00000, // 4:
    0b00010, // 5: snare
    0b00000, // 6:
    0b00100, // 7: hat
    0b00000, // 8:
    0b00001, // 9: kick
    0b00000, // 10:
    0b00100, // 11: hat
    0b00001, // 12: kick
    0b00010, // 13: snare
    0b00000, // 14:
    0b00100, // 15: hat
    0b00000, // 16:
];

const TRAP: [u8; 16] = [
    0b00001, // 1: kick
    0b00000, // 2:
    0b00100, // 3: hat
    0b00100, // 4: hat
    0b01010, // 5: snare + clap
    0b00100, // 6: hat
    0b00100, // 7: hat
    0b00100, // 8: hat
    0b00001, // 9: kick
    0b00100, // 10: hat
    0b00100, // 11: hat
    0b00100, // 12: hat
    0b01010, // 13: snare + clap
    0b00100, // 14: hat
    0b00101, // 15: kick + hat
    0b10100, // 16: hat + open hat
];

// ── Drum machine ────────────────────────────────────────────────────

pub struct DrumMachine {
    kick: Kick,
    snare: Snare,
    hihat: HiHat,
    clap: Clap,
    /// Current step (0..15)
    step: usize,
    /// Samples elapsed since last step
    sample_counter: u32,
    /// Samples per step (computed from BPM)
    samples_per_step: u32,
    pub bpm: f32,
    pub pattern: usize,
    pub playing: bool,
    pub volume: f32,
    sample_rate: f32,
}

impl DrumMachine {
    pub fn new(sample_rate: f32) -> Self {
        let bpm = 120.0;
        let samples_per_step = (sample_rate * 60.0 / bpm / 4.0) as u32; // 16th notes

        Self {
            kick: Kick::new(),
            snare: Snare::new(),
            hihat: HiHat::new(),
            clap: Clap::new(),
            step: 0,
            sample_counter: 0,
            samples_per_step,
            bpm,
            pattern: 0,
            playing: false,
            volume: 0.85,
            sample_rate,
        }
    }

    pub fn set_bpm(&mut self, bpm: f32) {
        self.bpm = bpm.clamp(60.0, 200.0);
        self.samples_per_step = (self.sample_rate * 60.0 / self.bpm / 4.0) as u32;
    }

    fn get_pattern(&self) -> &[u8; 16] {
        match self.pattern {
            0 => &TECHNO,
            1 => &LOFI,
            2 => &TRAP,
            _ => &TECHNO,
        }
    }

    /// Render drum audio into the buffer (additive).
    pub fn render(&mut self, buffer: &mut [f32]) {
        if !self.playing {
            return;
        }

        let pattern = *self.get_pattern();

        for sample in buffer.iter_mut() {
            // Check if it's time for a new step
            if self.sample_counter >= self.samples_per_step {
                self.sample_counter = 0;
                self.step = (self.step + 1) % 16;

                let triggers = pattern[self.step];
                if triggers & 0b00001 != 0 { self.kick.trigger(); }
                if triggers & 0b00010 != 0 { self.snare.trigger(); }
                if triggers & 0b00100 != 0 { self.hihat.trigger(false); }
                if triggers & 0b01000 != 0 { self.clap.trigger(); }
                if triggers & 0b10000 != 0 { self.hihat.trigger(true); }
            }
            self.sample_counter += 1;

            let drum_out = self.kick.next_sample(self.sample_rate)
                + self.snare.next_sample(self.sample_rate)
                + self.hihat.next_sample()
                + self.clap.next_sample();

            *sample += drum_out * self.volume;
        }
    }
}
