use std::sync::{Arc, Mutex};

use eframe::egui;
use zn_engine::expression::GestureType;
use zn_engine::theory::{ChordMode, ChordType, GridLayout, NoteName, Scale};

use crate::config_panel::ConfigPanel;
use crate::grid_view::GridView;
use crate::meters::ExpressionMeters;

/// Shared UI state updated from the audio/bridge thread.
#[derive(Debug, Clone)]
pub struct UiState {
    pub grid: GridLayout,
    // Continuous mapping state
    pub active_degree: Option<usize>,
    pub active_octave: Option<u8>,
    pub smooth_x: f32,
    pub smooth_y: f32,
    pub current_chord_label: String,
    pub current_chord_type: Option<ChordType>,
    pub chord_mode: ChordMode,
    // Legacy grid state (kept for backward compat)
    pub active_row: Option<usize>,
    pub active_col: Option<usize>,
    pub expression: ExpressionSnapshot,
    pub active_voices: usize,
    pub vision_fps: f32,
    pub audio_budget_pct: f32,
    pub connection_status: String,
    pub drums_playing: bool,
    pub drum_bpm: f32,
    pub drum_pattern: usize,
    pub arp_on: bool,
    pub arp_pattern: usize,
    pub arp_division: usize,
    pub recording: bool,
    pub loop_playing: bool,
    pub has_recording: bool,
    pub recording_length_secs: f32,
    pub loop_position_pct: f32,
}

#[derive(Debug, Clone, Default)]
pub struct ExpressionSnapshot {
    pub strike: f32,
    pub sway: f32,
    pub pulse: f32,
    pub glide_x: f32,
    pub glide_y: f32,
    pub press: f32,
    pub sculpt: f32,
    pub finger_index: f32,
    pub finger_middle: f32,
    pub finger_ring: f32,
    pub finger_pinky: f32,
    pub primary_gesture: GestureType,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            grid: zn_engine::theory::default_grid(NoteName::C, 4),
            active_degree: None,
            active_octave: None,
            smooth_x: 0.5,
            smooth_y: 0.5,
            current_chord_label: String::new(),
            current_chord_type: None,
            chord_mode: ChordMode::Triad,
            active_row: None,
            active_col: None,
            expression: ExpressionSnapshot::default(),
            active_voices: 0,
            vision_fps: 0.0,
            audio_budget_pct: 0.0,
            connection_status: "Waiting for vision...".into(),
            drums_playing: false,
            drum_bpm: 120.0,
            drum_pattern: 0,
            arp_on: false,
            arp_pattern: 0,
            arp_division: 1, // 1/8
            recording: false,
            loop_playing: false,
            has_recording: false,
            recording_length_secs: 0.0,
            loop_position_pct: 0.0,
        }
    }
}

const KEY_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const KEYS: [NoteName; 12] = [
    NoteName::C, NoteName::Cs, NoteName::D, NoteName::Ds,
    NoteName::E, NoteName::F, NoteName::Fs, NoteName::G,
    NoteName::Gs, NoteName::A, NoteName::As, NoteName::B,
];
const PATTERN_NAMES: [&str; 3] = ["Techno", "Lofi", "Trap"];
const ARP_PATTERN_NAMES: [&str; 4] = ["Up", "Down", "Up/Down", "Random"];
const ARP_DIVISION_NAMES: [&str; 4] = ["1/4", "1/8", "1/16", "1/8T"];

pub struct ZenithApp {
    state: Arc<Mutex<UiState>>,
    grid_view: GridView,
    meters: ExpressionMeters,
    config_panel: ConfigPanel,
    show_hud: bool,
}

impl ZenithApp {
    pub fn new(state: Arc<Mutex<UiState>>) -> Self {
        Self {
            state,
            grid_view: GridView::new(),
            meters: ExpressionMeters::new(),
            config_panel: ConfigPanel::new(),
            show_hud: false,
        }
    }

    pub fn run(state: Arc<Mutex<UiState>>) -> anyhow::Result<()> {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([900.0, 650.0])
                .with_title("Zenith"),
            ..Default::default()
        };

        eframe::run_native(
            "Zenith",
            options,
            Box::new(|_cc| Ok(Box::new(Self::new(state)))),
        )
        .map_err(|e| anyhow::anyhow!("eframe error: {e}"))?;

