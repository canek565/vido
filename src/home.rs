use super::*;
pub(super) fn hero(p: &Painter, center: Pos2, k: f32, a: Color32, time: f32, audio: bool) {
    let white = Color32::WHITE;
    let deep = mix(a, Color32::BLACK, 0.54);
    let pale = mix(a, white, 0.58);
    for (i, (x, y, rot)) in [(-72., -19., -0.21), (66., -23., 0.22), (0., 13., -0.085)]
        .into_iter()
        .enumerate()
    {
        let c = center + vec2(x, y + 4. * (time * 1.5 + i as f32 * 2.).sin()) * k;
        let rot = rot + (time * 0.85 + i as f32).sin() * 0.035;
        let at = |x, y| c + emath::Rot2::from_angle(rot) * vec2(x, y) * k;
        let r = Rect::from_center_size(
            c,
            if i == 2 {
                vec2(128., 102.) * k
            } else {
                vec2(96., 92.) * k
            },
        );
        let col = match i {
            0 => mix(a, rgb(0x3953ff), 0.54),
            1 => mix(a, rgb(0xff7bb9), 0.55),
            _ => a,
        };
        for j in (1..=6).rev() {
            gradient(
                p,
                r.translate(vec2(0., j as f32 * k)),
                22. * k,
                rot,
                mix(col, deep, 0.52),
                deep,
            );
        }
        gradient(p, r, 22. * k, rot, mix(col, white, 0.82), col);
        gradient(
            p,
            r.shrink(1.5 * k),
            21. * k,
            rot,
            mix(col, white, 0.39),
            mix(col, deep, 0.22),
        );
        if i == 0 {
            p.add(Shape::convex_polygon(
                vec![at(-24., -21.), at(-24., 10.), at(-1., -5.)],
                white,
                Stroke::NONE,
            ));
        } else if i == 1 || audio {
            for j in -3i32..=3 {
                let h = (18. - j.abs() as f32 * 3.5) * (0.84 + 0.26 * (time * 4. + j as f32).sin());
                let x = if i == 1 { 10. } else { 0. } + j as f32 * if i == 1 { 7. } else { 11. };
                let y = if i == 1 { -9. } else { 0. };
                p.line_segment([at(x, y - h), at(x, y + h)], Stroke::new(k * 5., white));
            }
        } else {
            for (x, y, u, v) in [
                (0., -26., 0., 9.),
                (-15., -5., 0., 10.),
                (15., -5., 0., 10.),
                (-22., 25., 22., 25.),
            ] {
                let ends = [at(x, y), at(u, v)];
                p.line_segment(ends, Stroke::new(8. * k, white));
                for pt in ends {
                    p.circle_filled(pt, 4. * k, white);
                }
            }
        }
    }
    for (x, y, z) in [
        (-121., -57., 9.),
        (116., 41., 8.),
        (-100., 60., 4.),
        (2., -72., 4.),
    ] {
        let mid = center + vec2(x, y) * k;
        let s = z * k * (1. + 0.18 * (time * 2. + x).sin());
        for i in 0..4 {
            let t = emath::Rot2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2);
            p.add(Shape::convex_polygon(
                vec![
                    mid + t * vec2(-s * 0.24, 0.),
                    mid + t * vec2(0., s),
                    mid + t * vec2(s * 0.24, 0.),
                ],
                pale,
                Stroke::NONE,
            ));
        }
    }
}

pub(super) fn scene(p: &Painter, r: Rect, bg: Color32, a: Color32, c: Pos2, time: f32) {
    for i in (1..=64).rev() {
        let t = i as f32 / 64.;
        p.circle_filled(c, 375. * t, mix(bg, a, 0.34 * (1. - t).powi(2)));
    }
    for j in 0..30 {
        let f = j as f32 / 29.;
        let points = (0..=100)
            .map(|i| {
                let u = i as f32 / 100.;
                pos2(
                    r.left() + r.width() * u,
                    c.y + 87. + (u * 6.7 + time.sin() * 0.08 + f * 1.6).sin() * 61. + f * 92.,
                )
            })
            .collect();
        p.add(Shape::line(
            points,
            Stroke::new(0.8_f32, mix(bg, a, 0.06 + 0.16 * (f * 3.14).sin())),
        ));
    }
}

pub(super) fn modes(ui: &mut Ui, q: &mut usize, colors: [Color32; 4]) {
    let [field, fg, hi, a] = colors;
    let key = Id::new("video_quality");
    if *q < MP3 {
        ui.data_mut(|d| d.insert_temp(key, *q));
    }
    let video = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(4);
    let (rail, _) = ui.allocate_exact_size(vec2(258., 38.), Sense::hover());
    ui.painter().rect_filled(rail, 12, field);
    for (i, (name, value)) in [(tr("Видео"), video), ("MP3", MP3), ("WAV", MP3 + 1)]
        .into_iter()
        .enumerate()
    {
        let r = Rect::from_min_size(rail.min + vec2(3. + 84. * i as f32, 3.), vec2(84., 32.));
        let b = ui
            .interact(r, key.with(i), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        if b.clicked() {
            *q = value;
        }
        let active = *q == value;
        b.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, name));
        let t = ui.ctx().animate_bool_with_time(b.id, active, 0.15);
        ui.painter().rect_filled(
            r,
            10,
            mix(
                field,
                a,
                t * 0.33
                    + if b.hovered() || b.has_focus() {
                        0.13
                    } else {
                        0.
                    },
            ),
        );
        if active || b.has_focus() {
            ui.painter().rect_stroke(
                r,
                10,
                Stroke::new(1_f32, mix(field, hi, 0.74)),
                StrokeKind::Inside,
            );
        }
        ui.painter()
            .text(r.center(), Align2::CENTER_CENTER, name, bold(14.), fg);
    }
}
#[test]
fn format_switch_restores_quality() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut q = 2;
    let mut origin = Pos2::ZERO;
    for (tab, expected) in [(None, 2), (Some(1), MP3), (Some(2), MP3 + 1), (Some(0), 2)] {
        let mut input = RawInput::default();
        if let Some(index) = tab {
            let pos = origin + vec2(45. + index as f32 * 84., 19.);
            input.events.push(eframe::egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                input.events.push(eframe::egui::Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
        }
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                origin = ui.next_widget_position();
                modes(ui, &mut q, [Color32::WHITE; 4]);
            });
        });
        assert_eq!(q, expected);
    }
}
