use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    History,
    Settings,
}

fn gear(c: Pos2, angle: f32) -> Vec<Pos2> {
    use std::f32::consts::FRAC_PI_4;
    let mut points = Vec::with_capacity(48);
    for tooth in 0..8 {
        let base = tooth as f32 * FRAC_PI_4 + angle;
        for (offset, radius) in [
            (-0.31, 7.2),
            (-0.22, 7.45),
            (-0.14, 9.45),
            (0.14, 9.45),
            (0.22, 7.45),
            (0.31, 7.2),
        ] {
            points.push(c + Vec2::angled(base + offset) * radius);
        }
    }
    points
}

fn icon(p: &Painter, c: Pos2, tool: Tool, color: Color32, hover: f32) {
    let pen = Stroke::new(1.65_f32, color);
    match tool {
        Tool::Settings => {
            p.add(Shape::closed_line(
                gear(c, hover * std::f32::consts::FRAC_PI_4),
                pen,
            ));
            p.circle_stroke(c, 3.05, pen);
        }
        Tool::History => {
            let points = (0..=44)
                .map(|i| c + Vec2::angled(-2.87 + i as f32 * 5.45 / 44.) * 8.35)
                .collect();
            p.add(Shape::line(points, pen));
            let tip = c + vec2(-8., -2.);
            p.add(Shape::line(
                vec![tip - vec2(0.55, 4.45), tip, tip + vec2(4.45, -0.6)],
                pen,
            ));
            p.add(Shape::line(
                vec![c - vec2(0., 4.8), c, c + vec2(3.65, 2.3)],
                pen,
            ));
        }
    }
}

fn bounds(right: f32, y: f32, text_width: f32) -> Rect {
    // Two 16 px margins, a 20 px icon and a 9 px gap.
    Rect::from_min_max(
        pos2(right - 61. - text_width.ceil(), y - 19.),
        pos2(right, y + 19.),
    )
}

impl Vido {
    pub(super) fn toolbar_buttons(
        &mut self,
        ui: &mut Ui,
        screen: Rect,
        top: f32,
        colors: [Color32; 5],
    ) {
        let [panel, accent, hi, fg, line] = colors;
        let mut right = screen.right() - 30.;
        for (tool, label, shortcut) in [
            (Tool::History, crate::tr("История"), "Ctrl+H"),
            (Tool::Settings, crate::tr("Настройки"), "Ctrl+,"),
        ] {
            let active = if tool == Tool::History {
                self.show_history
            } else {
                self.show_themes
            };
            let text = ui
                .painter()
                .layout_no_wrap(label.into(), FontId::proportional(15.), fg);
            let b = bounds(right, top, text.size().x);
            right = b.left() - 10.;
            let response = ui
                .interact(b, Id::new(("toolbar", label)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("{label}  ·  {shortcut}"));
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
            let hover = ui.ctx().animate_bool_with_time(
                response.id,
                response.hovered() || response.has_focus(),
                0.18,
            );
            let p = ui.painter();
            let fill = if active { 0.24 } else { hover * 0.16 };
            p.rect_filled(b, 13, mix(panel, accent, fill));
            let outline = if active || response.has_focus() {
                hi
            } else {
                mix(line, hi, hover * 0.55)
            };
            p.rect_stroke(b, 13, Stroke::new(1.0_f32, outline), StrokeKind::Inside);
            icon(p, b.left_center() + vec2(26., 0.), tool, hi, hover);
            p.galley(b.left_center() + vec2(45., -text.size().y / 2.), text, fg);
            let key = if tool == Tool::History {
                Key::H
            } else {
                Key::Comma
            };
            let hotkey = !self.library.picks.editing()
                && !self.jobs.confirm_exit
                && !self.jobs.list
                && !self.jobs.show
                && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
            if response.clicked() || hotkey {
                if self.show_history {
                    self.library.reset_view();
                }
                self.show_history = tool == Tool::History && !active;
                self.show_themes = tool == Tool::Settings && !active;
            }
        }
    }
}

#[test]
fn header_layout() {
    let ctx = Context::default();
    fonts(&ctx);
    for scale in [1., 1.25, 1.5, 2.] {
        ctx.set_pixels_per_point(scale);
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let mut right = 620. / 1.05 - 30.;
                for label in [crate::tr("История"), crate::tr("Настройки")] {
                    let text = ui.painter().layout_no_wrap(
                        label.into(),
                        FontId::proportional(15.),
                        Color32::WHITE,
                    );
                    let b = bounds(right, 35., text.size().x);
                    assert!(b.width() >= text.size().x + 61.);
                    assert!(b.left() > 267., "toolbar overlaps update button at {scale}");
                    right = b.left() - 10.;
                }
            });
        });
    }
}
