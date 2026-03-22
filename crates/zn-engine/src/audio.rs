use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering},
    Arc,
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Stream, StreamConfig};
use crossbeam::queue::ArrayQueue;
use tracing::{info, warn};

use crate::arp::{ArpDivision, ArpPattern, Arpeggiator};
use crate::drums::DrumMachine;
use crate::fx::{BiquadLpf, Chorus, DelayLine, Limiter, SimpleReverb, StereoWidener, StrikeImpact, Tremolo};
use crate::synth::{Lfo, VoiceManager, Waveform};

/// Max notes in a chord for the fixed-size GlideChord command.
pub const MAX_CHORD_NOTES: usize = 6;

/// Commands sent from the control thread to the audio callback.
#[derive(Debug, Clone)]
pub enum AudioCommand {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
    AllNotesOff,
    SetWaveform(Waveform),
    /// Smoothly glide all active voices to new frequencies (no re-trigger).
    /// This is used for continuous hand position → chord morphing.
    GlideChord {
        freqs: [f32; MAX_CHORD_NOTES],
        num_notes: u8,
        velocity: u8,
    },
}

/// Lock-free command queue for the audio thread.
pub struct AudioCommandQueue {
    queue: ArrayQueue<AudioCommand>,
}

impl AudioCommandQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            queue: ArrayQueue::new(capacity),
        }
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.queue.push(cmd);
    }

    fn drain_into(&self, buf: &mut Vec<AudioCommand>) {
        buf.clear();
        while let Some(cmd) = self.queue.pop() {
            buf.push(cmd);
        }
    }
}

/// Shared continuous parameters — updated every frame from gesture data,
/// read every audio buffer cycle.
pub struct SharedParams {
    pub master_volume: AtomicU32,
    /// Filter cutoff in Hz (200..12000), controlled by wrist flexion.
    pub filter_cutoff: AtomicU32,
    /// Filter resonance (0.3..4.0).
    pub filter_resonance: AtomicU32,
    /// Supersaw detune in cents (0..80), controlled by wrist deviation.
    pub detune_cents: AtomicU32,
    /// Hand distance (0..1), controls reverb wet + dynamics.
    pub hand_distance: AtomicU32,
    /// LFO rate in Hz (0.1..8.0).
    pub lfo_rate: AtomicU32,
    /// Tape drive (1.0..3.0).
    pub drive: AtomicU32,
    /// Sub-oscillator mix (0..1).
    pub sub_mix: AtomicU32,
    /// Strike intensity (0..1). Decayed envelope from hand punch gesture.
    pub strike: AtomicU32,
    /// Per-finger controls (0=off, 1=full effect). Inverted from curl.
    pub finger_index: AtomicU32,  // → filter sweep
    pub finger_middle: AtomicU32, // → chorus
    pub finger_ring: AtomicU32,   // → tremolo
    pub finger_pinky: AtomicU32,  // → stereo width
    /// Drums on/off.
    pub drums_on: AtomicBool,
    /// Drum BPM.
    pub drum_bpm: AtomicU32,
    /// Drum pattern (0=techno, 1=lofi, 2=trap).
    pub drum_pattern: AtomicU8,
    /// Arpeggiator on/off.
    pub arp_on: AtomicBool,
    /// Arpeggiator pattern (0=up, 1=down, 2=updown, 3=random).
    pub arp_pattern: AtomicU8,
    /// Arpeggiator division (0=1/4, 1=1/8, 2=1/16, 3=1/8T).
    pub arp_division: AtomicU8,
    /// Generative mode on/off.
    pub gen_on: AtomicBool,
    /// Generative tension (0=consonant, 1=adventurous).
    pub gen_tension: AtomicU32,
    /// Beats per chord change in generative mode.
    pub gen_beats_per_chord: AtomicU32,
    /// Precomputed chord frequencies for each scale degree (set by bridge loop).
    /// Layout: degree 0 starts at index 0, degree 1 at index MAX_CHORD_NOTES, etc.
    /// Each degree has up to MAX_CHORD_NOTES frequencies.
    pub gen_degree_freqs: [AtomicU32; 7 * MAX_CHORD_NOTES],
    /// Number of notes per degree.
    pub gen_degree_num_notes: [AtomicU8; 7],
    /// Number of scale degrees.
    pub gen_num_degrees: AtomicU8,
}