        Ok(())
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        // F1 = toggle HUD
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.show_hud = !self.show_hud;
        }

        // 1-9 = quick key change (C, C#, D, D#, E, F, F#, G, G#)
        let num_keys = [
            egui::Key::Num1, egui::Key::Num2, egui::Key::Num3,
            egui::Key::Num4, egui::Key::Num5, egui::Key::Num6,
            egui::Key::Num7, egui::Key::Num8, egui::Key::Num9,
        ];
        for (i, key) in num_keys.iter().enumerate() {
            if ctx.input(|inp| inp.key_pressed(*key)) {
                if let Ok(mut state) = self.state.lock() {
                    state.grid.set_key(KEYS[i]);
                    self.config_panel.key_index = i;
                }
            }
        }

        // 0 = key of A
        if ctx.input(|i| i.key_pressed(egui::Key::Num0)) {
            if let Ok(mut state) = self.state.lock() {
                state.grid.set_key(NoteName::A);
                self.config_panel.key_index = 9;
            }
        }

        // Up/Down = octave
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            if let Ok(mut state) = self.state.lock() {
                let oct = state.grid.octave;
                if oct < 6 {
                    state.grid.set_octave(oct + 1);
                    self.config_panel.octave = oct + 1;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            if let Ok(mut state) = self.state.lock() {
                let oct = state.grid.octave;
                if oct > 2 {
                    state.grid.set_octave(oct - 1);
                    self.config_panel.octave = oct - 1;
                }
            }
        }

        // Left/Right = cycle scale
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
            let all = Scale::all_scales();
            self.config_panel.scale_index = (self.config_panel.scale_index + 1) % all.len();
            if let Ok(mut state) = self.state.lock() {
                state.grid.set_scale(all[self.config_panel.scale_index].clone());
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            let all = Scale::all_scales();
            self.config_panel.scale_index =
                (self.config_panel.scale_index + all.len() - 1) % all.len();
            if let Ok(mut state) = self.state.lock() {
                state.grid.set_scale(all[self.config_panel.scale_index].clone());
            }
        }

        // Space = toggle drums
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            if let Ok(mut state) = self.state.lock() {
                state.drums_playing = !state.drums_playing;
            }
        }

        // [ / ] = change drum pattern
        if ctx.input(|i| i.key_pressed(egui::Key::OpenBracket)) {
            if let Ok(mut state) = self.state.lock() {
                state.drum_pattern = (state.drum_pattern + PATTERN_NAMES.len() - 1) % PATTERN_NAMES.len();
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::CloseBracket)) {
            if let Ok(mut state) = self.state.lock() {
                state.drum_pattern = (state.drum_pattern + 1) % PATTERN_NAMES.len();
            }
        }

        // A = toggle arpeggiator
        if ctx.input(|i| i.key_pressed(egui::Key::A)) {
            if let Ok(mut state) = self.state.lock() {
                state.arp_on = !state.arp_on;
            }
        }

        // Tab = cycle arp pattern (Up → Down → UpDown → Random)
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            if let Ok(mut state) = self.state.lock() {
                state.arp_pattern = (state.arp_pattern + 1) % 4;
            }
        }

        // Shift+Tab or ` = cycle arp division (1/4 → 1/8 → 1/16 → 1/8T)
        if ctx.input(|i| i.key_pressed(egui::Key::Backtick)) {
            if let Ok(mut state) = self.state.lock() {
                state.arp_division = (state.arp_division + 1) % 4;
            }
        }

        // R = toggle recording
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            if let Ok(mut state) = self.state.lock() {
                state.recording = !state.recording;
                if state.recording {
                    // Starting a new recording stops playback
                    state.loop_playing = false;
                }
            }
        }

        // G = toggle loop playback
        if ctx.input(|i| i.key_pressed(egui::Key::G)) {
            if let Ok(mut state) = self.state.lock() {
                if state.has_recording {
                    state.loop_playing = !state.loop_playing;
                    state.recording = false; // stop recording if playing
                }
            }
        }

        // - / = (plus) = BPM
        if ctx.input(|i| i.key_pressed(egui::Key::Minus)) {
            if let Ok(mut state) = self.state.lock() {
                state.drum_bpm = (state.drum_bpm - 5.0).max(60.0);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Equals)) {
            if let Ok(mut state) = self.state.lock() {
                state.drum_bpm = (state.drum_bpm + 5.0).min(200.0);
            }
        }
    }
}

