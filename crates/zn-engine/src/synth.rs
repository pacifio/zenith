use std::f32::consts::TAU;

/// Waveform type for oscillators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Sawtooth,
    Square,
    Triangle,
}

/// A single oscillator with PolyBLEP anti-aliasing for non-sine waveforms.
#[derive(Debug, Clone)]
pub struct Oscillator {
    pub waveform: Waveform,
    pub frequency: f32,
    phase: f32,
    pub amplitude: f32,
}

impl Oscillator {
    pub fn new(waveform: Waveform, frequency: f32) -> Self {
        Self {
            waveform,
            frequency,
            phase: 0.0,
            amplitude: 1.0,
        }
    }

    fn poly_blep(t: f32, dt: f32) -> f32 {
        if t < dt {
            let t = t / dt;
            2.0 * t - t * t - 1.0
        } else if t > 1.0 - dt {
            let t = (t - 1.0) / dt;
            t * t + 2.0 * t + 1.0
        } else {
            0.0
        }
    }

    pub fn next_sample(&mut self, sample_rate: f32) -> f32 {
        let dt = self.frequency / sample_rate;
        let sample = match self.waveform {
            Waveform::Sine => (self.phase * TAU).sin(),
            Waveform::Sawtooth => {
                let naive = 2.0 * self.phase - 1.0;
                naive - Self::poly_blep(self.phase, dt)
            }
            Waveform::Square => {
                let naive = if self.phase < 0.5 { 1.0 } else { -1.0 };
                naive + Self::poly_blep(self.phase, dt)
                    - Self::poly_blep((self.phase + 0.5) % 1.0, dt)
            }
            Waveform::Triangle => {
                4.0 * (self.phase - (self.phase + 0.5).floor()).abs() - 1.0
            }
        };

        self.phase += dt;
        self.phase -= self.phase.floor();

        sample * self.amplitude
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.frequency = freq;
    }

    pub fn reset_phase(&mut self) {
        self.phase = 0.0;
    }
}

// ── Supersaw: detuned unison oscillator bank ────────────────────────

/// Number of oscillators in the supersaw unison.
const UNISON_COUNT: usize = 5;

/// Supersaw oscillator: N detuned sawtooth oscillators mixed together.
/// Classic sound for techno leads, pads, and EDM stabs.
#[derive(Debug, Clone)]
pub struct SupersawOsc {
    oscs: [Oscillator; UNISON_COUNT],
    base_freq: f32,
    /// Detune spread in cents (0 = unison, 50 = wide, 100 = extreme)
    detune_cents: f32,
}

impl SupersawOsc {
    pub fn new(frequency: f32) -> Self {
        let mut s = Self {
            oscs: std::array::from_fn(|_| Oscillator::new(Waveform::Sawtooth, frequency)),
            base_freq: frequency,
            detune_cents: 15.0, // subtle default
        };
        s.spread_frequencies();
        // Stagger phases for immediate fullness (no slow build-up)
        for (i, osc) in s.oscs.iter_mut().enumerate() {
            osc.phase = i as f32 / UNISON_COUNT as f32;
        }
        s
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.base_freq = freq;
        self.spread_frequencies();
    }

    /// Set detune in cents (0..100). Called per audio buffer from gesture data.
    pub fn set_detune(&mut self, cents: f32) {
        self.detune_cents = cents.clamp(0.0, 100.0);
        self.spread_frequencies();
    }

    fn spread_frequencies(&mut self) {
        let n = UNISON_COUNT as f32;
        for (i, osc) in self.oscs.iter_mut().enumerate() {
            // Spread evenly from -detune to +detune
            let offset = if UNISON_COUNT == 1 {
                0.0
            } else {
                (i as f32 / (n - 1.0)) * 2.0 - 1.0 // -1..+1
            };
            let cents = offset * self.detune_cents;
            osc.frequency = self.base_freq * 2.0_f32.powf(cents / 1200.0);
        }
    }

    pub fn next_sample(&mut self, sample_rate: f32) -> f32 {
        let mut sum = 0.0_f32;
        for osc in &mut self.oscs {
            sum += osc.next_sample(sample_rate);
        }
        sum / (UNISON_COUNT as f32).sqrt() // normalize
    }

