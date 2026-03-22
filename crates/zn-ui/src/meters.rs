use egui::{Color32, CornerRadius, Rect, StrokeKind, Vec2};

use crate::app::ExpressionSnapshot;
use zn_engine::expression::GestureType;

pub struct ExpressionMeters {
    display: [f32; 11],
}

impl ExpressionMeters {
    pub fn new() -> Self {
        Self { display: [0.0; 11] }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, expr: &ExpressionSnapshot) {
        ui.heading("Expression");
        ui.separator();

        let gesture_meters: [(& str, f32, Color32, GestureType); 6] = [
            ("Strike", expr.strike, Color32::from_rgb(220, 50, 50), GestureType::Strike),
            ("Sway", (expr.sway + 1.0) * 0.5, Color32::from_rgb(50, 180, 180), GestureType::Sway),
            ("Pulse", (expr.pulse + 1.0) * 0.5, Color32::from_rgb(150, 50, 200), GestureType::Pulse),
            ("Glide", expr.glide_x, Color32::from_rgb(50, 100, 220), GestureType::Glide),
            ("Press", expr.press, Color32::from_rgb(220, 160, 30), GestureType::Press),
            ("Sculpt", expr.sculpt, Color32::from_rgb(220, 80, 150), GestureType::Sculpt),
        ];

        self.draw_meter_row(ui, &gesture_meters, 0, true, expr);

        ui.add_space(6.0);
        ui.heading("Fingers");
        ui.separator();

        let finger_meters: [(&str, f32, Color32, GestureType); 4] = [
            ("Idx",  expr.finger_index,  Color32::from_rgb(255, 120, 50),  GestureType::None),
            ("Mid",  expr.finger_middle, Color32::from_rgb(50, 200, 100),  GestureType::None),
            ("Ring", expr.finger_ring,   Color32::from_rgb(100, 80, 220),  GestureType::None),
            ("Pnk",  expr.finger_pinky,  Color32::from_rgb(200, 50, 180),  GestureType::None),
        ];

        self.draw_meter_row(ui, &finger_meters, 6, false, expr);

        // Labels for finger effects
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (label, color) in [
                ("Filter", Color32::from_rgb(255, 120, 50)),
                ("Chorus", Color32::from_rgb(50, 200, 100)),
                ("Tremolo", Color32::from_rgb(100, 80, 220)),
                ("Width",  Color32::from_rgb(200, 50, 180)),
            ] {
                ui.colored_label(color, egui::RichText::new(label).small());
            }
        });
    }

    fn draw_meter_row(
        &mut self,
        ui: &mut egui::Ui,
        meters: &[(&str, f32, Color32, GestureType)],
        display_offset: usize,
        use_gesture_active: bool,
        expr: &ExpressionSnapshot,
    ) {
        let available_width = ui.available_width();
        let meter_width = (available_width / meters.len() as f32).min(30.0);
        let meter_height = if use_gesture_active { 140.0 } else { 100.0 };
        let rounding = CornerRadius::same(3);

        ui.horizontal(|ui| {
            for (i, (name, value, color, gesture_type)) in meters.iter().enumerate() {
                ui.vertical(|ui| {
                    let idx = display_offset + i;
                    let target = value.clamp(0.0, 1.0);
                    self.display[idx] += (target - self.display[idx]) * 0.3;
                    let display_val = self.display[idx];

                    let is_active = if use_gesture_active {
                        expr.primary_gesture == *gesture_type
                    } else {
                        *value > 0.1 // finger active if > 10%
                    };

                    let (_, painter) = ui.allocate_painter(
                        Vec2::new(meter_width, meter_height),
                        egui::Sense::hover(),
                    );
                    let rect = painter.clip_rect();

                    painter.rect_filled(rect, rounding, Color32::from_gray(40));

                    let fill_height = display_val * rect.height();
                    let fill_rect = Rect::from_min_max(
                        egui::pos2(rect.left(), rect.bottom() - fill_height),
                        rect.right_bottom(),
                    );

                    let bar_color = if is_active {
                        *color
                    } else {
                        Color32::from_rgb(color.r() / 2, color.g() / 2, color.b() / 2)
                    };
                    painter.rect_filled(fill_rect, rounding, bar_color);

                    if is_active {
                        painter.rect_stroke(
                            rect,
                            rounding,
                            egui::Stroke::new(2.0, *color),
                            StrokeKind::Inside,
                        );
                    }

                    ui.label(
                        egui::RichText::new(*name).small().color(if is_active {
                            Color32::WHITE
                        } else {
                            Color32::from_gray(160)
                        }),
                    );
                });
            }
        });
    }
}
