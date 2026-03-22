use serde::{Deserialize, Serialize};

use crate::synth::midi_to_freq;

// ── Note names ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoteName {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl NoteName {
    pub fn from_str_name(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "C" => Some(Self::C),
            "C#" | "CS" | "DB" => Some(Self::Cs),
            "D" => Some(Self::D),
            "D#" | "DS" | "EB" => Some(Self::Ds),
            "E" => Some(Self::E),
            "F" => Some(Self::F),
            "F#" | "FS" | "GB" => Some(Self::Fs),
            "G" => Some(Self::G),
            "G#" | "GS" | "AB" => Some(Self::Gs),
            "A" => Some(Self::A),
            "A#" | "AS" | "BB" => Some(Self::As),
            "B" => Some(Self::B),
            _ => None,
        }
    }

    pub fn semitone_offset(self) -> u8 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "C#",
            Self::D => "D",
            Self::Ds => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "G#",
            Self::A => "A",
            Self::As => "A#",
            Self::B => "B",
        }
    }

    /// MIDI note number for this note at the given octave.
    pub fn midi_note(self, octave: u8) -> u8 {
        (octave + 1) * 12 + self.semitone_offset()
    }

    /// Get note name from a semitone offset (0..11).
    pub fn from_semitone(s: u8) -> Self {
        match s % 12 {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            11 => Self::B,
            _ => unreachable!(),
        }
    }
}

// ── Scale definitions ───────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scale {
    pub name: String,
    pub intervals: Vec<u8>,
}

impl Scale {
    pub fn major() -> Self {
        Self {
            name: "Major".into(),
            intervals: vec![0, 2, 4, 5, 7, 9, 11],
        }
    }
    pub fn natural_minor() -> Self {
        Self {
            name: "Natural Minor".into(),
            intervals: vec![0, 2, 3, 5, 7, 8, 10],
        }
    }
    pub fn harmonic_minor() -> Self {
        Self {
            name: "Harmonic Minor".into(),
            intervals: vec![0, 2, 3, 5, 7, 8, 11],
        }
    }
    pub fn dorian() -> Self {
        Self {
            name: "Dorian".into(),
            intervals: vec![0, 2, 3, 5, 7, 9, 10],
        }
    }
    pub fn mixolydian() -> Self {
        Self {
            name: "Mixolydian".into(),
            intervals: vec![0, 2, 4, 5, 7, 9, 10],
        }
    }
    pub fn pentatonic_major() -> Self {
        Self {
            name: "Pentatonic Major".into(),
            intervals: vec![0, 2, 4, 7, 9],
        }
    }
    pub fn pentatonic_minor() -> Self {
        Self {
            name: "Pentatonic Minor".into(),
            intervals: vec![0, 3, 5, 7, 10],
        }
    }
    pub fn blues() -> Self {
        Self {
            name: "Blues".into(),
            intervals: vec![0, 3, 5, 6, 7, 10],
        }
    }
    pub fn chromatic() -> Self {
        Self {
            name: "Chromatic".into(),
            intervals: vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        }
    }

    pub fn all_scales() -> Vec<Self> {
        vec![
            Self::major(),
            Self::natural_minor(),
            Self::harmonic_minor(),
            Self::dorian(),
            Self::mixolydian(),
            Self::pentatonic_major(),
            Self::pentatonic_minor(),
            Self::blues(),
            Self::chromatic(),
        ]
    }

    /// Get the MIDI note for the nth scale degree in a given key and octave.
    pub fn degree_note(&self, root: NoteName, octave: u8, degree: usize) -> u8 {
        let octave_offset = degree / self.intervals.len();
        let scale_index = degree % self.intervals.len();
        let base = root.midi_note(octave);
        base + self.intervals[scale_index] + (octave_offset as u8) * 12
    }

    /// Number of degrees in the scale.
    pub fn len(&self) -> usize {
        self.intervals.len()
    }

    pub fn is_empty(&self) -> bool {
        self.intervals.is_empty()
    }
}

// ── Chord definitions ───────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordType {
    Major,
    Minor,
    Diminished,
    Augmented,
    Major7,
    Minor7,
    Dominant7,
    Sus2,
    Sus4,
    Add9,
    Minor9,
}