impl SharedParams {
    pub fn new() -> Self {
        Self {
            master_volume: AtomicU32::new(0.7_f32.to_bits()),
            filter_cutoff: AtomicU32::new(4000.0_f32.to_bits()),
            filter_resonance: AtomicU32::new(0.707_f32.to_bits()),
            detune_cents: AtomicU32::new(15.0_f32.to_bits()),
            hand_distance: AtomicU32::new(0.5_f32.to_bits()),
            lfo_rate: AtomicU32::new(0.5_f32.to_bits()),
            drive: AtomicU32::new(1.3_f32.to_bits()),
            sub_mix: AtomicU32::new(0.3_f32.to_bits()),
            strike: AtomicU32::new(0.0_f32.to_bits()),
            finger_index: AtomicU32::new(0.0_f32.to_bits()),
            finger_middle: AtomicU32::new(0.0_f32.to_bits()),
            finger_ring: AtomicU32::new(0.0_f32.to_bits()),
            finger_pinky: AtomicU32::new(0.0_f32.to_bits()),
            drums_on: AtomicBool::new(false),
            drum_bpm: AtomicU32::new(120.0_f32.to_bits()),
            drum_pattern: AtomicU8::new(0),
            arp_on: AtomicBool::new(false),
            arp_pattern: AtomicU8::new(0),
            arp_division: AtomicU8::new(1), // default 1/8
            gen_on: AtomicBool::new(false),
            gen_tension: AtomicU32::new(0.3_f32.to_bits()),
            gen_beats_per_chord: AtomicU32::new(4.0_f32.to_bits()),
            gen_degree_freqs: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            gen_degree_num_notes: std::array::from_fn(|_| AtomicU8::new(0)),
            gen_num_degrees: AtomicU8::new(7),
        }
    }

    pub fn load_f32(a: &AtomicU32) -> f32 {
        f32::from_bits(a.load(Ordering::Relaxed))
    }

    pub fn store_f32(a: &AtomicU32, v: f32) {
        a.store(v.to_bits(), Ordering::Relaxed);
    }

    pub fn get_master_volume(&self) -> f32 {
        Self::load_f32(&self.master_volume)
    }

    pub fn set_master_volume(&self, vol: f32) {
        Self::store_f32(&self.master_volume, vol);
    }
}

impl Default for SharedParams {
    fn default() -> Self {
        Self::new()
    }
}

/// The audio engine that owns the cpal stream.
pub struct AudioEngine {
    _stream: Stream,
    pub commands: Arc<AudioCommandQueue>,
    pub params: Arc<SharedParams>,
    pub sample_rate: u32,
}

impl AudioEngine {
    pub fn new() -> anyhow::Result<Self> {
        Self::with_waveform(Waveform::Sawtooth) // modern default
    }

