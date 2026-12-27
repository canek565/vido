#[path = "ui_toolbar.rs"]
mod toolbar;
use super::*;
fn rgb(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn fonts(ctx: &Context) {
    let mut d = FontDefinitions::default();
    for (key, file, family) in [
        ("body", "segoeui.ttf", FontFamily::Proportional),
        ("bold", "segoeuib.ttf", FontFamily::Name("bold".into())),
    ] {
        let mut list = d.families[&FontFamily::Proportional].clone();
        #[cfg(target_os = "linux")]
        let font = PathBuf::from("/usr/share/fonts/truetype/dejavu").join(if key == "bold" {
            "DejaVuSans-Bold.ttf"
        } else {
            "DejaVuSans.ttf"
        });
        #[cfg(windows)]
        let font = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_default())
            .join("Fonts")
            .join(file);
        let _ = file;
        if let Ok(bytes) = fs::read(font) {
            d.font_data
                .insert(key.into(), FontData::from_owned(bytes).into());
            list.insert(0, key.into());
        }
        d.families.insert(family, list);
    }
    ctx.set_fonts(d);
}
fn bold(n: f32) -> FontId {
    FontId::new(n, FontFamily::Name("bold".into()))
}
fn gradient(p: &Painter, r: Rect, radius: f32, rot: f32, a: Color32, b: Color32) {
    let mut m = Mesh::default();
    let turn = emath::Rot2::from_angle(rot);
    m.colored_vertex(r.center(), mix(a, b, 0.5));
    for j in 0..4 {
        let sign = [vec2(1., 1.), vec2(-1., 1.), vec2(-1., -1.), vec2(1., -1.)][j];
        for i in 0..=12 {
            let v = sign * (r.size() * 0.5 - Vec2::splat(radius))
                + Vec2::angled((j as f32 + i as f32 / 12.) * std::f32::consts::FRAC_PI_2) * radius;
            m.colored_vertex(
                r.center() + turn * v,
                mix(a, b, 0.5 + v.x / r.width() * 0.62 + v.y / r.height() * 0.38),
            );
        }
    }
    for i in 1..=52 {
        m.add_triangle(0, i, i % 52 + 1);
    }
    p.add(Shape::mesh(m));
}
fn scene(p: &Painter, r: Rect, bg: Color32, a: Color32, compact: bool, time: f32) {
    let k = if compact { 0.69 } else { 0.92 };
    let c = pos2(r.center().x, r.top() + if compact { 103. } else { 136. });
    let glow = mix(bg, a, 0.41);
    for i in (1..=64).rev() {
        let t = i as f32 / 64.;
        p.circle_filled(c, 330. * t, mix(bg, glow, (1. - t).powi(2)));
    }
    for j in 0..42 {
        let f = j as f32 / 41.;
        let points = (0..=100)
            .map(|i| {
                let u = i as f32 / 100.;
                let wave = (u * 6.1 + 0.12 * (time * 0.5).sin() + f * 1.28 - 1.3).sin() * 0.39
                    + (u * 9. - f * 2.1).sin() * 0.26;
                pos2(
                    r.left() + r.width() * u,
                    c.y + k * (100. + wave * 123. + (f - 0.5) * 115.),
                )
            })
            .collect::<Vec<_>>();
        p.add(Shape::line(
            points,
            Stroke::new(0.85_f32, mix(bg, a, 0.10 + 0.23 * (f * 3.14).sin())),
        ));
    }
    let c = c + vec2(0., k * 3. * (time * 1.4).sin());
    let pale = mix(a, Color32::WHITE, 0.66);
    for (x, y, z) in [
        (-81., -27., 7.),
        (79., 15., 8.),
        (68., -41., 3.),
        (-70., 40., 3.),
    ] {
        let mid = c + vec2(x, y) * k;
        let pts = (0..8)
            .map(|i| {
                mid + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4)
                    * k
                    * z
                    * if i % 2 == 0 { 1. } else { 0.29 }
            })
            .collect();
        p.add(Shape::convex_polygon(pts, pale, Stroke::NONE));
    }
    let rot = -0.17;
    let turn = emath::Rot2::from_angle(rot);
    let face = Rect::from_center_size(c, Vec2::splat(95. * k));
    let deep = mix(a, Color32::BLACK, 0.38);
    gradient(p, face.translate(vec2(1., 6.) * k), 28. * k, rot, a, deep);
    gradient(p, face, 28. * k, rot, pale, a);
    gradient(
        p,
        face.shrink(1.5),
        27. * k,
        rot,
        mix(a, Color32::WHITE, 0.37),
        mix(a, deep, 0.3),
    );
    for (dy, col) in [(3., deep), (0., Color32::WHITE)] {
        for (x, y, u, v) in [
            (0., -26., 0., 10.),
            (-18., -5., 0., 13.),
            (18., -5., 0., 13.),
            (-19., 27., 19., 27.),
        ] {
            let ends = [
                c + turn * vec2(x, y + dy) * k,
                c + turn * vec2(u, v + dy) * k,
            ];
            p.line_segment(ends, Stroke::new(9. * k, col));
            for pt in ends {
                p.circle_filled(pt, 4.5 * k, col);
            }
        }
    }
}
fn arrow(p: &Painter, c: Pos2, color: Color32) {
    let s = Stroke::new(2.0f32, color);
    p.line_segment([c - vec2(0., 9.), c + vec2(0., 3.)], s);
    p.add(Shape::line(
        vec![c + vec2(-5., -2.), c + vec2(0., 3.), c + vec2(5., -2.)],
        s,
    ));
    p.add(Shape::line(
        vec![
            c + vec2(-8., 4.),
            c + vec2(-8., 8.),
            c + vec2(8., 8.),
            c + vec2(8., 4.),
        ],
        s,
    ));
}
impl Vido {
    fn choose_folder(&mut self, music: bool) {
        let current = self.folders.for_quality(if music { MP3 } else { 0 });
        let start = if current.is_dir() {
            current.clone()
        } else {
            dirs::download_dir().unwrap_or_else(default_folder)
        };
        let title = if music {
            "Куда сохранять MP3 / WAV?"
        } else if self.folders.music.is_some() {
            "Куда сохранять видео?"
        } else {
            "Куда сохранять видео и музыку?"
        };
        if let Some(dir) = rfd::FileDialog::new()
            .set_directory(start)
            .set_title(title)
            .pick_folder()
        {
            match self.folders.set(&destination_file(), music, dir) {
                Ok(()) => self.error.clear(),
                Err(e) => self.error = format!("Не удалось запомнить папку. {e}"),
            }
        }
    }
    fn music_settings(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong("MP3 / WAV");
            if ui
                .button(if self.folders.music.is_some() {
                    crate::tr("Сменить папку")
                } else {
                    crate::tr("Выбрать отдельную папку")
                })
                .clicked()
            {
                self.choose_folder(true);
            }
            if self.folders.music.is_some()
                && ui
                    .button(crate::tr("Вместе с видео"))
                    .on_hover_text(crate::tr("Только для новых загрузок"))
                    .clicked()
            {
                if let Err(e) = self.folders.reset_music(&destination_file()) {
                    self.error = format!("Не удалось сбросить папку. {e}");
                }
            }
        });
        let path = self.folders.for_quality(MP3).display().to_string();
        ui.add(Label::new(RichText::new(&path).weak().size(13.)).truncate())
            .on_hover_text(path);
    }
    fn destination_row(&mut self, ui: &mut Ui, hi: Color32, sub: Color32) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.;
            let separate = self.folders.music.is_some();
            let music = separate && self.q >= MP3;
            ui.label(
                RichText::new(if music {
                    "MP3"
                } else if separate {
                    crate::tr("Видео")
                } else {
                    crate::tr("Папка")
                })
                .color(sub)
                .size(14.),
            );
            let destination = self.folders.for_quality(self.q);
            let label = destination.to_string_lossy();
            let open = ui
                .add_sized(
                    [ui.available_width() - 245., 32.],
                    Label::new(RichText::new(label.as_ref()).color(hi).size(14.))
                        .truncate()
                        .sense(Sense::click()),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(label.as_ref());
            let choose = ui.add_sized(
                [135., 32.],
                Button::new(
                    RichText::new(crate::tr("Выбрать папку"))
                        .font(bold(14.))
                        .color(hi),
                ),
            );
            let browse = ui.add_sized(
                [86., 32.],
                Button::new(RichText::new(crate::tr("Открыть")).size(14.)),
            );
            if open.clicked() || browse.clicked() {
                if let Err(e) = fs::create_dir_all(destination).and_then(|_| {
                    Command::new(if cfg!(windows) {
                        "explorer.exe"
                    } else {
                        "xdg-open"
                    })
                    .arg(destination)
                    .spawn()
                }) {
                    self.error = format!("Не удалось открыть папку. {e}");
                }
            }
            if choose.clicked() {
                self.choose_folder(music);
            }
        });
    }
}
// Index is persisted in history.json. Append new palettes without reordering.
const THEMES: [(&str, bool, u32, u32, u32); 16] = [
    ("Сирень", false, 0x8150f6, 0x0b0a14, 0x1b1929),
    ("Мята", false, 0x008579, 0x0b0a14, 0x1b1929),
    ("Роза", false, 0xcd3976, 0x0b0a14, 0x1b1929),
    ("Светлая", true, 0x3565dc, 0xeef3fd, 0xffffff),
    ("Океан", false, 0x1674d4, 0x041324, 0x102a45),
    ("Янтарь", false, 0xb65a0a, 0x1a1009, 0x302015),
    ("Хвоя", false, 0x218251, 0x071711, 0x132d21),
    ("Графит", false, 0x586576, 0x08090b, 0x1b1d22),
    ("Вишня", false, 0xc6294c, 0x1c0811, 0x341622),
    ("Лаванда", true, 0x7042bd, 0xf2edff, 0xfbf9ff),
    ("Сакура", true, 0xb32969, 0xffedf4, 0xfff9fc),
    ("Фисташка", true, 0x42722e, 0xedf6df, 0xfafff4),
    ("Персик", true, 0xb64a27, 0xffeee3, 0xfffaf6),
    ("Ледник", true, 0x006e8c, 0xe1f6fa, 0xf7fdff),
    ("Капучино", true, 0x88532e, 0xf4e8d8, 0xfff9f1),
    ("Бирюза", true, 0x00766c, 0xe1f8f3, 0xf8fffc),
];
pub fn theme_index(i: usize) -> usize {
    if i < THEMES.len() {
        i
    } else {
        0
    }
}
fn theme_picker(ui: &mut Ui, selected: &mut usize) -> bool {
    let mut changed = false;
    ui.spacing_mut().item_spacing = vec2(12., 7.);
    ui.add_space(4.);
    ui.horizontal(|ui| {
        for light in [false, true] {
            ui.vertical(|ui| {
                ui.set_width(218.);
                ui.label(
                    RichText::new(if light {
                        crate::tr("Светлые")
                    } else {
                        crate::tr("Тёмные")
                    })
                    .font(bold(15.)),
                );
                for (i, &(name, is_light, accent, base, panel)) in THEMES.iter().enumerate() {
                    if light != is_light {
                        continue;
                    }
                    let (r, b) = ui.allocate_exact_size(vec2(218., 42.), Sense::click());
                    let b = b.on_hover_cursor(CursorIcon::PointingHand);
                    let a = rgb(accent);
                    let fg = if light { rgb(0x182337) } else { Color32::WHITE };
                    let p = ui.painter();
                    gradient(
                        p,
                        r,
                        10.,
                        0.,
                        rgb(base),
                        mix(rgb(panel), a, if b.hovered() { 0.25 } else { 0.08 }),
                    );
                    let c = r.left_center() + vec2(24., 0.);
                    gradient(
                        p,
                        Rect::from_center_size(c, Vec2::splat(23.)),
                        7.,
                        -0.14,
                        mix(a, Color32::WHITE, 0.35),
                        a,
                    );
                    p.text(
                        c + vec2(22., -1.),
                        Align2::LEFT_CENTER,
                        crate::tr(name),
                        bold(15.),
                        fg,
                    );
                    if *selected == i {
                        let mark = r.right_center() - vec2(22., 0.);
                        p.circle_filled(mark, 10., a);
                        p.add(Shape::line(
                            vec![
                                mark + vec2(-5., 0.),
                                mark + vec2(-1., 4.),
                                mark + vec2(5., -4.),
                            ],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        ));
                    }
                    p.rect_stroke(
                        r,
                        10,
                        Stroke::new(
                            if *selected == i { 2.0_f32 } else { 1.0_f32 },
                            if *selected == i || b.hovered() {
                                a
                            } else {
                                mix(rgb(base), fg, 0.18)
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if b.clicked() {
                        *selected = i;
                        changed = true;
                    }
                }
            });
        }
    });
    changed
}
#[test]
fn theme_preferences() {
    assert_eq!(THEMES.iter().filter(|t| t.1).count(), 8);
    for i in 0..THEMES.len() {
        let data = serde_json::to_vec(&(Vec::<PathBuf>::new(), i, 4)).unwrap();
        let (_, saved, _): (Vec<PathBuf>, usize, usize) = serde_json::from_slice(&data).unwrap();
        assert_eq!(theme_index(saved), i);
    }
    assert_eq!(theme_index(usize::MAX), 0);
}
impl eframe::App for Vido {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.jobs.workers.is_empty() && self.rx.is_none() && self.queue.is_empty() {
            self.updates.install(&mut self.inbox);
        }
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let incoming = browser::poll(&mut self.inbox, ctx, &mut self.jobs, &mut self.url);
        self.studio
            .poll(ctx, &mut self.url, &mut self.jobs, incoming);
        let requested = ctx.input(|i| i.viewport().close_requested());
        if requested && !self.jobs.closing {
            self.jobs.request_exit(&self.queue);
        }
        if requested
            && (self.jobs.confirm_exit || self.rx.is_some() || !self.jobs.workers.is_empty())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        self.tick(ctx);
        if self.jobs.closing {
            if self.rx.is_none() && self.jobs.workers.is_empty() {
                let warned = self.jobs.accepted_save_error;
                if self.jobs.paused.is_some() || !self.queue.is_empty() {
                    self.save_queue();
                }
                if self.jobs.queue_save_error && !warned {
                    self.jobs.closing = false;
                    self.jobs.confirm_exit = true;
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            } else {
                self.status = "Сохраняем очередь…".into();
            }
        }

        let theme = self.studio.theme(ctx, self.theme);
        let (_, light, accent, base, surface) = THEMES[theme];
        let [a, bg, panel] = self
            .studio
            .colors(ctx, [rgb(accent), rgb(base), rgb(surface)]);
        let light = self.studio.light(light);
        let [field, fg, sub, line] = {
            let fg = if light { rgb(0x1b2131) } else { rgb(0xfafaff) };
            [
                mix(bg, panel, 0.32),
                fg,
                mix(bg, fg, 0.73),
                mix(panel, fg, 0.20),
            ]
        };
        let hi = mix(a, Color32::WHITE, if light { 0. } else { 0.47 });
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.selection.bg_fill = a;
        v.override_text_color = Some(fg);
        v.window_fill = panel;
        v.panel_fill = panel;
        v.window_stroke = Stroke::new(1.0_f32, line);
        v.extreme_bg_color = field;
        v.widgets.inactive.bg_fill = field;
        v.widgets.inactive.weak_bg_fill = field;
        v.widgets.hovered.weak_bg_fill = mix(panel, a, 0.25);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = 10.into();
            w.bg_stroke = Stroke::new(1.0f32, line);
            w.fg_stroke.color = fg;
        }
        ctx.set_visuals(v);
        CentralPanel::default()
            .frame(Frame::new().fill(bg))
            .show(ctx, |ui| {
                let screen = ui.max_rect();
                let width = (screen.width() - 64.).min(738.);
                let left = screen.center().x - width / 2.;
                let p = ui.painter().clone();
                let compact = screen.height() < 640.
                    || self.rx.is_some()
                    || self.jobs.paused.is_some()
                    || self.recent.is_some();
                let shift = ((screen.height() - 670.) * 0.28).clamp(0., 105.);
                let time = ctx.input(|i| i.time) as f32;
                scene(&p, screen.translate(vec2(0., shift)), bg, a, compact, time); self.studio.background(&p,screen,bg);
                if ctx.input(|i| i.focused) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(48));
                }
                let top = screen.top() + 35.;
                let logo = pos2(screen.left() + 29., top - 14.);
                for (points, color) in [
                    (
                        vec![
                            (0., 0.),
                            (11., 0.),
                            (19., 17.),
                            (27., 0.),
                            (37., 0.),
                            (24., 28.),
                            (14., 28.),
                        ],
                        mix(a, fg, 0.13),
                    ),
                    (vec![(14., 0.), (24., 0.), (19., 10.)], hi),
                ] {
                    let verts: Vec<_> =
                        points.into_iter().map(|(x, y)| logo + vec2(x, y)).collect();
                    if verts.len() == 3 {
                        p.add(Shape::convex_polygon(verts, color, Stroke::NONE));
                    } else {
                        for indices in [[0, 1, 2, 6], [2, 3, 4, 5], [2, 5, 6, 2]] {
                            p.add(Shape::convex_polygon(
                                indices.iter().map(|i| verts[*i]).collect(),
                                color,
                                Stroke::NONE,
                            ));
                        }
                    }
                }
                p.text(
                    logo + vec2(44., 12.),
                    Align2::LEFT_CENTER,
                    "Vido",
                    bold(26.),
                    fg,
                );
                self.updates.draw(
                    ui,
                    Rect::from_min_size(pos2(logo.x + 120., top - 14.), vec2(118., 28.)),
                    sub,
                    self.rx.is_none()
                        && self.jobs.workers.is_empty() && self.jobs.paused.is_none()
                        && self.queue.is_empty()
                        && self.url.is_empty()
                        && !self.jobs.exit_risk(&self.queue).any()
                        && !self.jobs.confirm_exit,
                );
                let end = left + width;
                self.toolbar_buttons(ui, screen, top, [panel, a, hi, fg, line]);
                let y = screen.top() + shift + if compact { 177. } else { 232. };
                let size = (width * 0.071).clamp(30., 47.);
                let mut job = text::LayoutJob::default();
                for (s, col) in [(crate::tr("Скачать "), fg), (crate::tr("видео"), hi), (crate::tr(" по ссылке"), fg)]
                {
                    job.append(
                        s,
                        0.,
                        TextFormat {
                            font_id: bold(size),
                            color: col,
                            extra_letter_spacing: -1.25,
                            ..Default::default()
                        },
                    );
                }
                let title = p.layout_job(job);
                p.galley(
                    pos2(
                        screen.center().x - title.size().x / 2.,
                        y - title.size().y / 2.,
                    ),
                    title,
                    fg,
                );
                p.text(
                    pos2(screen.center().x, y + if compact { 38. } else { 47. }),
                    Align2::CENTER_CENTER,
                    if self.jobs.private {
                        "Без истории · Новые задачи не сохраняются после выхода"
                    } else {
                        crate::tr("Вставьте ссылку, выберите качество и скачайте видео")
                    },
                    FontId::proportional(if compact { 15. } else { 17. }),
                    sub,
                );
                let form_y = y + if compact { 65. } else { 84. };
                ui.scope_builder(
                    UiBuilder::new().max_rect(Rect::from_min_max(
                        pos2(left, form_y),
                        pos2(end, screen.bottom() - 8.),
                    )),
                    |ui| {
                        ui.spacing_mut().item_spacing = vec2(12., 12.);
                        ui.style_mut().override_font_id = Some(FontId::proportional(15.));
                        Frame::new()
                            .fill(self.studio.panel(panel))
                            .corner_radius(20)
                            .stroke(Stroke::new(1.0f32, line))
                            .inner_margin(18)
                            .show(ui, |ui| {
                                ui.set_width(width - 38.);
                                let mut enter = false;
                                Frame::new()
                                    .fill(field)
                                    .corner_radius(12)
                                    .stroke(Stroke::new(1.0f32, line))
                                    .inner_margin(7)
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let (link, _) = ui.allocate_exact_size(
                                                vec2(23., 38.),
                                                Sense::hover(),
                                            );
                                            let d = vec2(3.5, -3.5);
                                            for pt in [link.center() - d, link.center() + d] {
                                                p.circle_stroke(
                                                    pt,
                                                    5.8,
                                                    Stroke::new(1.55_f32, sub),
                                                );
                                            }
                                            p.line_segment(
                                                [link.center() - d, link.center() + d],
                                                Stroke::new(1.7_f32, sub),
                                            );
                                            let res = ui.add_sized(
                                                [ui.available_width() - 228., 38.],
                                                TextEdit::singleline(&mut self.url)
                                                    .frame(false)
                                                    .vertical_align(Align::Center)
                                                    .hint_text(
                                                        RichText::new(crate::tr("Вставьте ссылку на видео"))
                                                            .color(sub),
                                                    )
                                                    .font(FontId::proportional(16.)),
                                            );
                                            enter = res.lost_focus()
                                                && ui.input(|i| i.key_pressed(Key::Enter));
                                            if ui
                                                .add_sized([96., 38.], Button::new(crate::tr("Список")))
                                                .on_hover_text(crate::tr("Добавить несколько ссылок"))
                                                .clicked()
                                            {
                                                if studio::playlist_url(self.url.trim()){self.jobs.append_links(&self.url);self.url.clear();}self.jobs.list = true;
                                            }
                                            if ui
                                                .add_sized(
                                                    [108., 38.],
                                                    Button::new(
                                                        RichText::new(crate::tr("Вставить"))
                                                            .color(hi)
                                                            .font(bold(14.)),
                                                    )
                                                    .fill(mix(panel, a, 0.16))
                                                    .stroke(Stroke::NONE),
                                                )
                                                .clicked()
                                            {
                                                if let Ok(s) = arboard::Clipboard::new()
                                                    .and_then(|mut b| b.get_text())
                                                {
                                                    if s.trim().lines().count() > 1 {
                                                        self.jobs.append_links(&s);
                                                        self.jobs.list = true;
                                                    } else {
                                                        self.url = s.trim().into();
                                                        res.request_focus();
                                                    }
                                                }
                                            }
                                        });
                                    });
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().interact_size.y = 48.;
                                    ui.spacing_mut().button_padding.x = 16.;
                                    let before = self.q;
                                    ComboBox::from_id_salt("quality")
                                        .width((width * 0.34).max(195.))
                                        .selected_text(crate::tr(QUAL[self.q]))
                                        .show_ui(ui, |ui| {
                                            ui.spacing_mut().interact_size.y = 29.;
                                            for (i, s) in QUAL.iter().enumerate() {
                                                ui.selectable_value(&mut self.q, i, crate::tr(s));
                                            }
                                        });
                                    if self.q != before {
                                        self.persist();
                                    }
                                    let label = if self.rx.is_some()
                                        || self.jobs.paused.is_some()
                                        || self.jobs.hold
                                    {
                                        crate::tr("Добавить в очередь")
                                    } else if self.q >= MP3 {
                                        if self.q==MP3 {crate::tr("Скачать MP3")} else {crate::tr("Скачать WAV")}
                                    } else {
                                        crate::tr("Скачать видео")
                                    };
                                    let (r, b) = ui.allocate_exact_size(
                                        vec2(ui.available_width(), 48.),
                                        Sense::click(),
                                    );
                                    let b = b.on_hover_cursor(CursorIcon::PointingHand);
                                    let t = ctx.animate_bool(b.id, b.hovered());
                                    gradient(
                                        &p,
                                        r,
                                        13.,
                                        0.,
                                        mix(a, Color32::WHITE, 0.17 + t * 0.11),
                                        mix(a, Color32::BLACK, 0.13 - t * 0.12),
                                    );
                                    let title =
                                        p.layout_no_wrap(label.into(), bold(17.), Color32::WHITE);
                                    arrow(
                                        &p,
                                        r.center() - vec2(title.size().x / 2. + 6., 0.),
                                        Color32::WHITE,
                                    );
                                    p.galley(
                                        r.center() - title.size() / 2. + vec2(14., -1.),
                                        title,
                                        Color32::WHITE,
                                    );
                                    if b.clicked() || enter {
                                        if studio::playlist_url(self.url.trim())&&self.url.contains("/playlist?"){self.jobs.append_links(&self.url);self.url.clear();self.jobs.list=true;}else{self.enqueue(ctx);}
                                    }
                                });
                                self.destination_row(ui, hi, sub);
                                if !self.url.is_empty() && !self.jobs.details.is_empty() {
                                    ui.add(
                                        Label::new(RichText::new(&self.jobs.details).color(hi))
                                            .truncate(),
                                    )
                                    .on_hover_text(&self.jobs.details);
                                }
                                self.controls(ui, hi);
                                if !self.error.is_empty() {
                                    ui.add(
                                        Label::new(RichText::new(&self.error).color(if light {
                                            rgb(0xb1214a)
                                        } else {
                                            rgb(0xff93aa)
                                        }))
                                        .truncate(),
                                    )
                                    .on_hover_text(&self.error);
                                } else if !self.status.is_empty() {
                                    ui.horizontal(|ui| {
                                        if self.rx.is_some() {
                                            ui.spinner();
                                        }
                                        ui.add(
                                            Label::new(RichText::new(&self.status).color(sub))
                                                .truncate(),
                                        )
                                        .on_hover_text(&self.status);
                                    });
                                    if let Some(fraction) = self.jobs.fraction {
                                        ui.add(
                                            ProgressBar::new(fraction).fill(a).desired_height(5.),
                                        );
                                    }
                                }
                            });
                        if let Some(recent) = &mut self.recent {
                            let hide = Frame::new()
                                .fill(self.studio.panel(panel))
                                .stroke(Stroke::new(1.0_f32, line))
                                .corner_radius(15)
                                .inner_margin(12)
                                .show(ui, |ui| {
                                    ui.set_width(width - 26.);
                                    recent.show(ui, hi)
                                })
                                .inner;
                            if hide {
                                self.recent = None;
                            }
                        } else if self.rx.is_none()
                            && self.jobs.paused.is_none()
                            && !self.jobs.hold
                            && self.jobs.details.is_empty()
                        {
                            ui.add_space(if compact { 0. } else { 9. });
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(
                                        crate::tr("До 8K     •     Без регистрации     •     Видео и аудио"),
                                    )
                                    .color(hi)
                                    .font(bold(14.)),
                                );
                                ui.label(
                                    RichText::new(
                                        "YouTube  ·  TikTok  ·  Instagram  ·  Reddit  ·  и другие",
                                    )
                                    .color(sub)
                                    .size(14.),
                                );
                            });
                        }
                    },
                );
                if ctx.input(|i| !i.raw.dropped_files.is_empty()) && !self.jobs.confirm_exit {
                    self.jobs.show=false;
                    if self.show_history { self.library.reset_view(); }
                    self.show_history=false;
                    self.show_themes=false;
                }
                self.jobs.handle_txt(ctx);
                self.jobs_window(ctx, width);
                self.list_window(ctx, width);
                let mut changed = false;
                let mut settings_open = self.show_themes;
                Window::new(crate::tr("Настройки"))
                    .frame(Frame::window(&ctx.style()).corner_radius(20).inner_margin(16).stroke(Stroke::new(1.0_f32,mix(line,hi,0.26))))
                    .open(&mut settings_open)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .resizable(false)
                    .collapsible(false)
                    .show(ctx, |ui| {
                        ui.set_width(516.);
                        let height=(screen.height()-245.).clamp(285.,420.);
                        ui.spacing_mut().item_spacing.y=10.;
                        toolbar::settings_tabs(ui,&mut self.studio.tab,[field,a,hi,fg,line]);
                        ui.horizontal(|ui|{
                            ui.strong(crate::tr("Язык"));
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|lang::select(ui));
                        });
                        ui.separator();
                        ScrollArea::vertical().id_salt(("preferences",self.studio.tab)).max_height(height).show(ui,|ui| {
                        ui.set_min_height(height-2.);
                        ui.spacing_mut().interact_size.y=27.;
                        if self.studio.tab!=0 {
                            self.studio.preferences(ui);
                            if self.studio.tab == 2 {
                                ui.separator();
                                ui.strong(crate::tr("Темы оформления"));
                                changed = theme_picker(ui, &mut self.theme);
                            }
                            return;
                        }
 if ui.checkbox(&mut self.jobs.private, crate::tr("Без истории до закрытия Vido")).changed() {
                            if self.jobs.private { self.recent = None; }
                            ctx.request_repaint();
                        }
                        if self.jobs.private {
                            ui.weak(crate::tr("Новые задачи не попадут в историю и не восстановятся после выхода."));
                            ui.weak(crate::tr("Файлы остаются на диске. Предпросмотр отключён."));
                        }
                        if ui
                            .add_enabled(
                                !self.jobs.private,
                                Checkbox::new(&mut self.jobs.auto_preview, crate::tr("Предпросмотр ссылок")),
                            )
                            .on_hover_text(
                                "Запрашивать название, автора и длительность до скачивания",
                            )
                            .changed()
                        {
                            if let Err(e) = self.jobs.save_preview() {
                                self.error = format!("Не удалось сохранить настройку. {e}");
                            }
                        }
                        ui.separator();
                        self.speed_settings(ui);
                        ui.separator();
                        self.music_settings(ui);
                        ui.separator();
                        if ui.button(format!("{}  →", crate::tr("Темы оформления"))).clicked() { self.studio.tab = 2; }
                            });
                    });
                self.show_themes = settings_open;
                if changed {
                    self.persist();
                    ctx.request_repaint();
                }
                let closing = ctx.input(|i| i.viewport().close_requested()) || self.jobs.closing;
                self.jobs
                    .observe(if closing { "" } else { self.url.trim() }, ctx);
                let mut export_draft=None;
                let mut reuse = None;
                let mut hist = self.show_history;
                Window::new(crate::tr("История загрузок"))
                    .open(&mut hist)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .resizable(false)
                    .collapsible(false)
                    .show(ctx, |ui| {
                        ui.set_width(width - 40.);
                        ui.spacing_mut().item_spacing = vec2(10., 10.);
                        if ui.button(tr("Открыть файл в Vido…")).clicked(){if let Err(e)=open_player(None){self.error=e.to_string();}}
                        let mut remove = None;
                        let mut toggle = None;
                        if self.library.toolbar(ui, &mut self.history) {
                            self.persist();
                        }
                        let mut matches = self.library.matches(&self.history);
                        if !self.history.is_empty() {
                            self.library.sizes.update(&self.history, ctx);
                            self.library.sizes.controls(ui, &self.history, &matches);
                            self.library.sizes.sort(&self.history, &mut matches);
                            let picked;
                            let indices = if self.library.picks.active {
                                picked = self.library.picks.controls(ui, &self.history, &matches, &self.library.sources);
                                &picked
                            } else {
                                &matches
                            };
                            export_draft = self.library.export.controls(ui, &self.history, indices, &self.library.sources);
                        }
                        if matches.is_empty() && !self.history.is_empty() {
                            ui.label("Ничего не найдено. Измените запрос или фильтр.");
                        }
                        if self.history.is_empty() {
                            let (r, _) =
                                ui.allocate_exact_size(vec2(width - 40., 145.), Sense::hover());
                            let p = ui.painter();
                            let c = r.center();
                            if r.height() > 100. {
                                p.circle_filled(c - vec2(0., 22.), 25., mix(bg, a, 0.15));
                                p.circle_stroke(c - vec2(0., 22.), 11., Stroke::new(1.7_f32, hi));
                                p.add(Shape::line(
                                    vec![
                                        c + vec2(0., -29.),
                                        c + vec2(0., -22.),
                                        c + vec2(5., -19.),
                                    ],
                                    Stroke::new(1.7_f32, hi),
                                ));
                            }
                            p.text(
                                c + vec2(0., if r.height() > 100. { 24. } else { 0. }),
                                Align2::CENTER_CENTER,
                                crate::tr("Здесь появятся скачанные файлы"),
                                FontId::proportional(15.),
                                sub,
                            );
                        }
                        ScrollArea::vertical()
                            .max_height(
                                (screen.height() - if self.library.picks.active {425.} else {382.}).clamp(110., screen.height() * 0.56),
                            )
                            .show(ui, |ui| {
                                for index in matches {
                                    let path = &self.history[index];
                                    if self.library.picks.active {
                                        self.library.picks.row(ui, path, self.library.sources.get(path), hi, panel);
                                        continue;
                                    }
                                    Frame::new()
                                        .fill(self.studio.panel(panel))
                                        .corner_radius(13)
                                        .inner_margin(12)
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                let p = ui.painter().clone();
                                                if self.library.star(ui, path, hi, sub) {
                                                    toggle = Some(index);
                                                }
                                                let ext = path
                                                    .extension()
                                                    .unwrap_or_default()
                                                    .to_string_lossy()
                                                    .to_uppercase();
                                                let (r, _) = ui.allocate_exact_size(
                                                    vec2(52., 34.),
                                                    Sense::hover(),
                                                );
                                                p.rect_filled(r, 8, mix(panel, a, 0.16));
                                                p.text(
                                                    r.center(),
                                                    Align2::CENTER_CENTER,
                                                    ext,
                                                    bold(12.),
                                                    hi,
                                                );
                                                self.covers.draw(ui,path,r); let name = path
                                                    .file_stem()
                                                    .unwrap_or_default()
                                                    .to_string_lossy();
                                                let name_width =
                                                    (ui.available_width() - 286.).max(62.);
                                                ui.vertical(|ui| {
                                                    ui.set_width(name_width);
                                                    ui.spacing_mut().item_spacing.y = 1.;
                                                    ui.add(Label::new(name.as_ref()).truncate())
                                                        .on_hover_text(path.display().to_string());
                                                    let date = self
                                                        .library
                                                        .dates
                                                        .get(path)
                                                        .map_or("Без даты", |(_, s)| {
                                                            s.as_str()
                                                        });
                                                    let size = format!(
                                                        "{}  •  {}",
                                                        self.library.sizes.label(path),
                                                        date
                                                    );
                                                    ui.add(
                                                        Label::new(
                                                            RichText::new(&size)
                                                                .size(12.)
                                                                .color(sub),
                                                        )
                                                        .truncate(),
                                                    )
                                                    .on_hover_text(size);
                                                });
                                                let play =
                                                    Button::new(RichText::new(crate::tr("Открыть")).color(hi))
                                                        .fill(mix(panel, a, 0.16));
                                                if ui
                                                    .add_sized([82., 34.], play)
                                                    .on_hover_text(
                                                        "Открыть в проигрывателе по умолчанию",
                                                    )
                                                    .clicked()
                                                {
                                                    self.library.actions.open(
                                                        ctx,
                                                        path.clone(),
                                                        true,
                                                    );
                                                }
                                                if ui
                                                    .add_sized([72., 34.], Button::new(crate::tr("Убрать")))
                                                    .on_hover_text("Только из истории")
                                                    .clicked()
                                                {
                                                    remove = Some(index);
                                                }
                                                if ui
                                                    .add_sized([96., 34.], Button::new(crate::tr("Показать")))
                                                    .clicked()
                                                {
                                                    self.library.actions.open(
                                                        ctx,
                                                        path.clone(),
                                                        false,
                                                    );
                                                }
                                            });
                                            if let Some(link) = self.library.sources.get(path) {
                                                if sources::row(ui, link, &self.url) {
                                                    reuse = Some(link.clone());
                                                }
                                            }
                                        });
                                }
                            });
                        if let Some(i) = toggle {
                            self.library.toggle(&self.history[i]);
                            self.persist();
                        }
                        if let Some(i) = remove {
                            self.library.remove(&mut self.history, i);
                            self.persist();
                        }
                    });
                if self
                    .recent
                    .as_ref()
                    .is_some_and(|r| !r.listed(&self.history))
                {
                    self.recent = None;
                }
                if let Some(links)=export_draft{
                    self.jobs.append_links(&links);
                    self.jobs.list=true;
                    hist=false;
                    ctx.request_repaint();
                }
                if let Some(link) = reuse {
                    self.url = link;
                    hist = false;
                    ctx.request_repaint();
                }
                if self.show_history && !hist {
                    self.library.reset_view();
                }
                self.show_history = hist;
            });
        if !self.jobs.confirm_exit && ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let layer = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("txt-drop")));
            let screen = ctx.screen_rect();
            layer.rect_filled(screen, 0, Color32::from_black_alpha(155));
            let area = Rect::from_center_size(screen.center(), vec2(396., 108.));
            layer.rect_filled(area, 18, panel);
            layer.rect_stroke(area, 18, Stroke::new(2.0_f32, hi), StrokeKind::Inside);
            layer.text(
                area.center() - vec2(0., 13.),
                Align2::CENTER_CENTER,
                "Отпустите TXT со ссылками",
                bold(19.),
                fg,
            );
            layer.text(
                area.center() + vec2(0., 16.),
                Align2::CENTER_CENTER,
                "Сначала откроется список для проверки",
                FontId::proportional(14.),
                sub,
            );
        }
        if self.show_history && !self.jobs.confirm_exit {
            self.library.picks.editor(ctx, hi);
        }
        self.jobs.exit_dialog(ctx, &self.queue);
    }
}