impl ChordType {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Add9 => &[0, 4, 7, 14],
            Self::Minor9 => &[0, 3, 7, 10, 14],
        }
    }

    pub fn suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Major7 => "M7",
            Self::Minor7 => "m7",
            Self::Dominant7 => "7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Add9 => "add9",
            Self::Minor9 => "m9",
        }
    }

    /// Determine chord quality built on a scale degree.
    /// Given scale intervals and a degree index, figure out what triad type it is.
    pub fn from_diatonic_triad(scale: &Scale, degree: usize) -> Self {
        let intervals = &scale.intervals;
        let n = intervals.len();
        let root = intervals[degree % n];
        let third_raw = intervals[(degree + 2) % n];
        let fifth_raw = intervals[(degree + 4) % n];

        let third = (third_raw + 12 - root) % 12;
        let fifth = (fifth_raw + 12 - root) % 12;

        match (third, fifth) {
            (4, 7) => Self::Major,
            (3, 7) => Self::Minor,
            (3, 6) => Self::Diminished,
            (4, 8) => Self::Augmented,
            _ => Self::Major, // fallback
        }
    }

    /// Determine 7th chord quality built on a scale degree.
    pub fn from_diatonic_seventh(scale: &Scale, degree: usize) -> Self {
        let intervals = &scale.intervals;
        let n = intervals.len();
        let root = intervals[degree % n];
        let third_raw = intervals[(degree + 2) % n];
        let fifth_raw = intervals[(degree + 4) % n];
        let seventh_raw = intervals[(degree + 6) % n];

        let third = (third_raw + 12 - root) % 12;
        let fifth = (fifth_raw + 12 - root) % 12;
        let seventh = (seventh_raw + 12 - root) % 12;

        match (third, fifth, seventh) {
            (4, 7, 11) => Self::Major7,
            (3, 7, 10) => Self::Minor7,
            (4, 7, 10) => Self::Dominant7,
            (3, 6, _) => Self::Diminished, // half-diminished simplified
            _ => Self::Dominant7,           // fallback
        }
    }
}

/// Get MIDI notes for a chord with a given root.
pub fn chord_notes(root: u8, chord_type: ChordType) -> Vec<u8> {
    chord_type
        .intervals()
        .iter()
        .map(|&interval| root + interval)
        .collect()
}

// ── Chord voicings ──────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Voicing {
    Root,
    FirstInversion,
    SecondInversion,
    Drop2,
    Spread,
    Power,
}

pub fn voice_chord(notes: &[u8], voicing: Voicing) -> Vec<u8> {
    if notes.is_empty() {
        return vec![];
    }
    let mut result = notes.to_vec();
    match voicing {
        Voicing::Root => {}
        Voicing::FirstInversion => {
            if result.len() >= 2 {
                result[0] += 12;
                result.sort();
            }
        }
        Voicing::SecondInversion => {
            if result.len() >= 3 {
                result[0] += 12;
                result[1] += 12;
                result.sort();
            }
        }
        Voicing::Drop2 => {
            if result.len() >= 3 {
                let idx = result.len() - 2;
                if result[idx] >= 12 {
                    result[idx] -= 12;
                }
                result.sort();
            }
        }
        Voicing::Spread => {
            for (i, note) in result.iter_mut().enumerate() {
                *note = note.saturating_add((i as u8) * 12 / (notes.len() as u8));
            }
        }
        Voicing::Power => {
            // Root + fifth only
            if notes.len() >= 3 {
                result = vec![notes[0], notes[0] + 7];
            }
        }
    }
    result
}

// ── Grid layout ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCell {
    pub label: String,
    pub notes: Vec<u8>,
    pub chord_type: ChordType,
    pub root_note: u8,
}

