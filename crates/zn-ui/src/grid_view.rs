use egui::{Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Vec2};
use zn_engine::theory::{ChordType, ContinuousMapper};

use crate::app::UiState;

pub struct GridView {
    highlight_x: f32,
    highlight_y: f32,
}

impl GridView {
    pub fn new() -> Self {
        Self {
            highlight_x: 0.0,
            highlight_y: 0.0,
        }
    }

    pub fn show_continuous(
        &mut self,
        ui: &mut egui::Ui,
        state: &UiState,
    ) {
        let available = ui.available_size();
        let (response, painter) = ui.allocate_painter(available, Sense::hover());
        let rect = response.rect;

        let mapper = ContinuousMapper::new(
            state.grid.key,
            state.grid.scale.clone(),
            2,
            4,
            state.chord_mode,
        );

        let n_degrees = mapper.num_degrees();
        let n_octaves = 5u8; // octaves 2-6
        let mid_octave = 4u8;
        let labels = mapper.degree_labels(mid_octave);

        let band_h = rect.height() / n_degrees as f32;
        let oct_w = rect.width() / n_octaves as f32;

        let rounding = CornerRadius::same(4);

        // Draw degree bands (horizontal strips, bottom=low pitch, top=high pitch)
        for deg in 0..n_degrees {
            // y=0 is lowest degree (bottom), y=n-1 is highest (top)
            let visual_row = n_degrees - 1 - deg;
            let y = rect.top() + visual_row as f32 * band_h;
            let band_rect = Rect::from_min_size(
                egui::pos2(rect.left(), y),
                Vec2::new(rect.width(), band_h),
            );

            let (label, chord_type) = &labels[deg];
            let is_active = state.active_degree == Some(deg);

            // Background color based on chord quality
            let base_color = chord_color(*chord_type);
            let bg = if is_active {
                brighten(base_color, 0.4)
            } else {
                base_color
            };

            painter.rect_filled(band_rect.shrink(1.0), rounding, bg);

            // Active highlight border
            if is_active {
                painter.rect_stroke(
                    band_rect.shrink(1.0),
                    rounding,
                    Stroke::new(2.0, Color32::from_rgb(0, 255, 100)),
                    StrokeKind::Inside,
                );
            }

            // Degree label on the left edge
            let label_pos = egui::pos2(rect.left() + 12.0, y + band_h * 0.5);
            let roman = degree_numeral(deg, *chord_type);
            painter.text(
                label_pos,
                egui::Align2::LEFT_CENTER,
                format!("{roman}  {label}"),
                egui::FontId::proportional(14.0),
                if is_active {
                    Color32::WHITE
                } else {
                    Color32::from_gray(180)
                },
            );
        }

        // Draw octave dividers and labels
        for oct in 0..=n_octaves {
            let x = rect.left() + oct as f32 * oct_w;
            if oct < n_octaves {
                // Octave label at bottom
                let is_active_oct = state.active_octave == Some(2 + oct);
                let label_color = if is_active_oct {
                    Color32::from_rgb(0, 255, 100)
                } else {
                    Color32::from_gray(120)
                };
                painter.text(
                    egui::pos2(x + oct_w * 0.5, rect.bottom() - 8.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("Oct {}", 2 + oct),
                    egui::FontId::proportional(11.0),
                    label_color,
                );
            }
            // Vertical divider line
            if oct > 0 && oct < n_octaves {
                painter.line_segment(
                    [
                        egui::pos2(x, rect.top()),
                        egui::pos2(x, rect.bottom()),
                    ],
                    Stroke::new(0.5, Color32::from_gray(50)),
                );
            }
        }

        // Current chord label (large, center)
        if state.active_degree.is_some() {
            let chord_text = if state.current_chord_label.is_empty() {
                "—"
            } else {
                &state.current_chord_label
            };
            // Semi-transparent background for readability
            let text_pos = egui::pos2(rect.center().x, rect.top() + 30.0);
            painter.text(
                text_pos,
                egui::Align2::CENTER_CENTER,
                chord_text,
                egui::FontId::proportional(28.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 220),
            );
        }

        // Animated hand position indicator
        if state.active_degree.is_some() {
            // Map smooth_x/smooth_y (0..1) to display rect
            // smooth_y: 0=low pitch (bottom), 1=high pitch (top) — invert for display
            let target_x = rect.left() + state.smooth_x * rect.width();
            let target_y = rect.top() + (1.0 - state.smooth_y) * rect.height();
            self.highlight_x += (target_x - self.highlight_x) * 0.25;
            self.highlight_y += (target_y - self.highlight_y) * 0.25;

            // Outer glow
            painter.circle_filled(
                egui::pos2(self.highlight_x, self.highlight_y),
                16.0,
                Color32::from_rgba_unmultiplied(0, 255, 100, 30),
            );
            // Inner dot
            painter.circle_filled(
                egui::pos2(self.highlight_x, self.highlight_y),
                6.0,
                Color32::from_rgba_unmultiplied(0, 255, 100, 180),
            );
            // Crosshair lines
            painter.line_segment(
                [
                    egui::pos2(self.highlight_x, rect.top()),
                    egui::pos2(self.highlight_x, rect.bottom()),
                ],
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 255, 100, 40)),
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left(), self.highlight_y),
                    egui::pos2(rect.right(), self.highlight_y),
                ],
                Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 255, 100, 40)),
            );
        }
    }
}

fn chord_color(ct: ChordType) -> Color32 {
    match ct {
        ChordType::Major | ChordType::Add9 => Color32::from_rgb(25, 45, 75),
        ChordType::Minor | ChordType::Minor7 | ChordType::Minor9 => Color32::from_rgb(45, 25, 65),
        ChordType::Diminished => Color32::from_rgb(65, 25, 25),
        ChordType::Major7 | ChordType::Dominant7 => Color32::from_rgb(60, 50, 18),
        ChordType::Augmented => Color32::from_rgb(60, 45, 25),
        ChordType::Sus2 | ChordType::Sus4 => Color32::from_rgb(25, 55, 55),
    }
}

fn brighten(c: Color32, amount: f32) -> Color32 {
    let r = (c.r() as f32 + 255.0 * amount).min(255.0) as u8;
    let g = (c.g() as f32 + 255.0 * amount).min(255.0) as u8;
    let b = (c.b() as f32 + 255.0 * amount).min(255.0) as u8;
    Color32::from_rgb(r, g, b)
}

fn degree_numeral(degree: usize, chord_type: ChordType) -> &'static str {
    let is_minor = matches!(
        chord_type,
        ChordType::Minor | ChordType::Minor7 | ChordType::Minor9 | ChordType::Diminished
    );
    match (degree, is_minor) {
        (0, false) => "I",
        (0, true) => "i",
        (1, false) => "II",
        (1, true) => "ii",
        (2, false) => "III",
        (2, true) => "iii",
        (3, false) => "IV",
        (3, true) => "iv",
        (4, false) => "V",
        (4, true) => "v",
        (5, false) => "VI",
        (5, true) => "vi",
        (6, false) => "VII",
        (6, true) => "vii",
        _ => "?",
    }
}