    pub fn reset_phases(&mut self) {
        for (i, osc) in self.oscs.iter_mut().enumerate() {
            osc.phase = i as f32 / UNISON_COUNT as f32;
        }
    }
}

// ── Sub-oscillator ──────────────────────────────────────────────────

/// Sub-oscillator: sine one octave below for weight.
#[derive(Debug, Clone)]
pub struct SubOsc {
    osc: Oscillator,
    pub mix: f32, // 0..1
}

impl SubOsc {
    pub fn new(frequency: f32) -> Self {
        Self {
            osc: Oscillator::new(Waveform::Sine, frequency * 0.5),
            mix: 0.3,
        }
    }

    pub fn set_frequency(&mut self, freq: f32) {
        self.osc.set_frequency(freq * 0.5);
    }

    pub fn next_sample(&mut self, sample_rate: f32) -> f32 {
        self.osc.next_sample(sample_rate) * self.mix
    }

    pub fn reset_phase(&mut self) {
        self.osc.reset_phase();
    }
}

// ── Tape saturation ─────────────────────────────────────────────────

/// Soft-clip saturation for analog warmth. Drive > 1 adds harmonic distortion.
pub fn tape_saturate(sample: f32, drive: f32) -> f32 {
    let x = sample * drive;
    // Hyperbolic tangent soft clip
    x.tanh()
}

// ── LFO ─────────────────────────────────────────────────────────────

/// Low-frequency oscillator for modulation (filter wobble, tremolo).
#[derive(Debug, Clone)]
pub struct Lfo {
    phase: f32,
    pub rate: f32,  // Hz
    pub depth: f32, // 0..1
}

impl Lfo {
    pub fn new(rate: f32, depth: f32) -> Self {
        Self {
            phase: 0.0,
            rate,
            depth,
        }
    }

    /// Returns modulation value in range -depth..+depth.
    pub fn next_value(&mut self, sample_rate: f32) -> f32 {
        let v = (self.phase * TAU).sin() * self.depth;
        self.phase += self.rate / sample_rate;
        self.phase -= self.phase.floor();
        v
    }

    /// Returns modulation as a unipolar 0..depth value (for filter cutoff).
    pub fn next_unipolar(&mut self, sample_rate: f32) -> f32 {
        let v = ((self.phase * TAU).sin() * 0.5 + 0.5) * self.depth;
        self.phase += self.rate / sample_rate;
        self.phase -= self.phase.floor();
        v
    }
}

// ── ADSR envelope ───────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeState {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub struct Envelope {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub state: EnvelopeState,
    level: f32,
}

impl Envelope {
    pub fn new(attack: f32, decay: f32, sustain: f32, release: f32) -> Self {
        Self {
            attack,
            decay,
            sustain,
            release,
            state: EnvelopeState::Idle,
            level: 0.0,
        }
    }

    /// Modern default: slightly slower attack for pad-like feel.
    pub fn default_preset() -> Self {
        Self::new(0.02, 0.15, 0.65, 0.4)
    }

    /// Punchy preset for techno stabs.
    pub fn stab_preset() -> Self {
        Self::new(0.003, 0.08, 0.0, 0.15)
    }

    /// Long pad preset for ambient/lofi.
    pub fn pad_preset() -> Self {
        Self::new(0.3, 0.5, 0.6, 1.2)
    }

    pub fn gate_on(&mut self) {
        self.state = EnvelopeState::Attack;
    }

    pub fn gate_off(&mut self) {
        if self.state != EnvelopeState::Idle {
            self.state = EnvelopeState::Release;
        }
    }

    pub fn is_idle(&self) -> bool {
        self.state == EnvelopeState::Idle
    }

    pub fn state(&self) -> EnvelopeState {
        self.state
    }