impl GridCell {
    pub fn frequencies(&self) -> Vec<f32> {
        self.notes.iter().map(|&n| midi_to_freq(n)).collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridLayout {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Vec<GridCell>>,
    pub key: NoteName,
    pub scale: Scale,
    pub octave: u8,
}

impl GridLayout {
    /// Map normalized coordinates (0..1, 0..1) to a grid cell.
    pub fn cell_at(&self, grid_x: f32, grid_y: f32) -> Option<&GridCell> {
        let col = (grid_x.clamp(0.0, 0.999) * self.cols as f32) as usize;
        let row = (grid_y.clamp(0.0, 0.999) * self.rows as f32) as usize;
        self.cells.get(row).and_then(|r| r.get(col))
    }

    /// Get row, col indices from normalized coordinates.
    pub fn cell_indices(&self, grid_x: f32, grid_y: f32) -> (usize, usize) {
        let col = (grid_x.clamp(0.0, 0.999) * self.cols as f32) as usize;
        let row = (grid_y.clamp(0.0, 0.999) * self.rows as f32) as usize;
        (row.min(self.rows - 1), col.min(self.cols - 1))
    }
}

/// Row types for auto-generated grids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowType {
    Seventh,
    Triad,
    Extended,
}

/// Auto-generate a diatonic chord grid from key, scale, octave.
pub fn generate_diatonic_grid(
    root: NoteName,
    scale: &Scale,
    octave: u8,
    rows: usize,
    cols: usize,
    row_types: &[RowType],
) -> GridLayout {
    let n_degrees = scale.len();
    let mut cells = Vec::with_capacity(rows);

    for row in 0..rows {
        let row_type = row_types.get(row).copied().unwrap_or(RowType::Triad);
        let mut row_cells = Vec::with_capacity(cols);

        for col in 0..cols {
            let degree = col % n_degrees;
            let degree_root_midi = scale.degree_note(root, octave, degree);
            let degree_root_name = NoteName::from_semitone(degree_root_midi);

            let (chord_type, oct_shift) = match row_type {
                RowType::Seventh => (ChordType::from_diatonic_seventh(scale, degree), 0),
                RowType::Triad => (ChordType::from_diatonic_triad(scale, degree), 0),
                RowType::Extended => {
                    // Use triads in next octave or extended chords
                    let ct = ChordType::from_diatonic_triad(scale, degree);
                    match ct {
                        ChordType::Minor => (ChordType::Minor9, 0),
                        ChordType::Major => (ChordType::Add9, 0),
                        other => (other, 12),
                    }
                }
            };

            let base_notes = chord_notes(degree_root_midi + oct_shift, chord_type);
            let label = format!(
                "{}{}",
                degree_root_name.display_name(),
                chord_type.suffix()
            );

            row_cells.push(GridCell {
                label,
                notes: base_notes,
                chord_type,
                root_note: degree_root_midi,
            });
        }

        cells.push(row_cells);
    }

    GridLayout {
        rows,
        cols,
        cells,
        key: root,
        scale: scale.clone(),
        octave,
    }
}

/// Generate the default 3×4 grid for a given key.
pub fn default_grid(root: NoteName, octave: u8) -> GridLayout {
    generate_diatonic_grid(
        root,
        &Scale::major(),
        octave,
        3,
        4,
        &[RowType::Seventh, RowType::Triad, RowType::Extended],
    )
}

// ── Grid navigation ─────────────────────────────────────────────────

impl GridLayout {
    pub fn set_key(&mut self, root: NoteName) {
        *self = generate_diatonic_grid(
            root,
            &self.scale,
            self.octave,
            self.rows,
            self.cols,
            &row_types_from_rows(self.rows),
        );
    }

    pub fn set_scale(&mut self, scale: Scale) {
        *self = generate_diatonic_grid(
            self.key,
            &scale,
            self.octave,
            self.rows,
            self.cols,
            &row_types_from_rows(self.rows),
        );
    }

    pub fn transpose(&mut self, semitones: i8) {
        let current = self.key.semitone_offset() as i8;
        let new_offset = ((current + semitones) % 12 + 12) % 12;
        let new_key = NoteName::from_semitone(new_offset as u8);
        self.set_key(new_key);
    }

    pub fn set_octave(&mut self, octave: u8) {
        *self = generate_diatonic_grid(
            self.key,
            &self.scale,
            octave,
            self.rows,
            self.cols,
            &row_types_from_rows(self.rows),
        );
    }
}

fn row_types_from_rows(rows: usize) -> Vec<RowType> {
    match rows {
        1 => vec![RowType::Triad],
        2 => vec![RowType::Seventh, RowType::Triad],
        _ => vec![RowType::Seventh, RowType::Triad, RowType::Extended],
    }
}

// ── Continuous mapping ──────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChordMode {
    Triad,
    Seventh,
}

#[derive(Debug, Clone)]
pub struct MappedChord {
    pub degree: usize,
    pub octave: u8,
    pub chord_type: ChordType,
    pub notes: Vec<u8>,
    pub freqs: Vec<f32>,
    pub label: String,
}

/// Continuous X/Y → chord mapper. Replaces the discrete grid for chord selection.
///
/// Y-axis (0..1): hand height → scale degree (higher hand = higher pitch)
/// X-axis (0..1): hand position → octave (right = higher octave)
#[derive(Debug, Clone)]
pub struct ContinuousMapper {
    pub key: NoteName,
    pub scale: Scale,
    pub base_octave: u8,
    pub octave_span: u8,
    pub chord_mode: ChordMode,
}

impl ContinuousMapper {
    pub fn new(
        key: NoteName,
        scale: Scale,
        base_octave: u8,
        octave_span: u8,
        chord_mode: ChordMode,
    ) -> Self {
        Self {
            key,
            scale,
            base_octave,
            octave_span,
            chord_mode,
        }
    }

