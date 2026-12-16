#![cfg_attr(not(test), windows_subsystem = "windows")]
use eframe::egui::*;
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
};
const QUAL: [&str; 9] = [
    "Лучшее",
    "8K",
    "4K",
    "1440p",
    "1080p • до 60 fps",
    "720p",
    "480p",
    "144p",
    "MP3",
];
fn folder() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap())
        .join("Vido")
}
fn settings() -> PathBuf {
    dirs::data_local_dir()
        .unwrap()
        .join("Vido")
        .join("history.json")
}
fn command(path: PathBuf) -> Command {
    let mut c = Command::new(path);
    c.creation_flags(0x08000000);
    c
}
enum Event {
    Progress(String),
    Done(Result<PathBuf, String>),
}
fn download(url: String, q: usize, tx: &Sender<Event>) -> Result<PathBuf, String> {
    #[cfg(test)]
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-bin");
    #[cfg(not(test))]
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let out = folder();
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut c = command(dir.join("yt-dlp.exe"));
    c.current_dir(&out)
        .args([
            "--ignore-config",
            "--no-playlist",
            "--no-simulate",
            "--windows-filenames",
            "--trim-filenames",
            "145",
            "--newline",
            "--encoding",
            "utf-8",
            "--progress",
            "--progress-template",
            "download:PROG:%(progress._percent_str)s  %(progress._speed_str)s",
            "--print",
            "after_move:FILE:%(filepath)s",
            "--ffmpeg-location",
        ])
        .arg(&dir)
        .arg("--js-runtimes")
        .arg(format!("node:{}", dir.join("node.exe").display()))
        .args(["-N", "4"]);
    // Set one output template per quality so different sizes can coexist.
    let template = if q == 8 {
        "%(title).120s [%(id)s] - MP3.%(ext)s"
    } else {
        "%(title).120s [%(id)s] - %(height)sp.%(ext)s"
    };
    c.args(["-o", template]);
    if q == 8 {
        c.args([
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "-f",
            "ba/b",
        ]);
    } else {
        let h = [65535, 4320, 2160, 1440, 1080, 720, 480, 144][q];
        let f = format!("bv[height<={h}]+ba/b[height<={h}]/wv+ba/w");
        c.args([
            "-f",
            &f,
            "-S",
            "res,fps:60,vcodec:h264,acodec:m4a",
            "--merge-output-format",
            "mp4/mkv",
        ]);
    }
    let mut child = c
        .args(["--", &url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let err = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        BufReader::new(err)
            .lines()
            .map_while(Result::ok)
            .last()
            .unwrap_or_default()
    });
    let mut file = None;
    for l in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        if let Some(p) = l.strip_prefix("FILE:") {
            file = Some(PathBuf::from(p))
        }
        if let Some(p) = l.strip_prefix("PROG:") {
            let _ = tx.send(Event::Progress(p.trim().to_owned()));
        }
    }
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    let msg = errors.join().unwrap_or_default();
    if ok {
        if let Some(path) = file.filter(|p| p.metadata().is_ok_and(|m| m.len() > 0)) {
            let audio = command(dir.join("ffmpeg.exe"))
                .args(["-v", "error", "-i"])
                .arg(&path)
                .args(["-map", "0:a:0", "-t", "1", "-f", "null", "-"])
                .status();
            if !audio.is_ok_and(|s| s.success()) {
                return Err("Файл сохранён, но не удалось подтвердить звук".into());
            }
            return Ok(path);
        }
    }
    Err(if msg.is_empty() {
        "Файл не найден".into()
    } else {
        msg.chars().take(155).collect()
    })
}
struct Vido {
    url: String,
    q: usize,
    theme: usize,
    history: Vec<PathBuf>,
    queue: VecDeque<(String, usize)>,
    rx: Option<Receiver<Event>>,
    status: String,
    error: String,
}
impl Vido {
    fn persist(&self) {
        let p = settings();
        let _ = fs::create_dir_all(p.parent().unwrap());
        let _ = fs::write(
            p,
            serde_json::to_vec(&(&self.history, self.theme, self.q)).unwrap(),
        );
    }
    fn tick(&mut self, ctx: &Context) {
        if let Some(rx) = &self.rx {
            let events: Vec<_> = rx.try_iter().collect();
            for e in events {
                match e {
                    Event::Progress(s) => self.status = s,
                    Event::Done(r) => {
                        self.rx = None;
                        match r {
                            Ok(p) => {
                                self.status = "Готово • Файл сохранён".into();
                                self.history.retain(|x| x != &p);
                                self.history.insert(0, p);
                                self.history.truncate(80);
                                self.persist()
                            }
                            Err(e) => {
                                self.status = "Загрузка не удалась".into();
                                self.error = e
                            }
                        }
                    }
                }
            }
        }
        if self.rx.is_none() {
            if let Some((url, q)) = self.queue.pop_front() {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                self.status = format!("Получаем видео • {}", QUAL[q]);
                std::thread::spawn(move || {
                    let r = download(url, q, &tx);
                    let _ = tx.send(Event::Done(r));
                });
            }
        }
        if self.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

impl eframe::App for Vido {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        let accents = [
            Color32::from_rgb(126, 77, 239),
            Color32::from_rgb(0, 133, 124),
            Color32::from_rgb(185, 65, 119),
            Color32::from_rgb(54, 99, 218),
        ];
        let a = accents[self.theme];
        let light = self.theme == 3;
        let mut v = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.selection.bg_fill = a;
        v.panel_fill = if light {
            Color32::from_rgb(242, 245, 252)
        } else {
            Color32::from_rgb(15, 15, 25)
        };
        v.widgets.inactive.bg_fill = if light {
            Color32::WHITE
        } else {
            Color32::from_rgb(42, 41, 60)
        };
        v.widgets.hovered.bg_fill = a;
        ctx.set_visuals(v);
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(28),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                ui.spacing_mut().button_padding = vec2(13., 8.);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(36., 36.), Sense::hover());
                    ui.painter().rect_filled(r, 10., a);
                    ui.painter().arrow(
                        r.center() - vec2(0., 10.),
                        vec2(0., 17.),
                        Stroke::new(3.0f32, Color32::WHITE),
                    );
                    ui.painter().hline(
                        r.x_range().shrink(9.),
                        r.center().y + 11.,
                        Stroke::new(2.0f32, Color32::WHITE),
                    );
                    ui.label(RichText::new("Vido").strong().size(27.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Папка загрузок").clicked() {
                            let _ = fs::create_dir_all(folder());
                            let _ = Command::new("explorer.exe").arg(folder()).spawn();
                        }
                        for (i, color) in accents.iter().enumerate() {
                            let (r, res) = ui.allocate_exact_size(vec2(22., 26.), Sense::click());
                            ui.painter().circle_filled(r.center(), 8., *color);
                            if self.theme == i {
                                ui.painter().circle_stroke(
                                    r.center(),
                                    11.,
                                    Stroke::new(1.0f32, *color),
                                );
                            }
                            if res
                                .on_hover_text(["Сирень", "Мята", "Роза", "Светлая"][i])
                                .clicked()
                            {
                                self.theme = i;
                                self.persist();
                            }
                        }
                    });
                });
                ui.add_space(22.);
                ui.label(RichText::new("Скачать по ссылке").size(29.).strong());
                ui.weak(
                    "YouTube   •   TikTok   •   Instagram   •   Reddit   •   и другие платформы",
                );
                ui.add_space(6.);
                Frame::new()
                    .inner_margin(18)
                    .corner_radius(18)
                    .fill(if light {
                        Color32::WHITE
                    } else {
                        Color32::from_rgb(28, 27, 43)
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let field = ui.add_sized(
                                [ui.available_width() - 110., 44.],
                                TextEdit::singleline(&mut self.url)
                                    .hint_text("https://…")
                                    .margin(12.)
                                    .font(TextStyle::Body),
                            );
                            if ui.add_sized([100., 44.], Button::new("Вставить")).clicked()
                            {
                                if let Ok(s) =
                                    arboard::Clipboard::new().and_then(|mut b| b.get_text())
                                {
                                    self.url = s.trim().into();
                                }
                            }
                            if self.url.is_empty() {
                                field.request_focus();
                            }
                        });
                        ui.spacing_mut().interact_size.y = 42.;
                        ui.horizontal(|ui| {
                            ComboBox::from_id_salt("quality")
                                .width(185.)
                                .selected_text(QUAL[self.q])
                                .show_ui(ui, |ui| {
                                    for (i, s) in QUAL.iter().enumerate() {
                                        ui.selectable_value(&mut self.q, i, *s);
                                    }
                                });
                            let label = if self.rx.is_some() {
                                "Добавить в очередь"
                            } else if self.q == 8 {
                                "Скачать MP3"
                            } else {
                                "Скачать видео"
                            };
                            if ui
                                .add_sized(
                                    [ui.available_width(), 44.],
                                    Button::new(
                                        RichText::new(label)
                                            .color(Color32::WHITE)
                                            .strong()
                                            .size(17.),
                                    )
                                    .fill(a)
                                    .corner_radius(10),
                                )
                                .clicked()
                                || ui.input(|i| i.key_pressed(Key::Enter))
                            {
                                let url = self.url.trim();
                                if url.starts_with("https://") || url.starts_with("http://") {
                                    self.queue.push_back((url.to_owned(), self.q));
                                    self.url.clear();
                                    self.error.clear();
                                    self.persist();
                                    ctx.request_repaint();
                                } else {
                                    self.error =
                                        "Вставьте ссылку на видео, начиная с https://".into();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if self.rx.is_some() {
                                ui.spinner();
                            }
                            ui.label(&self.status);
                            if !self.queue.is_empty() {
                                ui.weak(format!("В очереди: {}", self.queue.len()));
                            }
                        });
                        if !self.error.is_empty() {
                            ui.colored_label(Color32::from_rgb(228, 92, 104), &self.error);
                        }
                    });
                ui.add_space(7.);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("История").size(20.).strong());
                    ui.weak(self.history.len().to_string());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.history.is_empty() && ui.small_button("Очистить список").clicked()
                        {
                            self.history.clear();
                            self.persist();
                        }
                    });
                });
                ui.separator();
                if self.history.is_empty() {
                    ui.add_space(16.);
                    ui.vertical_centered(|ui| {
                        ui.weak("Здесь появятся сохранённые файлы");
                    });
                }
                ScrollArea::vertical().show(ui, |ui| {
                    for p in &self.history {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [ui.available_width() - 108., 33.],
                                Label::new(p.file_name().unwrap_or_default().to_string_lossy())
                                    .truncate(),
                            );
                            if ui.button("Показать").clicked() {
                                let _ = Command::new("explorer.exe").arg("/select,").arg(p).spawn();
                            }
                        });
                    }
                });
            });
    }
}
fn main() -> eframe::Result {
    let (history, t, q): (Vec<PathBuf>, usize, usize) = fs::read(settings())
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or((vec![], 0, 4));
    let icon = IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 256,
        height: 256,
    };
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([740., 560.])
            .with_min_inner_size([570., 485.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Vido",
        opts,
        Box::new(move |cc| {
            cc.egui_ctx
                .set_pixels_per_point(cc.egui_ctx.pixels_per_point() * 1.05);
            Ok(Box::new(Vido {
                url: String::new(),
                q: q.min(8),
                theme: t.min(3),
                history,
                queue: VecDeque::new(),
                rx: None,
                status: "Качество и частота кадров зависят от оригинала".into(),
                error: String::new(),
            }))
        }),
    )
}

#[test]
#[ignore = "Downloads public videos with the packaged helpers"]
fn youtube_files() {
    let (tx, _rx) = mpsc::channel();
    let mut ok = 0;
    for id in ["YboUUyuEgIM", "LXb3EKWsInQ", "WhWc3b3KhnY"] {
        let result = download(format!("https://youtu.be/{id}"), 4, &tx);
        println!("{id}: {result:?}");
        if result.is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 3);
}
