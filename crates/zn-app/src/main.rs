use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tracing::{error, info};
use tracing_subscriber::EnvFilter;

use zn_bridge::protocol::GesturePacket;
use zn_bridge::receiver::{ConnectionState, GestureReceiver};
use zn_engine::audio::AudioEngine;
use zn_engine::audio::SharedParams;
use zn_engine::expression::GestureType;
use zn_engine::theory::ContinuousMapper;
use zn_ui::app::{ExpressionSnapshot, UiState, ZenithApp};

// ── Chord looper ───────────────────────────────────────────────────

#[derive(Clone)]
struct RecordedChord {
    time_ms: u64,
    freqs: Vec<f32>,
    notes: Vec<u8>,
    velocity: u8,
}

struct ChordLooper {
    recording: Vec<RecordedChord>,
    record_start: Option<Instant>,
    duration_ms: u64,
    playback_start: Option<Instant>,
    last_played_index: Option<usize>,
}

impl ChordLooper {
    fn new() -> Self {
        Self {
            recording: Vec::new(),
            record_start: None,
            duration_ms: 0,
            playback_start: None,
            last_played_index: None,
        }
    }

    fn start_recording(&mut self) {
        self.recording.clear();
        self.record_start = Some(Instant::now());
        self.duration_ms = 0;
        self.playback_start = None;
        self.last_played_index = None;
    }

    fn stop_recording(&mut self) {
        if let Some(start) = self.record_start.take() {
            self.duration_ms = start.elapsed().as_millis() as u64;
        }
    }

    fn record_chord(&mut self, freqs: Vec<f32>, notes: Vec<u8>, velocity: u8) {
        if let Some(start) = &self.record_start {
            let time_ms = start.elapsed().as_millis() as u64;
            self.recording.push(RecordedChord {
                time_ms,
                freqs,
                notes,
                velocity,
            });
        }
    }

    fn has_recording(&self) -> bool {
        !self.recording.is_empty()
    }

    fn duration_secs(&self) -> f32 {
        self.duration_ms as f32 / 1000.0
    }

    fn start_playback(&mut self) {
        self.playback_start = Some(Instant::now());
        self.last_played_index = None;
    }

    fn stop_playback(&mut self) {
        self.playback_start = None;
        self.last_played_index = None;
    }

    /// Tick the looper. Returns Some(chord) if a new chord should be triggered.
    fn tick_playback(&mut self) -> Option<&RecordedChord> {
        let start = self.playback_start.as_ref()?;
        if self.recording.is_empty() || self.duration_ms == 0 {
            return None;
        }

        let elapsed_ms = start.elapsed().as_millis() as u64;
        let position_ms = elapsed_ms % self.duration_ms;

        // Find which chord should be playing at this position
        let mut target_index = 0;
        for (i, chord) in self.recording.iter().enumerate() {
            if chord.time_ms <= position_ms {
                target_index = i;
            } else {
                break;
            }
        }

        // Only trigger if index changed (avoid re-triggering same chord)
        if self.last_played_index != Some(target_index) {
            self.last_played_index = Some(target_index);
            Some(&self.recording[target_index])
        } else {
            None
        }
    }