    pub fn next_amplitude(&mut self, sample_rate: f32) -> f32 {
        match self.state {
            EnvelopeState::Idle => {
                self.level = 0.0;
            }
            EnvelopeState::Attack => {
                let rate = if self.attack > 0.0 {
                    1.0 / (self.attack * sample_rate)
                } else {
                    1.0
                };
                self.level += rate;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.state = EnvelopeState::Decay;
                }
            }
            EnvelopeState::Decay => {
                let rate = if self.decay > 0.0 {
                    1.0 / (self.decay * sample_rate)
                } else {
                    1.0
                };
                self.level -= rate;
                if self.level <= self.sustain {
                    self.level = self.sustain;
                    self.state = EnvelopeState::Sustain;
                }
            }
            EnvelopeState::Sustain => {
                self.level = self.sustain;
            }
            EnvelopeState::Release => {
                let rate = if self.release > 0.0 {
                    self.level / (self.release * sample_rate)
                } else {
                    1.0
                };
                self.level -= rate;
                if self.level <= 0.001 {
                    self.level = 0.0;
                    self.state = EnvelopeState::Idle;
                }
            }
        }
        self.level
    }
}

/// Convert MIDI note number to frequency in Hz.
pub fn midi_to_freq(note: u8) -> f32 {
    440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0)
}

/// Convert frequency to nearest MIDI note number.
pub fn freq_to_nearest_midi(freq: f32) -> u8 {
    let note = 69.0 + 12.0 * (freq / 440.0).log2();
    (note.round() as u8).clamp(0, 127)
}

// ── Voice: supersaw + sub + saturation + portamento ─────────────────

/// A single synth voice with smooth frequency glide (portamento).
#[derive(Debug, Clone)]
pub struct Voice {
    pub supersaw: SupersawOsc,
    pub sub: SubOsc,
    pub envelope: Envelope,
    pub note: u8,
    pub velocity: u8,
    pub active: bool,
    pub drive: f32,
    age: u64,
    /// Portamento: current frequency glides toward target.
    current_freq: f32,
    target_freq: f32,
    /// Portamento speed: coefficient per sample (0.999 = slow, 0.99 = fast).
    porta_coeff: f32,
}

impl Voice {
    pub fn new() -> Self {
        Self {
            supersaw: SupersawOsc::new(440.0),
            sub: SubOsc::new(440.0),
            envelope: Envelope::default_preset(),
            note: 0,
            velocity: 0,
            active: false,
            drive: 1.3,
            age: 0,
            current_freq: 440.0,
            target_freq: 440.0,
            porta_coeff: 0.998, // ~30ms glide at 48kHz
        }
    }

    pub fn trigger(&mut self, note: u8, velocity: u8, _waveform: Waveform, age: u64) {
        let freq = midi_to_freq(note);
        self.note = note;
        self.velocity = velocity;
        self.target_freq = freq;
        // On fresh trigger, snap frequency (no glide from silence)
        if !self.active {
            self.current_freq = freq;
            self.supersaw.set_frequency(freq);
            self.supersaw.reset_phases();
            self.sub.set_frequency(freq);
            self.sub.reset_phase();
        }
        self.envelope.gate_on();
        self.active = true;
        self.age = age;
    }

    /// Smoothly glide to a new frequency without re-triggering the envelope.
    /// If the voice is in release state, retrigger the envelope so it doesn't fade to silence.
    pub fn glide_to(&mut self, freq: f32) {
        self.target_freq = freq;
        // Retrigger if voice was releasing — otherwise glide produces silence
        if self.envelope.state == EnvelopeState::Release || self.envelope.state == EnvelopeState::Idle {
            self.envelope.gate_on();
            self.active = true;
        }
    }

    /// Glide to a new note, updating the note number too.
    pub fn glide_to_note(&mut self, note: u8) {
        self.note = note;
        self.target_freq = midi_to_freq(note);
    }

    pub fn release(&mut self) {
        self.envelope.gate_off();
    }

