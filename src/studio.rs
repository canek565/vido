use super::*;
use std::time::{Duration, Instant};
const FORMATS: [&str; 4] = ["Авто", "MP4", "MKV", "WebM"];
#[derive(Default, Clone)]
pub struct Options {
    format: usize,
    subs: bool,
    cover: bool,
    clip: bool,
    start: u32,
    end: u32,
    limit: u32,
}
impl Options {
    pub fn webm(&self) -> bool {
        self.format == 3
    }
    pub fn apply(&self, c: &mut Command, q: usize, template: &str) -> Result<(), String> {
        let mut suffix = String::new();
        if self.clip {
            if self.start >= self.end {
                return Err("Конец фрагмента должен быть позже начала".into());
            }
            c.args([
                "--download-sections",
                &format!("*{}-{}", self.start, self.end),
                "--force-keyframes-at-cuts",
            ]);
            suffix += &format!(" [{}-{}]", self.start, self.end);
        }
        if self.subs {
            c.args([
                "--write-subs",
                "--sub-langs",
                "ru,uk,en",
                "--sub-format",
                "vtt/best",
            ]);
        }
        if self.cover {
            c.arg("--write-thumbnail");
        }
        if self.limit > 0 {
            c.args(["--max-filesize", &format!("{}M", self.limit)]);
        }
        if q < MP3 && self.format > 0 {
            let f = FORMATS[self.format].to_ascii_lowercase();
            if self.format == 2 {
                c.args(["--remux-video", "mkv"]);
            } else {
                c.args(["--recode-video", &f]);
            }
            if self.webm() {
                c.args(["--postprocessor-args","VideoConvertor+ffmpeg_o:-c:v libvpx-vp9 -row-mt 1 -threads 4 -deadline good -cpu-used 5 -crf 31 -b:v 0 -c:a libopus"]);
            }
            suffix += &format!(" - {f}");
        }
        c.args([
            "-o",
            &template.replace(".%(ext)s", &format!("{suffix}.%(ext)s")),
        ]);
        Ok(())
    }
}
type Config = (
    usize,
    bool,
    bool,
    u32,
    bool,
    bool,
    bool,
    bool,
    bool,
    [[u8; 3]; 3],
    Option<PathBuf>,
    usize,
    bool,
);
pub struct Studio {
    presets: Vec<[[u8; 3]; 3]>,
    pub options: Options,
    pub tab: usize,
    notify: bool,
    clipboard: bool,
    system: bool,
    glass: bool,
    custom: bool,
    palette: [[u8; 3]; 3],
    wall: Option<PathBuf>,
    pub parallel: usize,
    tray: bool,
    clip_sequence: u32,
    checked: Instant,
    texture: Option<TextureHandle>,
    image: Option<Receiver<Option<ColorImage>>>,
    list: Option<PlaylistRead>,
    range: Option<(u32, u32)>,
    list_error: String,
    msg: String,
    saved: Config,
    transition: Option<([Color32; 3], [Color32; 3], f64)>,
    pub hidden: Option<std::process::Child>,
}
#[link(name = "user32")]
extern "system" {
    fn GetClipboardSequenceNumber() -> u32;
}
fn clipboard_sequence() -> u32 {
    // This call returns only the change counter, without opening the clipboard.
    unsafe { GetClipboardSequenceNumber() }
}
fn path() -> PathBuf {
    settings().with_file_name("studio.json")
}
fn image(path: PathBuf, w: usize, h: usize) -> Option<ColorImage> {
    let data = command(helpers().join("ffmpeg.exe"))
        .args([
            "-v",
            "error",
            "-nostdin",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .output()
        .ok()?;
    (data.status.success() && data.stdout.len() == w * h * 4)
        .then(|| ColorImage::from_rgba_unmultiplied([w, h], &data.stdout))
}
fn powershell(script: &str) -> Command {
    let mut c = command(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
            .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
    );
    c.args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script]);
    c
}
pub fn playlist_url(s: &str) -> bool {
    if !queue::valid(s) {
        return false;
    }
    url::Url::parse(s).is_ok_and(|u| {
        matches!(
            u.host_str(),
            Some(
                "youtube.com"
                    | "www.youtube.com"
                    | "m.youtube.com"
                    | "youtu.be"
                    | "music.youtube.com"
            )
        ) && u.query_pairs().any(|(k, v)| k == "list" && !v.is_empty())
    })
}

