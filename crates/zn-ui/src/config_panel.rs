use std::sync::{Arc, Mutex};

use zn_engine::synth::Waveform;
use zn_engine::theory::{ChordMode, NoteName, Scale};

use crate::app::UiState;

pub struct ConfigPanel {
    pub key_index: usize,
    pub scale_index: usize,
    pub octave: u8,
    pub chord_mode_index: usize,
    pub waveform_index: usize,
    pub master_volume: f32,
}

const KEYS: [NoteName; 12] = [
    NoteName::C,
    NoteName::Cs,
    NoteName::D,
    NoteName::Ds,
    NoteName::E,
    NoteName::F,
    NoteName::Fs,
    NoteName::G,
    NoteName::Gs,
    NoteName::A,
    NoteName::As,
    NoteName::B,
];

const KEY_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const SCALE_NAMES: [&str; 9] = [
    "Major",
    "Natural Minor",
    "Harmonic Minor",
    "Dorian",
    "Mixolydian",
    "Pentatonic Major",
    "Pentatonic Minor",
    "Blues",
    "Chromatic",
];

const CHORD_MODE_NAMES: [&str; 2] = ["Triad", "Seventh"];
const WAVEFORM_NAMES: [&str; 4] = ["Sine", "Sawtooth", "Square", "Triangle"];

impl ConfigPanel {
    pub fn new() -> Self {
        Self {
            key_index: 0,
            scale_index: 0,
            octave: 4,
            chord_mode_index: 0,
            waveform_index: 0,
            master_volume: 70.0,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, state: &Arc<Mutex<UiState>>) {
        ui.heading("Settings");
        ui.separator();

        let mut changed = false;

        // Key selector
        ui.label("Key");
        let key_response = egui::ComboBox::from_id_salt("key_select")
            .selected_text(KEY_NAMES[self.key_index])
            .show_index(ui, &mut self.key_index, 12, |i| KEY_NAMES[i].to_string());
        if key_response.changed() {
            changed = true;
        }

        ui.add_space(4.0);

        // Scale selector
        ui.label("Scale");
        let scale_response = egui::ComboBox::from_id_salt("scale_select")
            .selected_text(SCALE_NAMES[self.scale_index])
            .show_index(ui, &mut self.scale_index, 9, |i| {
                SCALE_NAMES[i].to_string()
            });
        if scale_response.changed() {
            changed = true;
        }

        ui.add_space(4.0);

        // Octave
        ui.horizontal(|ui| {
            ui.label("Octave");
            if ui.button("-").clicked() && self.octave > 2 {
                self.octave -= 1;
                changed = true;
            }
            ui.label(format!("{}", self.octave));
            if ui.button("+").clicked() && self.octave < 6 {
                self.octave += 1;
                changed = true;
            }
        });

        ui.add_space(4.0);

        // Chord mode
        ui.label("Chord Mode");
        let chord_mode_response = egui::ComboBox::from_id_salt("chord_mode_select")
            .selected_text(CHORD_MODE_NAMES[self.chord_mode_index])
            .show_index(ui, &mut self.chord_mode_index, 2, |i| {
                CHORD_MODE_NAMES[i].to_string()
            });
        if chord_mode_response.changed() {
            changed = true;
        }

        ui.add_space(4.0);

        // Waveform
        ui.label("Waveform");
        for (i, name) in WAVEFORM_NAMES.iter().enumerate() {
            if ui
                .radio_value(&mut self.waveform_index, i, *name)
                .changed()
            {
                // Waveform change doesn't rebuild grid
            }
        }

        ui.add_space(4.0);

        // Master volume
        ui.label("Volume");
        ui.add(egui::Slider::new(&mut self.master_volume, 0.0..=100.0).suffix("%"));


        // Apply changes
        if changed {
            if let Ok(mut state) = state.lock() {
                let key = KEYS[self.key_index];
                let scale = Scale::all_scales()[self.scale_index].clone();
                state.grid.set_key(key);
                state.grid.set_scale(scale);
                state.grid.set_octave(self.octave);
                state.chord_mode = match self.chord_mode_index {
                    1 => ChordMode::Seventh,
                    _ => ChordMode::Triad,
                };
            }
        }
    }

    pub fn waveform(&self) -> Waveform {
        match self.waveform_index {
            0 => Waveform::Sine,
            1 => Waveform::Sawtooth,
            2 => Waveform::Square,
            3 => Waveform::Triangle,
            _ => Waveform::Sine,
        }
    }

    pub fn master_volume_normalized(&self) -> f32 {
        self.master_volume / 100.0
    }
}