    pub fn render(&mut self, buffer: &mut [f32], sample_rate: f32, detune_cents: f32) {
        if !self.active {
            return;
        }
        self.supersaw.set_detune(detune_cents);
        let vel_scale = self.velocity as f32 / 127.0;

        for sample in buffer.iter_mut() {
            // Portamento: glide current_freq toward target_freq
            self.current_freq =
                self.current_freq * self.porta_coeff + self.target_freq * (1.0 - self.porta_coeff);
            self.supersaw.set_frequency(self.current_freq);
            self.sub.set_frequency(self.current_freq);

            let env = self.envelope.next_amplitude(sample_rate);
            if self.envelope.is_idle() {
                self.active = false;
                return;
            }
            let saw = self.supersaw.next_sample(sample_rate);
            let sub = self.sub.next_sample(sample_rate);
            let raw = saw + sub;
            let saturated = tape_saturate(raw, self.drive);
            *sample += saturated * env * vel_scale;
        }
    }
}

/// Voice manager with fixed polyphony pool.
pub const MAX_VOICES: usize = 8;

pub struct VoiceManager {
    voices: [Voice; MAX_VOICES],
    age_counter: u64,
    pub waveform: Waveform,
    /// Supersaw detune in cents — updated from gesture data each buffer.
    pub detune_cents: f32,
    /// Tape drive amount.
    pub drive: f32,
    /// Sub-oscillator mix (0..1).
    pub sub_mix: f32,
    /// LFO for filter wobble.
    pub filter_lfo: Lfo,
}