    pub fn with_waveform(waveform: Waveform) -> anyhow::Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow::anyhow!("No audio output device found"))?;

        if let Ok(desc) = device.description() {
            info!("Audio device: {}", desc.name());
        }

        let sample_rate = 48000u32;
        let buffer_size = 256u32;

        let config = StreamConfig {
            channels: 2,
            sample_rate,
            buffer_size: BufferSize::Fixed(buffer_size),
        };

        let commands = Arc::new(AudioCommandQueue::new(256));
        let commands_clone = Arc::clone(&commands);

        let params = Arc::new(SharedParams::new());
        let params_clone = Arc::clone(&params);

        let mut voice_manager = VoiceManager::new();
        voice_manager.waveform = waveform;
        let sr = sample_rate as f32;

        let mut mono_buf = vec![0.0_f32; 2048];
        let mut cmd_buf = Vec::with_capacity(64);

        // Effects chain (owned by the audio callback)
        let mut lpf_l = BiquadLpf::new(4000.0, 0.707, sr);
        let mut lpf_r = BiquadLpf::new(4000.0, 0.707, sr);
        let mut reverb = SimpleReverb::new(sr);
        let mut limiter_l = Limiter::new(-1.0, sr);
        let mut limiter_r = Limiter::new(-1.0, sr);
        let mut filter_lfo = Lfo::new(0.5, 0.15);
        let mut delay = DelayLine::new(1000.0, sr);
        let mut chorus_l = Chorus::new(sr);
        let mut chorus_r = Chorus::new(sr);
        // Offset the right chorus LFO for stereo spread
        chorus_r.lfo_phase = 0.5;
        let mut tremolo = Tremolo::new();
        let mut widener = StereoWidener::new(sr);
        let mut drums = DrumMachine::new(sr);
        let mut arp = Arpeggiator::new();
        let mut strike_fx = StrikeImpact::new();

        let stream = device.build_output_stream(
            &config,
            move |data: &mut [f32], _info: &cpal::OutputCallbackInfo| {
                let num_frames = data.len() / 2;

                // Read arp state
                let arp_enabled = params_clone.arp_on.load(Ordering::Relaxed);
                let arp_pat = params_clone.arp_pattern.load(Ordering::Relaxed);
                let arp_div = params_clone.arp_division.load(Ordering::Relaxed);
                arp.enabled = arp_enabled;
                arp.pattern = ArpPattern::ALL.get(arp_pat as usize).copied().unwrap_or(ArpPattern::Up);
                arp.division = ArpDivision::ALL.get(arp_div as usize).copied().unwrap_or(ArpDivision::Eighth);

                // Process commands
                commands_clone.drain_into(&mut cmd_buf);
                for cmd in cmd_buf.drain(..) {
                    match cmd {
                        AudioCommand::NoteOn { note, velocity } => {
                            voice_manager.note_on(note, velocity);
                        }
                        AudioCommand::NoteOff { note } => {
                            voice_manager.note_off(note);
                        }
                        AudioCommand::AllNotesOff => {
                            voice_manager.all_notes_off();
                            arp.set_chord(&[]); // clear notes so arp stops triggering
                            arp.reset();
                        }
                        AudioCommand::SetWaveform(wf) => {
                            voice_manager.waveform = wf;
                        }
                        AudioCommand::GlideChord {
                            freqs,
                            num_notes,
                            velocity,
                        } => {
                            let n = num_notes as usize;
                            if arp_enabled {
                                // Feed chord to arpeggiator instead of playing all at once
                                arp.set_chord(&freqs[..n]);
                                arp.velocity = velocity;
                            } else {
                                voice_manager.glide_chord(&freqs[..n], velocity);
                            }
                        }
                    }
                }

                // Read continuous params
                let master_vol = SharedParams::load_f32(&params_clone.master_volume);
                let cutoff = SharedParams::load_f32(&params_clone.filter_cutoff);
                let resonance = SharedParams::load_f32(&params_clone.filter_resonance);
                let detune = SharedParams::load_f32(&params_clone.detune_cents);
                let hand_dist = SharedParams::load_f32(&params_clone.hand_distance);
                let lfo_rate = SharedParams::load_f32(&params_clone.lfo_rate);
                let drive = SharedParams::load_f32(&params_clone.drive);
                let sub_mix = SharedParams::load_f32(&params_clone.sub_mix);
                let strike = SharedParams::load_f32(&params_clone.strike);
                strike_fx.update_trigger(strike);

                // Per-finger controls (0=off, 1=full effect)
                // Dead zone: values below threshold treated as 0 (finger tracking noise rejection)
                let deadzone = |v: f32| -> f32 {
                    if v < 0.25 { 0.0 } else { (v - 0.25) / 0.75 }
                };
                let f_index = deadzone(SharedParams::load_f32(&params_clone.finger_index));
                let f_middle = deadzone(SharedParams::load_f32(&params_clone.finger_middle));
                let f_ring = deadzone(SharedParams::load_f32(&params_clone.finger_ring));
                let f_pinky = deadzone(SharedParams::load_f32(&params_clone.finger_pinky));

                // Apply params to voice manager
                // Strike boosts detune + drive for a punchy percussive accent
                voice_manager.detune_cents = detune + strike * 30.0;
                voice_manager.drive = drive + strike * 1.5;
                voice_manager.sub_mix = sub_mix;
                filter_lfo.rate = lfo_rate;

                // Reverb wet from hand distance
                let reverb_wet = (hand_dist.clamp(0.0, 1.0) * 0.4).clamp(0.0, 0.5);
                reverb.set_mix(reverb_wet);

                // Finger effects:
                // Index → dramatic filter sweep (handled in cutoff calc below)
                // Middle → chorus depth (thick Weeknd-style doubling)
                chorus_l.mix = f_middle * 0.7;
                chorus_r.mix = f_middle * 0.7;
                chorus_l.depth = 10.0 + f_middle * 30.0;
                chorus_r.depth = 10.0 + f_middle * 30.0;

                // Ring → tremolo (pulsating volume, hypnotic movement)
                tremolo.depth = f_ring * 0.8;
                tremolo.rate = 3.0 + f_ring * 5.0; // 3–8 Hz

                // Pinky → stereo width (Haas effect widening)
                widener.width = f_pinky;

                // Delay: always subtle background, not finger-controlled
                delay.set_mix(0.0);
                delay.set_feedback(0.35);

                // Hand distance now only controls reverb (set above), not volume.
                // This prevents unexpected volume drops when hand is far from camera.

                // Update drums
                let drums_on = params_clone.drums_on.load(Ordering::Relaxed);
                let drum_bpm = SharedParams::load_f32(&params_clone.drum_bpm);
                let drum_pattern = params_clone.drum_pattern.load(Ordering::Relaxed) as usize;
                drums.playing = drums_on;
                drums.set_bpm(drum_bpm);
                drums.pattern = drum_pattern;

                // Tick arpeggiator (synced to drum BPM)
                arp.set_bpm(drum_bpm, sr);
                for _ in 0..num_frames {
                    if let Some(freq) = arp.tick() {
                        voice_manager.glide_chord(&[freq], arp.velocity);
                    }
                }

                // Render voices to mono
                let mono = &mut mono_buf[..num_frames];
                voice_manager.render(mono, sr);

                // Render drums into same buffer (additive)
                drums.render(mono);

                // Set filter coefficients ONCE per buffer (not per-sample — biquad
                // coefficient changes per-sample cause instability/artifacts)
                let lfo_mod = filter_lfo.next_unipolar(sr);
                // Strike opens the filter wide (bright percussive accent)
                let strike_cutoff_boost = strike * 10000.0;
                let base_cutoff = (cutoff * (1.0 + lfo_mod) + strike_cutoff_boost).clamp(200.0, 16000.0);
                let final_cutoff = if f_index > 0.0 {
                    let finger_cutoff = 200.0 * (12000.0 / 200.0_f32).powf(f_index);
                    base_cutoff.max(finger_cutoff)
                } else {
                    base_cutoff
                };
                // Clamp resonance to safe range (>2.0 causes self-oscillation whine)
                let safe_reso = resonance.clamp(0.5, 1.8);
                lpf_l.set_params(final_cutoff, safe_reso, sr);
                lpf_r.set_params(final_cutoff, safe_reso, sr);

                // FX chain: voices → filter (index) → chorus (middle) → tremolo (ring) → delay → reverb → widener (pinky) → limiter
                for (i, frame) in data.chunks_exact_mut(2).enumerate() {
                    let dry = mono[i];

                    // Strike impact sound (sub drop + noise burst)
                    let impact = strike_fx.process(sr);
                    let dry = dry + impact;

                    // 1. Filter (index finger sweeps dramatically)
                    let filtered = lpf_l.process(dry);

                    // 2. Chorus (middle finger — thick Weeknd doubling)
                    let chorus_out_l = chorus_l.process(filtered, sr);
                    let chorus_out_r = chorus_r.process(filtered, sr);

                    // 3. Tremolo (ring finger — pulsating movement)
                    let trem_l = tremolo.process(chorus_out_l, sr);
                    let trem_r = tremolo.process(chorus_out_r, sr);

                    // 4. Subtle delay (always-on ambient tail)
                    let delay_out = delay.process((trem_l + trem_r) * 0.5);
                    let dl = trem_l + delay_out * 0.15;
                    let dr = trem_r + delay_out * 0.15;

                    // 5. Reverb (hand distance)
                    let rev = reverb.process((dl + dr) * 0.5);
                    let wet_l = dl * (1.0 - reverb_wet) + rev * reverb_wet;
                    let wet_r = dr * (1.0 - reverb_wet) + rev * reverb_wet;

                    // 6. Stereo widener (pinky — Haas effect)
                    let (wide_l, wide_r) = widener.process((wet_l + wet_r) * 0.5, sr);

                    // Blend: at width=0, use original stereo; at width=1, use widened
                    let blend_l = wet_l * (1.0 - f_pinky) + wide_l * f_pinky;
                    let blend_r = wet_r * (1.0 - f_pinky) + wide_r * f_pinky;

                    // 7. Limiter + master + NaN guard
                    let out_l = limiter_l.process(blend_l * master_vol);
                    let out_r = limiter_r.process(blend_r * master_vol);
                    // If any effect in the chain produced NaN/Inf, output silence
                    // and reset all filters to recover
                    if !out_l.is_finite() || !out_r.is_finite() {
                        frame[0] = 0.0;
                        frame[1] = 0.0;
                        lpf_l.reset();
                        lpf_r.reset();
                        limiter_l.reset();
                        limiter_r.reset();
                    } else {
                        frame[0] = out_l;
                        frame[1] = out_r;
                    }
                }
            },
            move |err| {
                warn!("Audio stream error: {err}");
            },
            None,
        )?;

        stream.play()?;
        info!("Audio stream started: {sample_rate}Hz, {buffer_size} samples, stereo");

        Ok(Self {
            _stream: stream,
            commands,
            params,
            sample_rate,
        })
    }

    // ── Convenience methods ─────────────────────────────────────

    pub fn note_on(&self, note: u8, velocity: u8) {
        self.commands.send(AudioCommand::NoteOn { note, velocity });
    }

    pub fn note_off(&self, note: u8) {
        self.commands.send(AudioCommand::NoteOff { note });
    }

    pub fn chord_on(&self, notes: &[u8], velocity: u8) {
        for &note in notes {
            self.note_on(note, velocity);
        }
    }

    pub fn chord_off(&self, notes: &[u8]) {
        for &note in notes {
            self.note_off(note);
        }
    }

    pub fn all_notes_off(&self) {
        self.commands.send(AudioCommand::AllNotesOff);
    }

    pub fn set_waveform(&self, wf: Waveform) {
        self.commands.send(AudioCommand::SetWaveform(wf));
    }

    /// Smoothly glide active voices to new chord frequencies.
    pub fn glide_chord(&self, freqs: &[f32], velocity: u8) {
        let mut arr = [0.0_f32; MAX_CHORD_NOTES];
        let n = freqs.len().min(MAX_CHORD_NOTES);
        arr[..n].copy_from_slice(&freqs[..n]);
        self.commands.send(AudioCommand::GlideChord {
            freqs: arr,
            num_notes: n as u8,
            velocity,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_shared_params_defaults() {
        let p = SharedParams::new();
        assert!((p.get_master_volume() - 0.7).abs() < 0.01);
    }

    #[test]
    fn test_command_queue() {
        let q = AudioCommandQueue::new(16);
        q.send(AudioCommand::NoteOn { note: 60, velocity: 100 });
        q.send(AudioCommand::NoteOn { note: 64, velocity: 100 });
        q.send(AudioCommand::NoteOn { note: 67, velocity: 100 });

        let mut buf = Vec::new();
        q.drain_into(&mut buf);
        assert_eq!(buf.len(), 3);
    }

    #[test]
    #[ignore]
    fn test_sine_beep() {
        let engine = AudioEngine::new().expect("Failed to create audio engine");
        engine.chord_on(&[60, 64, 67], 100);
        thread::sleep(Duration::from_millis(500));
        engine.chord_off(&[60, 64, 67]);
        thread::sleep(Duration::from_millis(500));
        println!("Chord test complete — did you hear C major?");
    }

    #[test]
    fn test_audio_engine_lifecycle() {
        let engine = AudioEngine::new();
        if engine.is_err() {
            eprintln!("Skipping audio test: no audio device available");
            return;
        }
        let engine = engine.unwrap();

        engine.chord_on(&[60, 64, 67], 100);
        thread::sleep(Duration::from_millis(100));
        engine.chord_off(&[60, 64, 67]);
        thread::sleep(Duration::from_millis(100));
        drop(engine);
    }
}
