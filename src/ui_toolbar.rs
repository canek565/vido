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
            let fill = if active { 0.28 } else { 0.07 + hover * 0.16 };
            p.rect_filled(b, 13, mix(panel, accent, fill));
            let outline = if active || response.has_focus() {
                hi
            } else {
                mix(line, hi, 0.18 + hover * 0.55)
            };
            p.rect_stroke(b, 13, Stroke::new(1.0_f32, outline), StrokeKind::Inside);
            p.circle_filled(
                b.left_center() + vec2(26., 0.),
                15.,
                mix(panel, accent, 0.19 + hover * 0.12),
            );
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

pub(super) fn settings_tabs(ui: &mut Ui, tab: &mut usize, colors: [Color32; 5]) {
    let [field, accent, hi, fg, line] = colors;
    let labels = [
        tr("Основные"),
        tr("Загрузка"),
        tr("Дизайн"),
        if cfg!(windows) { "Windows" } else { "Linux" },
    ];
    let (rail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 76.), Sense::hover());
    ui.painter().rect_filled(rail, 16, field);
    let inner = rail.shrink(5.);
    let width = inner.width() / 4.;
    for (i, label) in labels.into_iter().enumerate() {
        let r = Rect::from_min_size(
            inner.min + vec2(i as f32 * width, 0.),
            vec2(width, inner.height()),
        )
        .shrink2(vec2(2., 0.));
        let resp = ui
            .interact(r, ui.id().with(("settings_tab", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *tab = i;
        }
        let selected = *tab == i;
        resp.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, selected, label)
        });
        let hot =
            ui.ctx()
                .animate_bool_with_time(resp.id, resp.hovered() || resp.has_focus(), 0.14);
        let active = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("selected"), selected, 0.16);
        let p = ui.painter();
        p.rect_filled(r, 12, mix(field, accent, active * 0.28 + hot * 0.10));
        if selected || resp.has_focus() {
            p.rect_stroke(
                r,
                12,
                Stroke::new(1.0_f32, mix(line, hi, 0.7)),
                StrokeKind::Inside,
            );
        }
        let c = r.center_top() + vec2(0., 21. - hot * 2.);
        let ink = mix(fg, hi, 0.55 + active * 0.45);
        let pen = Stroke::new(1.8_f32, ink);
        let segment = |a: Vec2, b: Vec2| {
            p.line_segment([c + a, c + b], pen);
        };
        match i {
            0 => {
                for (x, y) in [(-3., -6.), (4., 0.), (-2., 6.)] {
                    segment(vec2(-9., y), vec2(x - 2., y));
                    segment(vec2(x + 2., y), vec2(9., y));
                    p.circle_stroke(c + vec2(x, y), 2., pen);
                }
            }
            1 => {
                segment(vec2(0., -9.), vec2(0., 4.));
                for x in [-1., 1.] {
                    segment(vec2(x * 5., -1.), vec2(0., 4.));
                    segment(vec2(x * 8., 5.), vec2(x * 8., 9.));
                }
                segment(vec2(-8., 9.), vec2(8., 9.));
            }
            2 => {
                for (x, y) in [(-4., -3.), (4., -3.), (0., 4.)] {
                    p.circle_stroke(c + vec2(x, y), 5.4, pen);
                }
            }
            _ => {
                p.rect_stroke(
                    Rect::from_center_size(c - vec2(0., 2.), vec2(20., 14.)),
                    3,
                    pen,
                    StrokeKind::Middle,
                );
                segment(vec2(0., 5.), vec2(0., 9.));
                segment(vec2(-5., 9.), vec2(5., 9.));
            }
        }
        p.text(
            r.center_bottom() - vec2(0., 18.),
            Align2::CENTER_CENTER,
            label,
            bold(14.),
            fg,
        );
    }
}