impl VoiceManager {
    pub fn new() -> Self {
        Self {
            voices: std::array::from_fn(|_| Voice::new()),
            age_counter: 0,
            waveform: Waveform::Sawtooth, // default to saw for modern sound
            detune_cents: 15.0,
            drive: 1.3,
            sub_mix: 0.3,
            filter_lfo: Lfo::new(0.5, 0.3), // slow wobble
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) {
        self.note_on_with_waveform(note, velocity, self.waveform);
    }

    pub fn note_on_with_waveform(&mut self, note: u8, velocity: u8, waveform: Waveform) {
        self.age_counter += 1;

        if let Some(voice) = self.voices.iter_mut().find(|v| !v.active) {
            voice.drive = self.drive;
            voice.sub.mix = self.sub_mix;
            voice.trigger(note, velocity, waveform, self.age_counter);
            return;
        }

        if let Some(voice) = self.voices.iter_mut().min_by_key(|v| v.age) {
            voice.drive = self.drive;
            voice.sub.mix = self.sub_mix;
            voice.trigger(note, velocity, waveform, self.age_counter);
        }
    }

    /// Smoothly glide the currently playing chord to new frequencies.
    /// If the number of notes differs, adds/removes voices as needed.
    /// This is the core of the smooth grid transition system.
    pub fn glide_chord(&mut self, freqs: &[f32], velocity: u8) {
        // Collect indices of currently active voices, sorted by note for stable pairing
        let mut active_indices: Vec<usize> = (0..MAX_VOICES)
            .filter(|&i| self.voices[i].active)
            .collect();
        active_indices.sort_by(|&a, &b| {
            self.voices[a]
                .current_freq
                .partial_cmp(&self.voices[b].current_freq)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut sorted_freqs: Vec<f32> = freqs.to_vec();
        sorted_freqs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let n_active = active_indices.len();
        let n_target = sorted_freqs.len();

        // Pair existing voices with target freqs (glide them)
        let n_glide = n_active.min(n_target);
        for i in 0..n_glide {
            let voice = &mut self.voices[active_indices[i]];
            voice.glide_to(sorted_freqs[i]);
            voice.velocity = velocity;
        }

        // If we need more voices than currently active, trigger new ones
        if n_target > n_active {
            for &freq in &sorted_freqs[n_glide..] {
                self.age_counter += 1;
                let note = freq_to_nearest_midi(freq);
                if let Some(voice) = self.voices.iter_mut().find(|v| !v.active) {
                    voice.drive = self.drive;
                    voice.sub.mix = self.sub_mix;
                    voice.trigger(note, velocity, self.waveform, self.age_counter);
                    voice.target_freq = freq;
                    voice.current_freq = freq;
                }
            }
        }

        // If we have more active voices than target, release extras
        if n_active > n_target {
            for &idx in &active_indices[n_glide..] {
                self.voices[idx].release();
            }
        }
    }

    pub fn note_off(&mut self, note: u8) {
        for voice in &mut self.voices {
            if voice.active && voice.note == note {
                voice.release();
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        for voice in &mut self.voices {
            if voice.active {
                voice.release();
            }
        }
    }

    /// Render all active voices into the buffer (mono).
    pub fn render(&mut self, buffer: &mut [f32], sample_rate: f32) {
        for s in buffer.iter_mut() {
            *s = 0.0;
        }

        let detune = self.detune_cents;
        let mut active_count = 0u32;
        for voice in &mut self.voices {
            if voice.active {
                active_count += 1;
                voice.render(buffer, sample_rate, detune);
            }
        }

        // Headroom scaling
        if active_count > 1 {
            let scale = 1.0 / (active_count as f32).sqrt();
            for s in buffer.iter_mut() {
                *s *= scale;
            }
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_oscillator_frequency() {
        let mut osc = Oscillator::new(Waveform::Sine, 440.0);
        let sample_rate = 48000.0;
        let samples_per_cycle = (sample_rate / 440.0) as usize;

        let mut samples = Vec::new();
        for _ in 0..samples_per_cycle * 2 {
            samples.push(osc.next_sample(sample_rate));
        }

        let crossings: usize = samples
            .windows(2)
            .filter(|w| w[0] >= 0.0 && w[1] < 0.0)
            .count();

        assert!(crossings == 2, "Expected 2 zero crossings, got {crossings}");
    }

    #[test]
    fn test_adsr_envelope() {
        let mut env = Envelope::new(0.01, 0.1, 0.7, 0.3);
        let sr = 48000.0;

        assert!(env.is_idle());
        env.gate_on();

        let mut max_level = 0.0_f32;
        for _ in 0..(0.01 * sr as f64) as usize + 10 {
            let amp = env.next_amplitude(sr);
            max_level = max_level.max(amp);
        }
        assert!(max_level >= 0.99, "Attack should reach ~1.0, got {max_level}");

        for _ in 0..(0.15 * sr as f64) as usize {
            env.next_amplitude(sr);
        }
        let sustain_level = env.next_amplitude(sr);
        assert!(
            (sustain_level - 0.7).abs() < 0.01,
            "Sustain should be ~0.7, got {sustain_level}"
        );

        env.gate_off();
        for _ in 0..(2.0 * sr as f64) as usize {
            env.next_amplitude(sr);
        }
        assert!(env.is_idle(), "Envelope should be idle after release");
    }

    #[test]
    fn test_midi_to_freq() {
        assert!((midi_to_freq(69) - 440.0).abs() < 0.01);
        assert!((midi_to_freq(60) - 261.63).abs() < 0.1);
        assert!((midi_to_freq(81) - 880.0).abs() < 0.1);
    }

    #[test]
    fn test_supersaw() {
        let mut ss = SupersawOsc::new(440.0);
        ss.set_detune(30.0);
        let mut max_val = 0.0_f32;
        for _ in 0..1000 {
            let s = ss.next_sample(48000.0);
            max_val = max_val.max(s.abs());
            assert!(s.is_finite());
        }
        assert!(max_val > 0.1, "Supersaw should produce audible output");
    }

    #[test]
    fn test_tape_saturate() {
        assert!((tape_saturate(0.0, 1.0)).abs() < 1e-6);
        // Loud input gets clipped
        let sat = tape_saturate(3.0, 2.0);
        assert!(sat < 1.0, "Saturation should soft-clip, got {sat}");
        assert!(sat > 0.9);
    }

    #[test]
    fn test_voice_manager_polyphony() {
        let mut vm = VoiceManager::new();

        for i in 0..10u8 {
            vm.note_on(60 + i, 100);
        }

        assert_eq!(vm.active_voice_count(), MAX_VOICES);
    }

    #[test]
    fn test_voice_render_no_panic() {
        let mut vm = VoiceManager::new();
        vm.note_on(60, 100);

        let mut buffer = [0.0_f32; 256];
        vm.render(&mut buffer, 48000.0);

        let max_val = buffer.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
        assert!(max_val > 0.0, "Rendered buffer should have audio content");
    }
}