    fn playback_position_pct(&self) -> f32 {
        if let Some(start) = &self.playback_start {
            if self.duration_ms > 0 {
                let elapsed = start.elapsed().as_millis() as u64;
                (elapsed % self.duration_ms) as f32 / self.duration_ms as f32
            } else {
                0.0
            }
        } else {
            0.0
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    info!("Zenith v0.1.0");

    let ui_state = Arc::new(Mutex::new(UiState::default()));

    let audio = match AudioEngine::new() {
        Ok(engine) => {
            info!("Audio engine started");
            Some(Arc::new(engine))
        }
        Err(e) => {
            error!("Failed to start audio engine: {e}");
            None
        }
    };

    let ui_state_bridge = Arc::clone(&ui_state);
    let audio_for_bridge = audio.clone();
    let _bridge_thread = thread::spawn(move || {
        bridge_loop(ui_state_bridge, audio_for_bridge);
    });

    if let Err(e) = ZenithApp::run(Arc::clone(&ui_state)) {
        error!("UI error: {e}");
    }

    info!("Zenith shutting down");
}

// ── Position stabilizer ────────────────────────────────────────────

struct PositionStabilizer {
    smooth_x: f32,
    smooth_y: f32,
    alpha: f32,
    initialized: bool,
}

impl PositionStabilizer {
    fn new(alpha: f32) -> Self {
        Self {
            smooth_x: 0.5,
            smooth_y: 0.5,
            alpha,
            initialized: false,
        }
    }

    fn update(&mut self, raw_x: f32, raw_y: f32) -> (f32, f32) {
        if !self.initialized {
            // Snap to first position instead of slowly drifting from center
            self.smooth_x = raw_x;
            self.smooth_y = raw_y;
            self.initialized = true;
        } else {
            self.smooth_x += (raw_x - self.smooth_x) * self.alpha;
            self.smooth_y += (raw_y - self.smooth_y) * self.alpha;
        }
        (self.smooth_x, self.smooth_y)
    }

    fn reset(&mut self) {
        self.smooth_x = 0.5;
        self.smooth_y = 0.5;
        self.initialized = false;
    }
}

/// Rescale palm coordinates from the typical hand range (~0.15..0.85) to full 0..1.
/// Hands rarely reach the very edges of the webcam frame.
fn rescale_palm(v: f32, min: f32, max: f32) -> f32 {
    ((v - min) / (max - min)).clamp(0.0, 1.0)
}

// ── Bridge loop ─────────────────────────────────────────────────────

fn bridge_loop(ui_state: Arc<Mutex<UiState>>, audio: Option<Arc<AudioEngine>>) {
    let mut receiver = match GestureReceiver::new(9000) {
        Ok(r) => r,
        Err(e) => {
            error!("Failed to start gesture receiver: {e}");
            return;
        }
    };

    let mut chord_active = false;
    let mut current_degree: Option<usize> = None;
    let mut current_octave: Option<u8> = None;
    let mut hand_packets: [Option<GesturePacket>; 2] = [None, None];
    let mut stabilizer = PositionStabilizer::new(0.15);
    let mut hand_lost_frames: u32 = 0;
    let mut strike_envelope: f32 = 0.0;
    let mut prev_palm_x: f32 = 0.5;
    let mut prev_palm_y: f32 = 0.5;
    let mut looper = ChordLooper::new();
    let mut was_recording = false;
    let mut was_loop_playing = false;
    const HAND_LOST_GRACE: u32 = 15; // ~75ms at 5ms loop = don't kill sound on brief tracking drops

    // Build initial mapper from UI state
    let mut mapper = {
        let s = ui_state.lock().unwrap();
        ContinuousMapper::new(
            s.grid.key,
            s.grid.scale.clone(),
            2,
            4,
            s.chord_mode,
        )
    };

    loop {
        receiver.poll();

        let status = match receiver.state {
            ConnectionState::Connected => "Connected".to_string(),
            ConnectionState::HandLost => "Hand lost".to_string(),
            ConnectionState::WaitingForVision => "Waiting for vision...".to_string(),
        };

        // Collect latest packet
        if let Some(pkt) = receiver.latest() {
            if pkt.active {
                let id = (pkt.hand_id as usize).min(1);
                hand_packets[id] = Some(pkt.clone());
                hand_lost_frames = 0;
            } else {
                // Don't immediately kill — use grace period
                hand_lost_frames += 1;
                if hand_lost_frames > HAND_LOST_GRACE {
                    hand_packets = [None, None];
                }
            }
        }

        // Sync mapper with UI state (key/scale/octave/chord_mode changes)
        if let Ok(s) = ui_state.lock() {
            if s.grid.key != mapper.key || s.grid.scale != mapper.scale || s.chord_mode != mapper.chord_mode {
                mapper = ContinuousMapper::new(
                    s.grid.key,
                    s.grid.scale.clone(),
                    2,
                    4,
                    s.chord_mode,
                );
            }
        }

        // ── Looper state management ─────────────────────────────────
        {
            let (is_recording, is_loop_playing) = if let Ok(s) = ui_state.lock() {
                (s.recording, s.loop_playing)
            } else {
                (false, false)
            };

            // Handle recording start/stop transitions
            if is_recording && !was_recording {
                looper.start_recording();
                info!("Recording started");
            } else if !is_recording && was_recording {
                looper.stop_recording();
                info!("Recording stopped: {:.1}s, {} chords", looper.duration_secs(), looper.recording.len());
                if let Ok(mut s) = ui_state.lock() {
                    s.has_recording = looper.has_recording();
                    s.recording_length_secs = looper.duration_secs();
                }
            }
            was_recording = is_recording;

            // Handle playback start/stop transitions
            if is_loop_playing && !was_loop_playing {
                looper.start_playback();
                // Ensure voices are ready for playback
                chord_active = false;
                info!("Loop playback started");
            } else if !is_loop_playing && was_loop_playing {
                looper.stop_playback();
                // Kill all voices when stopping loop — clean slate for manual play
                if let Some(engine) = &audio {
                    engine.all_notes_off();
                }
                chord_active = false;
                current_degree = None;
                current_octave = None;
                info!("Loop playback stopped");
            }
            was_loop_playing = is_loop_playing;

            // Update recording time display
            if is_recording {
                if let (Ok(mut s), Some(start)) = (ui_state.lock(), looper.record_start.as_ref()) {
                    s.recording_length_secs = start.elapsed().as_secs_f32();
                }
            }

            // Tick looper playback — triggers chords from the recording
            if is_loop_playing {
                if let Some(engine) = &audio {
                    if let Some(chord) = looper.tick_playback() {
                        let freqs = chord.freqs.clone();
                        let notes = chord.notes.clone();
                        let vel = chord.velocity;

                        if chord_active {
                            engine.glide_chord(&freqs, vel);
                        } else {
                            engine.chord_on(&notes, vel);
                            chord_active = true;
                        }
                    }
                }
                // Update loop position for UI
                if let Ok(mut s) = ui_state.lock() {
                    s.loop_position_pct = looper.playback_position_pct();
                }
            }
        }

        let primary = hand_packets[0].as_ref();
        let secondary = hand_packets[1].as_ref();
        let is_loop_playing = ui_state.lock().map(|s| s.loop_playing).unwrap_or(false);

        if let Some(pkt) = primary {
            // ── Rescale from typical hand range to full 0..1 ─────
            // Hands typically stay in 15%-85% of the frame, rescale so full range is usable
            let rx = rescale_palm(pkt.palm_x, 0.15, 0.85);
            let ry = rescale_palm(pkt.palm_y, 0.10, 0.90);

            // ── Stabilize position ────────────────────────────────
            let (sx, sy) = stabilizer.update(rx, ry);

            // Invert Y: webcam y=0 is top of frame, but we want high hand = high pitch
            let mapped_y = 1.0 - sy;

            // Map to chord
            let chord = mapper.map_position(sx, mapped_y);

            if let Some(engine) = &audio {
                // Skip hand-based chord selection when loop is playing
                // (hands still control expression/FX during playback)
                if !is_loop_playing {
                    if current_degree != Some(chord.degree) || current_octave != Some(chord.octave) {
                        let vel = 100u8; // fixed velocity — hand gestures don't affect volume

                        if chord_active {
                            engine.glide_chord(&chord.freqs, vel);
                        } else {
                            engine.chord_on(&chord.notes, vel);
                            chord_active = true;
                        }

                        // Record chord if recording is active
                        if was_recording {
                            looper.record_chord(chord.freqs.clone(), chord.notes.clone(), vel);
                        }

                        current_degree = Some(chord.degree);
                        current_octave = Some(chord.octave);
                    }
                }

                // ── Primary hand expression params ──────────────────
                let p = &engine.params;

                // Wrist flexion → filter cutoff
                let flex_norm = (pkt.wrist_flexion + 1.0) * 0.5;
                let cutoff = log_map(flex_norm, 200.0, 12000.0);
                SharedParams::store_f32(&p.filter_cutoff, cutoff);

                // Wrist deviation → detune
                let detune = pkt.wrist_deviation.abs() * 60.0;
                SharedParams::store_f32(&p.detune_cents, detune.clamp(5.0, 60.0));

                // Hand distance → reverb wet (no volume coupling)
                SharedParams::store_f32(&p.hand_distance, pkt.hand_distance.clamp(0.0, 1.0));

                // Per-finger controls (inverted: extend=1=full effect, curl=0=off)
                SharedParams::store_f32(&p.finger_index, 1.0 - pkt.finger_index.clamp(0.0, 1.0));
                SharedParams::store_f32(&p.finger_middle, 1.0 - pkt.finger_middle.clamp(0.0, 1.0));
                SharedParams::store_f32(&p.finger_ring, 1.0 - pkt.finger_ring.clamp(0.0, 1.0));
                SharedParams::store_f32(&p.finger_pinky, 1.0 - pkt.finger_pinky.clamp(0.0, 1.0));

                // Strike: global percussive accent from ANY fast hand movement
                // Compute speed from raw palm position delta (all directions)
                let dx = pkt.palm_x - prev_palm_x;
                let dy = pkt.palm_y - prev_palm_y;
                let speed = (dx * dx + dy * dy).sqrt();
                prev_palm_x = pkt.palm_x;
                prev_palm_y = pkt.palm_y;
                // Normalize: typical fast gesture produces ~0.05-0.15 delta per frame
                // Threshold at 0.04 to ignore normal movement, scale to 0..1
                let raw_strike = ((speed - 0.04).max(0.0) * 8.0).clamp(0.0, 1.0);
                if raw_strike > strike_envelope {
                    strike_envelope = raw_strike.min(1.0); // instant attack
                } else {
                    strike_envelope *= 0.993; // ~800ms decay at 5ms loop
                }
                if strike_envelope < 0.01 {
                    strike_envelope = 0.0;
                }
                SharedParams::store_f32(&p.strike, strike_envelope);

            }

            // ── SECONDARY HAND: FX mixing ───────────────────────────
            if let (Some(engine), Some(sec)) = (&audio, secondary) {
                let p = &engine.params;

                // Left hand Y → filter cutoff blend
                let sec_cutoff = log_map(1.0 - sec.palm_y, 200.0, 12000.0);
                let pri_cutoff = SharedParams::load_f32(&p.filter_cutoff);
                SharedParams::store_f32(&p.filter_cutoff, pri_cutoff * 0.5 + sec_cutoff * 0.5);

                // Left hand X → LFO rate
                let lfo_rate = 0.1 + sec.palm_x.clamp(0.0, 1.0) * 6.0;
                SharedParams::store_f32(&p.lfo_rate, lfo_rate);

                // Left wrist flexion → tape drive
                let drive = 1.0 + (sec.wrist_flexion + 1.0) * 0.5 * 2.0;
                SharedParams::store_f32(&p.drive, drive.clamp(1.0, 3.0));

                // Left wrist deviation → sub mix
                SharedParams::store_f32(&p.sub_mix, sec.wrist_deviation.abs().clamp(0.0, 0.8));

                // Left pinch → resonance
                let reso = 0.5 + (1.0 - sec.thumb_index_dist.clamp(0.0, 0.15) / 0.15) * 3.5;
                SharedParams::store_f32(&p.filter_resonance, reso.clamp(0.5, 1.8));
            } else if let Some(engine) = &audio {
                // Single hand: primary controls FX too
                let p = &engine.params;
                let lfo_rate = 0.2 + pkt.finger_spread.clamp(0.0, 0.5) * 8.0;
                SharedParams::store_f32(&p.lfo_rate, lfo_rate);
                let reso = 0.5 + (1.0 - pkt.thumb_index_dist.clamp(0.0, 0.15) / 0.15) * 3.0;
                SharedParams::store_f32(&p.filter_resonance, reso.clamp(0.5, 1.8));
            }

            // ── UI update ───────────────────────────────────────────
            if let Ok(mut state) = ui_state.lock() {
                state.active_degree = current_degree;
                state.active_octave = current_octave;
                state.smooth_x = sx;
                state.smooth_y = mapped_y;
                state.current_chord_label = chord.label.clone();
                state.current_chord_type = Some(chord.chord_type);
                state.connection_status = status.clone();
                state.expression = ExpressionSnapshot {
                    strike: strike_envelope,
                    sway: pkt.velocity_x,
                    pulse: pkt.wrist_flexion,
                    glide_x: sx,
                    glide_y: mapped_y,
                    press: 1.0 - pkt.thumb_index_dist.min(1.0),
                    sculpt: if secondary.is_some() { 1.0 } else { pkt.finger_spread },
                    finger_index: 1.0 - pkt.finger_index.clamp(0.0, 1.0),
                    finger_middle: 1.0 - pkt.finger_middle.clamp(0.0, 1.0),
                    finger_ring: 1.0 - pkt.finger_ring.clamp(0.0, 1.0),
                    finger_pinky: 1.0 - pkt.finger_pinky.clamp(0.0, 1.0),
                    primary_gesture: GestureType::from(pkt.gesture),
                };
            }
        } else {
            // No primary hand — release (but NOT during loop playback)
            if !is_loop_playing {
                if chord_active {
                    if let Some(engine) = &audio {
                        engine.all_notes_off();
                    }
                    chord_active = false;
                    current_degree = None;
                    current_octave = None;
                }
            }
            stabilizer.reset();
            hand_packets = [None, None];

            if let Ok(mut state) = ui_state.lock() {
                if !is_loop_playing {
                    state.active_degree = None;
                    state.active_octave = None;
                    state.current_chord_label.clear();
                    state.current_chord_type = None;
                }
                state.connection_status = status;
            }
        }

        if receiver.state == ConnectionState::HandLost && hand_lost_frames > HAND_LOST_GRACE {
            if !is_loop_playing && chord_active {
                if let Some(engine) = &audio {
                    engine.all_notes_off();
                }
                chord_active = false;
                current_degree = None;
                current_octave = None;
            }
            stabilizer.reset();
            hand_packets = [None, None];
        }

        // ── Always sync drum/arp state (even without hands) ───────
        if let Some(engine) = &audio {
            let p = &engine.params;
            if let Ok(s) = ui_state.lock() {
                p.drums_on.store(s.drums_playing, Ordering::Relaxed);
                SharedParams::store_f32(&p.drum_bpm, s.drum_bpm);
                p.drum_pattern.store(s.drum_pattern as u8, Ordering::Relaxed);
                p.arp_on.store(s.arp_on, Ordering::Relaxed);
                p.arp_pattern.store(s.arp_pattern as u8, Ordering::Relaxed);
                p.arp_division.store(s.arp_division as u8, Ordering::Relaxed);
            }
        }

        thread::sleep(Duration::from_millis(5));
    }
}

fn log_map(normalized: f32, min: f32, max: f32) -> f32 {
    let min_log = min.ln();
    let max_log = max.ln();
    (min_log + normalized.clamp(0.0, 1.0) * (max_log - min_log)).exp()
}