struct PlaylistRead {
    original: String,
    child: std::process::Child,
    results: Receiver<String>,
    started: Instant,
}
impl Drop for PlaylistRead {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
fn parse_ids(reader: impl BufRead) -> String {
    let mut known = std::collections::HashSet::new();
    reader
        .lines()
        .map_while(Result::ok)
        .filter(|id| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                && known.insert(id.clone())
        })
        .map(|id| format!("https://youtu.be/{id}"))
        .collect::<Vec<_>>()
        .join("\n")
}
impl PlaylistRead {
    fn start(s: &str, range: Option<(u32, u32)>) -> Result<Self, String> {
        if !playlist_url(s.trim()) {
            return Err("YouTube URL".into());
        }
        let mut c = command(helpers().join("yt-dlp.exe"));
        c.args([
            "--ignore-config",
            "--flat-playlist",
            "--yes-playlist",
            "--ignore-errors",
            "--socket-timeout",
            "12",
            "--print",
            "%(id)s",
        ]);
        if let Some((a, b)) = range {
            if a == 0 || a > b {
                return Err(tr("Конец диапазона меньше начала").into());
            }
            c.args(["--playlist-items", &format!("{a}:{b}")]);
        }
        let mut child = c
            .args(["--", s.trim()])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let out = child.stdout.take().unwrap();
        let (tx, results) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(parse_ids(BufReader::new(out)));
        });
        Ok(Self {
            original: s.into(),
            child,
            results,
            started: Instant::now(),
        })
    }
}
impl Studio {
    pub fn load() -> Self {
        let cfg: Config = fs::read(path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or((
                0,
                false,
                false,
                0,
                false,
                false,
                false,
                false,
                false,
                [[133, 91, 245], [16, 16, 30], [34, 32, 55]],
                None,
                1,
                false,
            ));
        let mut s = Self {
            presets: fs::read(path().with_file_name("palettes.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
            options: Options {
                format: cfg.0.min(3),
                subs: cfg.1,
                cover: cfg.2,
                limit: cfg.3,
                end: 60,
                ..Default::default()
            },
            tab: 0,
            notify: cfg.4,
            clipboard: cfg.5,
            system: cfg.6,
            glass: cfg.7,
            custom: cfg.8,
            palette: cfg.9,
            wall: cfg.10.clone(),
            parallel: cfg.11.clamp(1, 3),
            tray: cfg.12,
            clip_sequence: clipboard_sequence(),
            checked: Instant::now(),
            texture: None,
            image: None,
            list: None,
            range: None,
            list_error: String::new(),
            msg: String::new(),
            saved: cfg,
            transition: None,
            hidden: None,
        };
        s.load_wall();
        s
    }
    fn load_wall(&mut self) {
        self.texture = None;
        let glass = self.glass;
        self.image = self.wall.clone().map(|p| {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(if glass {
                    image(p, 96, 60)
                } else {
                    image(p, 1280, 800)
                });
            });
            rx
        });
    }
    pub fn tabs(&mut self, ui: &mut Ui) {
        lang::select(ui);
        ui.horizontal_wrapped(|ui| {
            for (i, n) in [
                crate::tr("Основные"),
                crate::tr("Загрузка"),
                crate::tr("Дизайн"),
                "Windows",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, *n);
            }
        });
        ui.separator();
    }
    pub fn preferences(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 10.;
        match self.tab {
            1 => {
                ui.strong(crate::tr("Параметры при старте задачи"));
                ui.horizontal(|ui| {
                    ui.label(crate::tr("Видео"));
                    for (i, f) in FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut self.options.format, i, crate::tr(f));
                    }
                });
                ui.weak(crate::tr("Конвертация может занять время. Для аудио выберите MP3 или WAV в главном окне."));
                ui.checkbox(
                    &mut self.options.cover,
                    crate::tr("Сохранить обложку рядом с файлом"),
                );
                ui.checkbox(
                    &mut self.options.subs,
                    crate::tr("Субтитры RU, UK и EN при наличии"),
                );
                ui.horizontal(|ui| {
                    ui.label(crate::tr("Лимит исходного потока"));
                    ui.add(
                        DragValue::new(&mut self.options.limit)
                            .range(0..=100000)
                            .suffix(" МиБ"),
                    );
                    ui.weak(crate::tr("0 — без лимита"));
                });
                ui.horizontal(|ui| {
                    ui.label(crate::tr("Одновременные загрузки"));
                    for n in 1..=3 {
                        ui.selectable_value(&mut self.parallel, n, n.to_string());
                    }
                });
                ui.separator();
                ui.checkbox(
                    &mut self.options.clip,
                    crate::tr("Скачать фрагмент · до закрытия Vido"),
                );
                if self.options.clip {
                    ui.horizontal(|ui| {
                        ui.label(crate::tr("От"));
                        ui.add(DragValue::new(&mut self.options.start).suffix(" с"));
                        ui.label(crate::tr("до"));
                        ui.add(DragValue::new(&mut self.options.end).suffix(" с"));
                    });
                    if self.options.end <= self.options.start {
                        ui.colored_label(Color32::RED, crate::tr("Проверьте конец фрагмента"));
                    }
                }
            }
            2 => {
                ui.checkbox(
                    &mut self.system,
                    crate::tr("Светлая или тёмная тема как в Windows"),
                );
                if ui
                    .checkbox(&mut self.glass, crate::tr("Матовое стекло"))
                    .changed()
                {
                    self.load_wall();
                }
                ui.checkbox(&mut self.custom, crate::tr("Моя палитра"));
                if self.custom {
                    for (i, label) in [crate::tr("Акцент"), crate::tr("Фон"), crate::tr("Карточки")]
                        .iter()
                        .enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.color_edit_button_srgb(&mut self.palette[i]);
                            ui.label(*label);
                        });
                    }
                }
                if self.custom {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button("+")
                            .on_hover_text(crate::tr("Сохранить палитру"))
                            .clicked()
                            && !self.presets.contains(&self.palette)
                        {
                            self.presets.push(self.palette);
                            let _ = fs::create_dir_all(path().parent().unwrap());
                            let _ = fs::write(
                                path().with_file_name("palettes.json"),
                                serde_json::to_vec(&self.presets).unwrap(),
                            );
                        }
                        for (i, colors) in self.presets.iter().enumerate() {
                            let [r, g, b] = colors[0];
                            if ui
                                .add(
                                    Button::new(format!("{}", i + 1))
                                        .fill(Color32::from_rgb(r, g, b)),
                                )
                                .clicked()
                            {
                                self.palette = *colors;
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(crate::tr("Выбрать фон…")).clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Изображения", &["png", "jpg", "jpeg", "webp", "bmp"])
                            .pick_file()
                        {
                            self.wall = Some(p);
                            self.load_wall();
                        }
                    }
                    if self.wall.is_some() && ui.button(crate::tr("Убрать фон")).clicked()
                    {
                        self.wall = None;
                        self.load_wall();
                    }
                });
            }
            _ => {
                ui.checkbox(
                    &mut self.notify,
                    crate::tr("Уведомления о завершении загрузки"),
                );
                ui.checkbox(
                    &mut self.clipboard,
                    crate::tr("Подставлять новые ссылки из буфера обмена"),
                );
                ui.weak(crate::tr(
                    "Только при активном окне и пустом поле. Отключено в режиме «Без истории».",
                ));
                ui.checkbox(
                    &mut self.tray,
                    crate::tr("При сворачивании скрывать Vido в трей"),
                );
            }
        }
        let c = (
            self.options.format,
            self.options.subs,
            self.options.cover,
            self.options.limit,
            self.notify,
            self.clipboard,
            self.system,
            self.glass,
            self.custom,
            self.palette,
            self.wall.clone(),
            self.parallel,
            self.tray,
        );
        if serde_json::to_vec(&self.saved).ok() != serde_json::to_vec(&c).ok() {
            if fs::create_dir_all(path().parent().unwrap())
                .and_then(|_| fs::write(path(), serde_json::to_vec(&c).unwrap()))
                .is_ok()
            {
                self.saved = c
            } else {
                self.msg = "Не удалось сохранить настройки".into();
            }
        }
        if !self.msg.is_empty() {
            ui.label(&self.msg);
        }
    }
    pub fn light(&self, light: bool) -> bool {
        if self.custom {
            let [r, g, b] = self.palette[2];
            (r as u32 * 3 + g as u32 * 6 + b as u32) > 1420
        } else {
            light
        }
    }
    pub fn theme(&self, ctx: &Context, t: usize) -> usize {
        if self.system {
            if ctx.system_theme() == Some(Theme::Light) {
                3
            } else {
                0
            }
        } else {
            t
        }
    }
    pub fn colors(&mut self, ctx: &Context, base: [Color32; 3]) -> [Color32; 3] {
        let target = if self.custom {
            self.palette.map(|[r, g, b]| Color32::from_rgb(r, g, b))
        } else {
            base
        };
        let now = ctx.input(|i| i.time);
        let (from, to, start) = self.transition.get_or_insert((target, target, now - 1.));
        if *to != target {
            *from = *to;
            *to = target;
            *start = now
        }
        let f = ((now - *start) / 0.32).clamp(0., 1.) as f32;
        if f < 1. {
            ctx.request_repaint();
        }
        std::array::from_fn(|i| from[i].lerp_to_gamma(to[i], f * f * (3. - 2. * f)))
    }
    pub fn background(&mut self, p: &Painter, r: Rect, bg: Color32) {
        if let Some(rx) = &self.image {
            if let Ok(tex) = rx.try_recv() {
                self.image = None;
                self.texture = tex.map(|im| p.ctx().load_texture("wall", im, Default::default()));
                if self.texture.is_none() {
                    self.msg = "Не удалось открыть фон".into();
                }
            }
        }
        if let Some(t) = &self.texture {
            p.image(
                t.id(),
                r,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
            p.rect_filled(r, 0, bg.gamma_multiply(0.56));
        }
    }
    pub fn panel(&self, p: Color32) -> Color32 {
        if self.glass {
            p.gamma_multiply(0.77)
        } else {
            p
        }
    }
    pub fn reading_playlist(&self) -> bool {
        self.list.is_some()
    }
    pub fn cancel_playlist(&mut self) {
        self.list = None;
        self.range = None;
        self.list_error.clear();
    }
    pub fn playlist(&mut self, ui: &mut Ui, draft: &str) {
        if self.list.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Читаем плейлист…"));
                if ui.button(tr("Отмена")).clicked() {
                    self.list = None;
                }
            });
        } else if playlist_url(draft.trim()) {
            ui.horizontal_wrapped(|ui| {
                let mut full = self.range.is_none();
                if ui.checkbox(&mut full, tr("Весь плейлист")).changed() {
                    self.range = if full { None } else { Some((1, 10)) };
                    self.list_error.clear();
                }
                if let Some((a, b)) = &mut self.range {
                    ui.label(tr("С номера"));
                    ui.add(DragValue::new(a).range(1..=100000));
                    ui.label(tr("по номер"));
                    ui.add(DragValue::new(b).range(1..=100000));
                }
            });
            if ui
                .button(tr("Развернуть плейлист YouTube в список"))
                .clicked()
            {
                self.list_error.clear();
                match PlaylistRead::start(draft, self.range) {
                    Ok(read) => self.list = Some(read),
                    Err(e) => self.list_error = e,
                }
            }
        }
        if !self.list_error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.list_error);
        }
    }
    pub fn notify(&self) {
        if self.notify {
            let _ = powershell(
                r#"
Add-Type -AssemblyName System.Windows.Forms
$n=New-Object Windows.Forms.NotifyIcon
$n.Icon=[Drawing.SystemIcons]::Information
$n.Visible=$true
$n.ShowBalloonTip(4500,'Vido','Загрузка завершена',[Windows.Forms.ToolTipIcon]::Info)
Start-Sleep 6
$n.Dispose()"#,
            )
            .spawn();
        }
    }
    pub fn poll(&mut self, ctx: &Context, url: &mut String, jobs: &mut Manager, _err: &mut String) {
        if let Some(read) = &self.list {
            ctx.request_repaint_after(Duration::from_millis(120));
            if !jobs.list || jobs.closing {
                self.cancel_playlist();
            } else if read.original != jobs.draft {
                self.list = None;
                self.list_error = tr("Черновик изменён. Импорт остановлен.").into();
            } else {
                match read.results.try_recv() {
                    Ok(text) if !text.is_empty() => {
                        jobs.draft = text;
                        self.cancel_playlist();
                    }
                    Err(mpsc::TryRecvError::Empty)
                        if read.started.elapsed() < Duration::from_secs(600) => {}
                    _ => {
                        self.list = None;
                        self.list_error =
                            tr("Не удалось прочитать плейлист. Проверьте доступ и диапазон.")
                                .into();
                    }
                }
            }
        }
        if !self.clipboard || jobs.private {
            self.clip_sequence = clipboard_sequence();
        } else if ctx.input(|i| i.focused) && self.checked.elapsed() > Duration::from_millis(500) {
            self.checked = Instant::now();
            let seq = clipboard_sequence();
            if seq != self.clip_sequence {
                self.clip_sequence = seq;
                if url.is_empty()
                    && !jobs.list
                    && !ctx.wants_keyboard_input()
                    && !jobs.closing
                    && !jobs.confirm_exit
                {
                    if let Ok(s) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                        let s = s.trim();
                        if s.len() < 8192 && queue::valid(s) {
                            *url = s.into();
                        }
                    }
                }
            }
        }
        if jobs.list
            && self.hidden.is_some()
            && !ctx.input(|i| i.viewport().minimized == Some(true))
        {
            if let Some(mut child) = self.hidden.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        if self.tray
            && self.hidden.is_none()
            && ctx.input(|i| i.viewport().minimized == Some(true))
            && !jobs.closing
        {
            self.hidden=powershell(r#"
Add-Type -AssemblyName System.Windows.Forms
$n=New-Object Windows.Forms.NotifyIcon
$n.Icon=[Drawing.Icon]::ExtractAssociatedIcon($env:VIDO_APP)
$n.Text='Vido'
$n.Visible=$true
$n.add_MouseClick({[Windows.Forms.Application]::ExitThread()})
$t=New-Object Windows.Forms.Timer
$t.Interval=1200
$t.add_Tick({if(!(Get-Process -Id $env:VIDO_PARENT -ErrorAction SilentlyContinue)){[Windows.Forms.Application]::ExitThread()}})
$t.Start()
[Windows.Forms.Application]::Run()
$n.Dispose()"#).env("VIDO_APP",std::env::current_exe().unwrap_or_default()).env("VIDO_PARENT",std::process::id().to_string()).spawn().ok();
            if self.hidden.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
        }
        if let Some(child) = self.hidden.as_mut() {
            ctx.request_repaint_after(Duration::from_millis(300));
            if !matches!(child.try_wait(), Ok(None)) {
                self.hidden = None;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
    }
}
#[test]
fn playlist_check() {
    assert!(playlist_url(
        "https://www.youtube.com/watch?v=test&list=123"
    ));
    assert!(!playlist_url("https://example.org/?list=abc"));
}
#[test]
fn clip_check() {
    let mut c = Command::new("test");
    let mut o = Options {
        clip: true,
        start: 30,
        end: 15,
        ..Default::default()
    };
    assert!(o.apply(&mut c, 0, "x.%(ext)s").is_err());
    o.end = 45;
    o.format = 2;
    o.apply(&mut c, 0, "x.%(ext)s").unwrap();
    assert!(c.get_args().any(|v| v == "*30-45"));
}

#[derive(Default)]
pub struct Covers {
    cache: std::collections::HashMap<PathBuf, Option<TextureHandle>>,
    loading: Option<(PathBuf, Receiver<Option<ColorImage>>)>,
}
impl Covers {
    pub fn draw(&mut self, ui: &mut Ui, path: &PathBuf, rect: Rect) {
        if let Some((p, rx)) = &self.loading {
            if let Ok(t) = rx.try_recv() {
                if self.cache.len() >= 160 {
                    self.cache.clear();
                }
                self.cache.insert(
                    p.clone(),
                    t.map(|img| ui.ctx().load_texture("cover", img, Default::default())),
                );
                self.loading = None;
            }
        }
        if !ui.is_rect_visible(rect) {
            return;
        }
        if let Some(Some(t)) = self.cache.get(path) {
            ui.painter().image(
                t.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        } else if self.loading.is_none() && !self.cache.contains_key(path) {
            let p = path.clone();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            self.loading = Some((p.clone(), rx));
            std::thread::spawn(move || {
                let _ = tx.send(image(p, 156, 102));
                ctx.request_repaint();
            });
        }
        let click = ui
            .interact(rect, ui.id().with(path), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(crate::tr("Воспроизвести в Vido"));
        ui.painter()
            .circle_filled(rect.center(), 9., Color32::from_black_alpha(158));
        let mid = rect.center();
        ui.painter().add(Shape::convex_polygon(
            vec![
                mid + vec2(-3., -5.),
                mid + vec2(5., 0.),
                mid + vec2(-3., 5.),
            ],
            Color32::WHITE,
            Stroke::NONE,
        ));
        if click.clicked() && library::check_file(path, true).is_ok() {
            let _ = powershell(include_str!("player.ps1"))
                .env("VIDO_MEDIA", path)
                .spawn();
        }
    }
}

#[test]
#[ignore]
fn fixture_formats() {
    let url = std::env::var("VIDO_FIXTURE").unwrap();
    let base = helpers()
        .parent()
        .unwrap()
        .join(format!("formats-{}", std::process::id()));
    for (q, format, ext) in [(9, 0, "wav"), (4, 2, "mkv"), (4, 3, "webm"), (4, 1, "mp4")] {
        let (tx, _rx) = mpsc::channel();
        let file = download_control(
            url.clone(),
            q,
            base.clone(),
            &tx,
            Signal::default(),
            Rate::default(),
            Options {
                format,
                clip: format == 1,
                start: 1,
                end: 3,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(file.extension().unwrap(), ext);
        if q < MP3 {
            assert!(image(file, 156, 102).is_some());
        }
    }
}

#[test]
fn playlist_dedup() {
    assert_eq!(
        parse_ids(&b"Jt-18xu2hGg\ninvalid\nJt-18xu2hGg\nj2IWjZe09q8\n"[..]),
        "https://youtu.be/Jt-18xu2hGg\nhttps://youtu.be/j2IWjZe09q8"
    );
    assert!(PlaylistRead::start("https://youtube.com/playlist?list=123", Some((5, 2))).is_err());
}
#[test]
#[ignore]
fn live_playlist_range() {
    let read = PlaylistRead::start(
        "https://www.youtube.com/playlist?list=UUsooa4yRKGN_zEE8iknghZA",
        Some((2, 4)),
    )
    .unwrap();
    let result = read.results.recv_timeout(Duration::from_secs(70)).unwrap();
    assert_eq!(result.lines().count(), 3);
}