impl eframe::App for ZenithApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint();

        self.handle_keyboard(ctx);

        let state = self.state.lock().unwrap().clone();

        // Left panel: config + drums
        egui::SidePanel::left("config_panel")
            .default_width(210.0)
            .show(ctx, |ui| {
                self.config_panel.show(ui, &self.state);

                ui.add_space(8.0);
                ui.separator();

                // ── Drum machine controls ───────────────
                ui.heading("Drums");
                ui.add_space(4.0);

                let mut drums_on = state.drums_playing;
                let label = if drums_on { "⏸ Stop" } else { "▶ Play" };
                if ui.toggle_value(&mut drums_on, label).changed() {
                    if let Ok(mut s) = self.state.lock() {
                        s.drums_playing = drums_on;
                    }
                }

                ui.add_space(4.0);
                ui.label("Pattern");
                let mut pattern = state.drum_pattern;
                for (i, name) in PATTERN_NAMES.iter().enumerate() {
                    if ui.radio_value(&mut pattern, i, *name).changed() {
                        if let Ok(mut s) = self.state.lock() {
                            s.drum_pattern = pattern;
                        }
                    }
                }

                ui.add_space(4.0);
                let mut bpm = state.drum_bpm;
                ui.add(egui::Slider::new(&mut bpm, 60.0..=200.0).text("BPM"));
                if (bpm - state.drum_bpm).abs() > 0.1 {
                    if let Ok(mut s) = self.state.lock() {
                        s.drum_bpm = bpm;
                    }
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(egui::RichText::new("Shortcuts").strong());
                ui.label("1-9  Key (C..G#)");
                ui.label("↑↓   Octave");
                ui.label("←→   Scale");
                ui.label("Space Drums on/off");
                ui.label("[ ]   Pattern");
                ui.label("- =   BPM ±5");
                ui.label("A    Arp on/off");
                ui.label("Tab  Arp pattern");
                ui.label("`    Arp division");
                ui.label("R    Record");
                ui.label("G    Loop play");
                ui.label("F1    HUD");
            });

        // Right panel: expression meters
        egui::SidePanel::right("meters_panel")
            .default_width(200.0)
            .show(ctx, |ui| {
                self.meters.show(ui, &state.expression);
            });

        // Central panel: chord grid
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                let color = match state.connection_status.as_str() {
                    s if s.contains("Connected") => egui::Color32::GREEN,
                    s if s.contains("Hand lost") => egui::Color32::YELLOW,
                    _ => egui::Color32::RED,
                };
                ui.colored_label(color, &state.connection_status);
                ui.separator();
                ui.label(format!(
                    "Key: {} {} Oct:{}",
                    KEY_NAMES[self.config_panel.key_index],
                    Scale::all_scales()[self.config_panel.scale_index].name,
                    self.config_panel.octave,
                ));
                if state.drums_playing {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 100, 50),
                        format!("🥁 {} {:.0}bpm", PATTERN_NAMES[state.drum_pattern], state.drum_bpm),
                    );
                }
                if state.arp_on {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_rgb(100, 200, 255),
                        format!("ARP {} {}", ARP_PATTERN_NAMES[state.arp_pattern], ARP_DIVISION_NAMES[state.arp_division]),
                    );
                }
                if state.recording {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 60, 60),
                        format!("● REC {:.1}s", state.recording_length_secs),
                    );
                }
                if state.loop_playing {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_rgb(100, 255, 150),
                        format!("⟳ LOOP {:.1}s", state.recording_length_secs),
                    );
                } else if state.has_recording && !state.recording {
                    ui.separator();
                    ui.colored_label(
                        egui::Color32::from_gray(150),
                        format!("⏸ {:.1}s (G to play)", state.recording_length_secs),
                    );
                }
            });
            ui.separator();

            self.grid_view.show_continuous(
                ui,
                &state,
            );

            if self.show_hud {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(format!("Voices: {}", state.active_voices));
                    ui.separator();
                    ui.label(format!("Vision: {:.0} fps", state.vision_fps));
                    ui.separator();
                    ui.label(format!("Audio: {:.0}%", state.audio_budget_pct));
                });
            }
        });
    }
}