    /// Map normalized (x, y) position to a chord.
    ///
    /// - `y`: 0.0 = bottom of frame (low pitch), 1.0 = top of frame (high pitch)
    ///   Note: the caller should invert webcam Y (1.0 - palm_y) before calling.
    /// - `x`: 0.0 = left (low octave), 1.0 = right (high octave)
    pub fn map_position(&self, x: f32, y: f32) -> MappedChord {
        let (degree, octave) = self.position_to_degree_octave(x, y);
        self.chord_at(degree, octave)
    }

    /// Get (degree, octave) from normalized position without building the full chord.
    pub fn position_to_degree_octave(&self, x: f32, y: f32) -> (usize, u8) {
        let n = self.scale.len();
        // Y maps to degree: y=0 → degree 0 (root), y=1 → highest degree
        let degree = (y.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
        // X maps to octave: left = base, right = base + span
        let octave = self.base_octave
            + (x.clamp(0.0, 1.0) * self.octave_span as f32).round() as u8;
        (degree.min(n - 1), octave.min(8))
    }

    /// Build the chord for a given degree and octave.
    pub fn chord_at(&self, degree: usize, octave: u8) -> MappedChord {
        let root_midi = self.scale.degree_note(self.key, octave, degree);
        let root_name = NoteName::from_semitone(root_midi);
        let chord_type = match self.chord_mode {
            ChordMode::Triad => ChordType::from_diatonic_triad(&self.scale, degree),
            ChordMode::Seventh => ChordType::from_diatonic_seventh(&self.scale, degree),
        };
        let notes = chord_notes(root_midi, chord_type);
        let freqs = notes.iter().map(|&n| midi_to_freq(n)).collect();
        let label = format!("{}{}", root_name.display_name(), chord_type.suffix());

        MappedChord {
            degree,
            octave,
            chord_type,
            notes,
            freqs,
            label,
        }
    }

    /// Number of scale degrees.
    pub fn num_degrees(&self) -> usize {
        self.scale.len()
    }

    /// Get the chord label for each degree (for UI display).
    pub fn degree_labels(&self, octave: u8) -> Vec<(String, ChordType)> {
        (0..self.scale.len())
            .map(|deg| {
                let root_midi = self.scale.degree_note(self.key, octave, deg);
                let root_name = NoteName::from_semitone(root_midi);
                let ct = match self.chord_mode {
                    ChordMode::Triad => ChordType::from_diatonic_triad(&self.scale, deg),
                    ChordMode::Seventh => ChordType::from_diatonic_seventh(&self.scale, deg),
                };
                (format!("{}{}", root_name.display_name(), ct.suffix()), ct)
            })
            .collect()
    }
}

// ── Tests ───────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_midi_numbers() {
        assert_eq!(NoteName::C.midi_note(4), 60); // Middle C
        assert_eq!(NoteName::A.midi_note(4), 69); // A440
    }

    #[test]
    fn test_chord_intervals() {
        let c_major = chord_notes(60, ChordType::Major);
        assert_eq!(c_major, vec![60, 64, 67]); // C, E, G

        let a_minor = chord_notes(69, ChordType::Minor);
        assert_eq!(a_minor, vec![69, 72, 76]); // A, C, E

        let g7 = chord_notes(67, ChordType::Dominant7);
        assert_eq!(g7, vec![67, 71, 74, 77]); // G, B, D, F
    }

    #[test]
    fn test_diatonic_grid_c_major() {
        let grid = default_grid(NoteName::C, 4);
        assert_eq!(grid.rows, 3);
        assert_eq!(grid.cols, 4);

        // Row 0 (7th chords): first cell should be CM7
        assert_eq!(grid.cells[0][0].label, "CM7");
        assert_eq!(grid.cells[0][0].chord_type, ChordType::Major7);

        // Row 1 (triads): first cell should be C (major)
        assert_eq!(grid.cells[1][0].label, "C");
        assert_eq!(grid.cells[1][0].chord_type, ChordType::Major);

        // The second triad in C major should be Dm
        assert_eq!(grid.cells[1][1].label, "Dm");
        assert_eq!(grid.cells[1][1].chord_type, ChordType::Minor);

        // Check all chord labels are non-empty
        for row in &grid.cells {
            for cell in row {
                assert!(!cell.label.is_empty());
                assert!(!cell.notes.is_empty());
            }
        }
    }

    #[test]
    fn test_grid_cell_lookup() {
        let grid = default_grid(NoteName::C, 4);

        // Top-left corner → row 0, col 0
        let cell = grid.cell_at(0.0, 0.0).unwrap();
        assert_eq!(cell.label, "CM7");

        // Middle of grid
        let _cell = grid.cell_at(0.5, 0.5).unwrap();
        assert_eq!(grid.cell_indices(0.5, 0.5), (1, 2));
    }

    #[test]
    fn test_grid_navigation() {
        let mut grid = default_grid(NoteName::C, 4);

        // Transpose up by 2 semitones → D major
        grid.transpose(2);
        assert_eq!(grid.key, NoteName::D);

        // Change scale
        grid.set_scale(Scale::natural_minor());
        assert_eq!(grid.scale.name, "Natural Minor");

        // Change octave
        grid.set_octave(3);
        assert_eq!(grid.octave, 3);
    }

    #[test]
    fn test_voicings() {
        let notes = vec![60, 64, 67]; // C major

        let first_inv = voice_chord(&notes, Voicing::FirstInversion);
        assert_eq!(first_inv, vec![64, 67, 72]); // E, G, C

        let power = voice_chord(&notes, Voicing::Power);
        assert_eq!(power, vec![60, 67]); // C, G
    }

    #[test]
    fn test_continuous_mapper_c_major() {
        let mapper = ContinuousMapper::new(
            NoteName::C,
            Scale::major(),
            2,
            4,
            ChordMode::Triad,
        );

        // y=0 → degree 0 (C), x=0.5 → octave 4
        let chord = mapper.map_position(0.5, 0.0);
        assert_eq!(chord.degree, 0);
        assert_eq!(chord.octave, 4);
        assert_eq!(chord.chord_type, ChordType::Major);
        assert!(chord.label.starts_with('C'));

        // y=1 → degree 6 (B dim in C major), x=0.5 → octave 4
        let chord = mapper.map_position(0.5, 1.0);
        assert_eq!(chord.degree, 6);
        assert_eq!(chord.chord_type, ChordType::Diminished);

        // x=0 → octave 2, x=1 → octave 6
        let (_, oct_low) = mapper.position_to_degree_octave(0.0, 0.5);
        let (_, oct_high) = mapper.position_to_degree_octave(1.0, 0.5);
        assert_eq!(oct_low, 2);
        assert_eq!(oct_high, 6);
    }

    #[test]
    fn test_continuous_mapper_degree_labels() {
        let mapper = ContinuousMapper::new(
            NoteName::C,
            Scale::major(),
            4,
            4,
            ChordMode::Triad,
        );
        let labels = mapper.degree_labels(4);
        assert_eq!(labels.len(), 7);
        assert_eq!(labels[0].0, "C");  // I
        assert_eq!(labels[1].0, "Dm"); // ii
        assert_eq!(labels[4].0, "G");  // V
    }

    #[test]
    fn test_continuous_mapper_pentatonic() {
        let mapper = ContinuousMapper::new(
            NoteName::A,
            Scale::pentatonic_minor(),
            3,
            4,
            ChordMode::Triad,
        );
        // Pentatonic has 5 degrees
        assert_eq!(mapper.num_degrees(), 5);

        // y ranges should map across 5 degrees (0..4)
        let (deg_low, _) = mapper.position_to_degree_octave(0.5, 0.0);
        let (deg_high, _) = mapper.position_to_degree_octave(0.5, 1.0);
        assert_eq!(deg_low, 0);
        assert_eq!(deg_high, 4);
    }

    #[test]
    fn test_continuous_mapper_clamping() {
        let mapper = ContinuousMapper::new(
            NoteName::C,
            Scale::major(),
            2,
            4,
            ChordMode::Seventh,
        );
        // Out-of-range inputs should clamp safely
        let chord = mapper.map_position(-0.5, 2.0);
        assert!(chord.notes.iter().all(|&n| n <= 127));
        let chord = mapper.map_position(1.5, -0.5);
        assert!(chord.notes.iter().all(|&n| n <= 127));
    }

    #[test]
    fn test_all_chord_types_valid() {
        for root in 48..=72u8 {
            for chord_type in [
                ChordType::Major,
                ChordType::Minor,
                ChordType::Diminished,
                ChordType::Augmented,
                ChordType::Major7,
                ChordType::Minor7,
                ChordType::Dominant7,
            ] {
                let notes = chord_notes(root, chord_type);
                assert!(!notes.is_empty());
                // All notes should be valid MIDI (0..127)
                for &note in &notes {
                    assert!(note <= 127, "MIDI note out of range: {note}");
                }
            }
        }
    }
}
