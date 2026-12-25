use super::*;
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
pub type Signal = Arc<AtomicU8>;
// URL, quality, output folder, session-only flag captured on enqueue.
pub type Job = (String, usize, PathBuf, bool);
fn move_waiting(queue: &mut VecDeque<Job>, from: usize, to: usize) -> bool {
    if from == to || to >= queue.len() {
        return false;
    }
    let Some(job) = queue.remove(from) else {
        return false;
    };
    queue.insert(to, job);
    true
}

#[test]
fn reorder_waiting_jobs() {
    let jobs = [0, 1, 2, 3].map(|i| {
        (
            format!("url{i}"),
            i,
            PathBuf::from(format!("dir{i}")),
            i == 2,
        )
    });
    let mut queue = VecDeque::from(jobs.clone());
    for (from, to, order) in [
        (2, 1, [0, 2, 1, 3]),
        (1, 2, [0, 1, 2, 3]),
        (0, 3, [1, 2, 3, 0]),
        (3, 0, [0, 1, 2, 3]),
    ] {
        assert!(move_waiting(&mut queue, from, to));
        assert_eq!(queue, order.map(|i: usize| jobs[i].clone()));
    }
    for (from, to) in [(0, 0), (4, 0), (0, 4)] {
        assert!(!move_waiting(&mut queue, from, to));
        assert_eq!(queue, jobs);
    }
}

fn retry_menu(ui: &mut Ui, choice: &mut Option<usize>) -> bool {
    let mut picked = false;
    ui.menu_button("▾", |ui| {
        ui.strong(crate::tr("Повторить в другом качестве"));
        ui.weak(crate::tr("Папка и приватность сохранятся"));
        for (i, name) in QUAL.iter().enumerate() {
            if ui.button(*name).clicked() {
                *choice = Some(i);
                picked = true;
                ui.close_menu();
            }
        }
    })
    .response
    .on_hover_text("Сменить качество и повторить");
    picked
}
fn job_label(q: usize, private: bool) -> String {
    if private {
        format!("Без истории · {}", QUAL[q])
    } else {
        QUAL[q].into()
    }
}
pub fn helpers() -> PathBuf {
    #[cfg(test)]
    {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-bin");
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[cfg(not(test))]
    {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned()
    }
}
#[cfg(target_os = "linux")]
pub fn stop(child: &mut std::process::Child) -> bool {
    if !matches!(child.try_wait(), Ok(None)) {
        return false;
    }
    // Each download is started in its own process group, including FFmpeg.
    unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) == 0 }
}
#[cfg(windows)]
pub fn stop(child: &mut std::process::Child) -> bool {
    if !matches!(child.try_wait(), Ok(None)) {
        return false;
    }
    let exe = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/taskkill.exe");
    command(exe)
        .args(["/T", "/F", "/PID", &child.id().to_string()])
        .output()
        .is_ok_and(|o| o.status.success())
}
use std::time::{Duration, Instant};
fn preview(url: &str, cancel: &Receiver<()>) -> Option<String> {
    if cancel.try_recv() != Err(mpsc::TryRecvError::Empty) {
        return None;
    }
    let dir = helpers();
    let mut c = command(tool(&dir, "yt-dlp"));
    let mut child = c
        .current_dir(&dir)
        .args([
            "--ignore-config",
            "--simulate",
            "--no-playlist",
            "--socket-timeout",
            "10",
            "--retries",
            "1",
            "--encoding",
            "utf-8",
            "--js-runtimes",
        ])
        .arg(format!("node:{}", tool(&dir, "node").display()))
        .args([
            "--print",
            "%(title)s  •  %(uploader,channel|Автор неизвестен)s  •  %(duration_string|эфир)s",
            "--",
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut data = Vec::new();
        stdout.read_to_end(&mut data).ok()?;
        Some(data)
    });
    let start = Instant::now();
    let ok = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None)
                if start.elapsed() < Duration::from_secs(25)
                    && cancel.recv_timeout(Duration::from_millis(100))
                        == Err(mpsc::RecvTimeoutError::Timeout) =>
            {
                continue
            }
            _ => {
                if !stop(&mut child) {
                    let _ = child.kill();
                }
                let _ = child.wait();
                return None;
            }
        }
    };
    let data = reader.join().ok()??;
    let title = String::from_utf8_lossy(&data).trim().to_string();
    (ok && !title.is_empty()).then_some(title)
}
#[derive(Default)]
pub struct Manager {
    pub workers: Vec<parallel::Worker>,
    pub private: bool,
    pub rate: Rate,
    pub active_rate: Rate,
    pub active: Option<Job>,
    pub fraction: Option<f32>,
    failed_save: Option<(Id, Result<(), String>)>,
    pub failed: Vec<(Job, String, String)>,
    pub paused: Option<Job>,
    pub hold: bool,
    resume_requested: bool,
    clear_count: Option<usize>,
    pub signal: Signal,
    pub title: String,
    pub show: bool,
    pub closing: bool,
    pub confirm_exit: bool,
    pub queue_save_error: bool,
    pub accepted_save_error: bool,
    pub list: bool,
    pub draft: String,
    pub import: import::Import,
    input: String,
    since: Option<std::time::Instant>,
    pending: Option<(Sender<()>, Receiver<Option<String>>)>,
    pub auto_preview: bool,
    cache: VecDeque<(String, String, Instant)>,
    pub details: String,
}
impl Manager {
    pub fn next_job(&mut self, waiting: &mut VecDeque<Job>) -> Option<Job> {
        if waiting.is_empty() {
            self.hold = false;
        }
        if self.closing || self.confirm_exit || self.active.is_some() {
            return None;
        }
        if self.paused.is_some() {
            if std::mem::take(&mut self.resume_requested) {
                return self.paused.take();
            }
            return None;
        }
        if self.hold {
            return None;
        }
        waiting.pop_front()
    }
    fn clear_waiting(&mut self, waiting: &mut VecDeque<Job>) -> bool {
        if self.clear_count.take() != Some(waiting.len()) {
            return false;
        }
        waiting.clear();
        self.hold = false;
        true
    }

    fn failed_links(&self) -> Vec<&str> {
        let mut seen = std::collections::HashSet::new();
        self.failed
            .iter()
            .filter(|((_, _, _, private), _, _)| !private)
            .map(|((url, _, _, _), _, _)| url.as_str())
            .filter(|url| seen.insert(*url))
            .collect()
    }

    pub fn save_failed_button(&mut self, ui: &mut Ui) {
        let private = self.failed.iter().filter(|f| f.0 .3).count();
        let links = self.failed_links();
        if links.is_empty() {
            self.failed_save = None;
            ui.weak("Задачи «Без истории» не включаются в TXT.");
            return;
        }
        let stamp = Id::new(&links);
        let clicked = ui
            .button(format!("Сохранить ссылки в TXT · {}", links.len()))
            .on_hover_text("Только уникальные ссылки без названий, папок и сообщений об ошибках")
            .clicked();
        if private > 0 {
            ui.weak(format!("Пропущено без истории: {private}"));
        }
        if clicked {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Текстовый файл", &["txt"])
                .set_file_name("Vido-retry.txt")
                .save_file()
            {
                let result = export::save(&path, &links.join("\n"))
                    .map_err(|e| format!("Не удалось сохранить TXT. {e}"));
                self.failed_save = Some((stamp, result));
            }
        }
        if let Some((id, result)) = &self.failed_save {
            if *id == stamp {
                match result {
                    Ok(()) => {
                        ui.weak(crate::tr("Ссылки сохранены в TXT"));
                    }
                    Err(msg) => {
                        ui.colored_label(ui.visuals().error_fg_color, msg);
                    }
                }
            }
        }
    }

    fn retry(&mut self, index: Option<usize>, queue: &mut VecDeque<Job>, quality: Option<usize>) {
        let mut known: std::collections::HashSet<_> = queue
            .iter()
            .chain(self.active.iter())
            .chain(self.paused.iter())
            .chain(self.workers.iter().map(|w| &w.job))
            .map(|j| (queue::key(j), j.3))
            .collect();
        for (i, (mut job, title, msg)) in std::mem::take(&mut self.failed).into_iter().enumerate() {
            if index.is_some_and(|v| i != v) {
                self.failed.push((job, title, msg));
                continue;
            }
            if let Some(q) = quality {
                job.1 = q;
            }
            if known.insert((queue::key(&job), job.3)) {
                queue.push_back(job)
            }
        }
    }
    pub fn configured() -> Self {
        Self {
            rate: Rate::load(&settings().with_file_name("rate.txt")),
            auto_preview: fs::read(settings().with_file_name("preview.txt"))
                .map_or(true, |v| v != b"off"),
            ..Default::default()
        }
    }
    pub fn save_preview(&self) -> std::io::Result<()> {
        let path = settings().with_file_name("preview.txt");
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, if self.auto_preview { "on" } else { "off" })
    }
    pub fn observe(&mut self, url: &str, ctx: &Context) {
        let url = if !self.private && self.auto_preview && queue::valid(url) {
            url
        } else {
            ""
        };
        if self.private || !self.auto_preview {
            self.cache.clear();
        }
        if self.input != url {
            self.pending = None;
            self.input = url.into();
            self.cache
                .retain(|(_, _, t)| t.elapsed() < Duration::from_secs(600));

            self.details = self
                .cache
                .iter()
                .find(|(u, _, _)| u == url)
                .map(|(_, s, _)| s.clone())
                .unwrap_or_default();
            self.since = (!url.is_empty() && self.details.is_empty()).then(Instant::now);
            ctx.request_repaint();
        }
        if let Some((_, rx)) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                r => {
                    self.pending = None;
                    self.details = if let Ok(Some(title)) = r {
                        self.cache
                            .push_front((url.into(), title.clone(), Instant::now()));
                        self.cache.truncate(12);
                        title
                    } else {
                        "Предпросмотр недоступен. Можно попробовать скачать.".into()
                    };
                    ctx.request_repaint();
                }
            }
        }
        if let Some(start) = self.since {
            let wait = Duration::from_millis(750).saturating_sub(start.elapsed());
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
                return;
            }
            self.since = None;
            self.details = "Получаем название, автора и длительность…".into();
            ctx.request_repaint();
            let url = url.to_owned();
            let (tx, rx) = mpsc::channel();
            let (cancel, signal) = mpsc::channel();
            self.pending = Some((cancel, rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(preview(&url, &signal));
                ctx.request_repaint();
            });
        }
    }
}
impl Vido {
    pub fn controls(&mut self, ui: &mut Ui, hi: Color32) {
        if self.rx.is_none()
            && self.jobs.paused.is_none()
            && self.queue.is_empty()
            && self.jobs.workers.is_empty()
            && self.jobs.failed.is_empty()
        {
            return;
        }
        ui.horizontal(|ui| {
            if self.jobs.paused.is_some() {
                ui.label(crate::tr("Пауза"));
                if ui.button(crate::tr("Продолжить")).clicked() {
                    self.jobs.resume_requested = true;
                    ui.ctx().request_repaint();
                }
                if ui.button(crate::tr("Отменить")).clicked() {
                    self.jobs.paused = None;
                    self.jobs.title.clear();
                    self.status = "Отменено".into();
                    self.save_queue();
                    ui.ctx().request_repaint();
                }
            } else if self.rx.is_some() {
                let live = self.jobs.signal.load(Ordering::Relaxed) == 0;
                for (i, name) in [crate::tr("Пауза"), crate::tr("Отменить")]
                    .iter()
                    .enumerate()
                {
                    if ui.add_enabled(live, Button::new(*name)).clicked() {
                        self.jobs.signal.store(i as u8 + 1, Ordering::Relaxed);
                    }
                }
            }
            if self.jobs.hold && self.jobs.paused.is_none() && self.rx.is_none() {
                ui.strong(crate::tr("Пауза"));
                if ui.button(crate::tr("Продолжить")).clicked() {
                    self.jobs.hold = false;
                    ui.ctx().request_repaint();
                }
            }
            let caption = if self.jobs.hold && self.rx.is_some() {
                crate::tr("Пауза после текущей")
            } else {
                crate::tr("Очередь")
            };
            if ui
                .button(format!(
                    "{caption} ({})",
                    self.queue.len() + self.jobs.workers.len()
                ))
                .clicked()
            {
                self.jobs.show = true;
            }
            if !self.jobs.failed.is_empty() {
                if ui
                    .button(format!("Не удалось ({})", self.jobs.failed.len()))
                    .clicked()
                {
                    self.jobs.show = true;
                }
            }
            ui.add(Label::new(RichText::new(&self.jobs.title).color(hi)).truncate())
                .on_hover_text(&self.jobs.title);
        });
    }
    pub fn jobs_window(&mut self, ctx: &Context, width: f32) {
        let mut remove = None;
        let mut movement = None;
        let mut open = self.jobs.show;
        let mut retry = None;
        let mut dismiss = None;
        let mut all = false;
        let mut quality = None;
        let mut clear = false;
        Window::new(crate::tr("Очередь загрузок"))
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(width.min(620.) - 48.);
                for w in &self.jobs.workers {
                    w.row(ui);
                }
                if let Some((url, q, path, private)) =
                    self.jobs.active.as_ref().or(self.jobs.paused.as_ref())
                {
                    ui.strong(if self.jobs.paused.is_some() {
                        crate::tr("На паузе").to_string()
                    } else {
                        format!(
                            "{}  •  {}",
                            crate::tr("Сейчас скачивается"),
                            self.jobs.active_rate.label()
                        )
                    });
                    ui.add(
                        Label::new(format!(
                            "{}  •  {}",
                            job_label(*q, *private),
                            if self.jobs.title.is_empty() {
                                url
                            } else {
                                &self.jobs.title
                            }
                        ))
                        .truncate(),
                    )
                    .on_hover_text(format!("{}\n{}", url, path.display()));
                    ui.separator();
                }
                if self.queue.is_empty() {
                    ui.weak(crate::tr("Нет ожидающих загрузок"));
                } else {
                    let count = self.queue.len();
                    if self.jobs.clear_count != Some(count) {
                        self.jobs.clear_count = None;
                    }
                    if self.jobs.clear_count.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("Убрать ожидающие задачи ({count})?"));
                            if ui.button(crate::tr("Убрать все")).clicked() {
                                clear = true;
                            }
                            if ui.button(crate::tr("Отмена")).clicked() {
                                self.jobs.clear_count = None;
                            }
                        });
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            if self.jobs.active.is_some() || self.jobs.paused.is_some() {
                                ui.checkbox(&mut self.jobs.hold, crate::tr("Пауза после текущей"))
                                    .on_hover_text(
                                    "Дождаться окончания текущей задачи и не начинать следующую",
                                );
                            } else if self.jobs.hold {
                                ui.strong(crate::tr("Очередь на паузе"));
                                if ui.button(crate::tr("Продолжить")).clicked() {
                                    self.jobs.hold = false;
                                    ctx.request_repaint();
                                }
                            }
                            if ui.button(crate::tr("Убрать ожидающие")).clicked() {
                                self.jobs.clear_count = Some(count);
                            }
                        });
                    }
                    ui.separator();
                }
                ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                    if !self.jobs.failed.is_empty() {
                        ui.horizontal(|ui| {
                            ui.strong(format!(
                                "{} · {}",
                                crate::tr("Не удалось"),
                                self.jobs.failed.len()
                            ));
                            all = ui.button(crate::tr("Повторить все")).clicked()
                                || retry_menu(ui, &mut quality);
                        });
                        ui.horizontal_wrapped(|ui| self.jobs.save_failed_button(ui));
                        for (i, ((url, q, path, private), title, reason)) in
                            self.jobs.failed.iter().enumerate()
                        {
                            ui.push_id(("failed", i), |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [ui.available_width() - 220., 30.],
                                        Label::new(format!(
                                            "{}  •  {}",
                                            job_label(*q, *private),
                                            title
                                        ))
                                        .truncate(),
                                    )
                                    .on_hover_text(format!(
                                        "{}\n{}",
                                        url,
                                        path.display()
                                    ));
                                    if ui.button(crate::tr("Повторить")).clicked()
                                        || retry_menu(ui, &mut quality)
                                    {
                                        retry = Some(i);
                                    }
                                    if ui.button(crate::tr("Убрать")).clicked() {
                                        dismiss = Some(i);
                                    }
                                });
                                ui.add(
                                    Label::new(
                                        RichText::new(reason)
                                            .small()
                                            .color(ui.visuals().error_fg_color),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(reason);
                                ui.separator();
                            });
                        }
                        if !self.queue.is_empty() {
                            ui.strong(crate::tr("Ожидают загрузки"));
                        }
                    }

                    for (i, (url, q, path, private)) in self.queue.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [(ui.available_width() - 240.).max(48.), 36.],
                                Label::new(format!(
                                    "{}. {}  •  {}",
                                    i + 1,
                                    job_label(*q, *private),
                                    url
                                ))
                                .truncate(),
                            )
                            .on_hover_text(format!(
                                "{}\n{}",
                                url,
                                path.display()
                            ));
                            if ui
                                .add_enabled(i > 0, Button::new(crate::tr("Следующим")))
                                .clicked()
                            {
                                movement = Some((i, 0));
                            }
                            if self.queue.len() > 1 {
                                let last = self.queue.len() - 1;
                                ui.menu_button("▾", |ui| {
                                    for (target, label) in [
                                        (i.saturating_sub(1), "На позицию выше"),
                                        ((i + 1).min(last), "На позицию ниже"),
                                        (last, "В конец очереди"),
                                    ] {
                                        if ui
                                            .add_enabled(i != target, Button::new(crate::tr(label)))
                                            .clicked()
                                        {
                                            movement = Some((i, target));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            if ui.button(crate::tr("Убрать")).clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                });
            });
        self.jobs.show = open;
        if !self.jobs.show || self.queue.is_empty() {
            self.jobs.clear_count = None;
        }
        if clear {
            if self.jobs.clear_waiting(&mut self.queue) {
                self.save_queue();
                ctx.request_repaint();
            }
            return;
        }
        if all || retry.is_some() {
            self.jobs.retry(retry, &mut self.queue, quality);
            self.error.clear();
            self.save_queue();
            ctx.request_repaint();
        } else if let Some(i) = dismiss {
            self.jobs.failed.remove(i);
            if self.jobs.failed.is_empty() && self.status == crate::tr("Загрузка не удалась")
            {
                self.status.clear();
                self.error.clear();
            }
        }
        if let Some((from, to)) = movement {
            if move_waiting(&mut self.queue, from, to) {
                self.save_queue();
            }
        }
        if let Some(i) = remove {
            self.queue.remove(i);
            if self.queue.is_empty() {
                self.jobs.hold = false;
            }
            self.save_queue();
        }
    }
}
#[test]
#[ignore]
fn real_controls() {
    let url = "https://youtu.be/LXb3EKWsInQ";
    let (_cancel, signal) = mpsc::channel();
    println!("Preview {:?}", preview(url, &signal).unwrap());
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("control-test-{}", std::process::id()));
    for action in [1, 0, 2] {
        let (tx, rx) = mpsc::channel();
        let signal = Signal::default();
        let ctl = signal.clone();
        let path = out.clone();
        let worker = std::thread::spawn(move || {
            download_control(
                url.into(),
                if action == 2 { 5 } else { 4 },
                path,
                &tx,
                ctl,
                Rate::default(),
                Default::default(),
            )
        });
        let mut requested = false;
        for ev in rx {
            if let Event::Progress(s) = ev {
                if !requested {
                    println!("action {} {}", action, s.label);
                    if action != 0 {
                        signal.store(action, Ordering::Relaxed);
                    }
                    requested = true;
                }
            }
        }
        let result = worker.join().unwrap();
        println!("{:?}", result);
        assert!(requested);
        if action == 0 {
            assert!(result.unwrap().is_file());
        } else {
            assert_eq!(result.unwrap_err(), "stopped");
        }
    }
}

#[test]
fn retry_order_and_settings() {
    let mut manager = Manager::default();
    let jobs: Vec<Job> = (0..4)
        .map(|i| {
            (
                format!("https://example.org/{i}"),
                i,
                PathBuf::from(format!("C:/out{i}")),
                i == 2,
            )
        })
        .collect();
    let mut pending = VecDeque::from([jobs[0].clone()]);
    for job in &jobs[1..] {
        manager
            .failed
            .push((job.clone(), "title".into(), "error".into()));
    }
    manager.retry(Some(1), &mut pending, None);
    assert_eq!(pending.back(), Some(&jobs[2]));
    assert_eq!(manager.failed.len(), 2);
    manager.retry(None, &mut pending, None);
    assert!(manager.failed.is_empty());
    assert_eq!(pending, [0, 2, 1, 3].map(|i: usize| jobs[i].clone()));
}

#[test]
fn preview_switch() {
    let ctx = Context::default();
    let mut m = Manager {
        auto_preview: true,
        ..Default::default()
    };
    let a = "https://example.org/a";
    let b = "https://example.org/b";
    m.observe(a, &ctx);
    let (cancel, signal) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    m.pending = Some((cancel, rx));
    tx.send(Some("stale".into())).unwrap();
    m.observe(b, &ctx);
    assert!(signal.try_recv().is_err() && m.pending.is_none() && m.details.is_empty());
    assert_eq!(signal.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    m.cache
        .push_back((a.into(), "cached".into(), Instant::now()));
    m.observe(a, &ctx);
    assert_eq!(m.details, "cached");
    assert!(m.since.is_none());
    m.auto_preview = false;
    m.observe(a, &ctx);
    assert!(m.since.is_none() && m.details.is_empty() && m.cache.is_empty());
}
#[test]
#[ignore = "Requires a local HTTP video fixture and packaged yt-dlp"]
fn fixture_preview() {
    let (_cancel, rx) = mpsc::channel();
    let title = preview(&std::env::var("VIDO_FIXTURE").unwrap(), &rx).unwrap();
    assert!(title.contains("fixture"), "{title}");
}

#[test]
fn pause_between_jobs() {
    let job = |i| {
        (
            format!("https://example.org/{i}"),
            4,
            PathBuf::from("C:/out"),
            false,
        )
    };
    let mut m = Manager {
        active: Some(job(1)),
        hold: true,
        ..Default::default()
    };
    let mut queue = VecDeque::from([job(2), job(3)]);
    assert!(m.next_job(&mut queue).is_none());
    m.paused = m.active.take();
    assert!(m.next_job(&mut queue).is_none());
    m.resume_requested = true;
    assert_eq!(m.next_job(&mut queue), Some(job(1)));
    queue.push_back(job(4));
    assert!(m.next_job(&mut queue).is_none());
    assert_eq!(queue.len(), 3);
    m.hold = false;
    assert_eq!(m.next_job(&mut queue), Some(job(2)));
    m.closing = true;
    assert!(m.next_job(&mut queue).is_none());
}
#[test]
fn clear_only_confirmed_waiting() {
    let job = (
        "https://example.org/1".to_owned(),
        4,
        PathBuf::from("C:/out"),
        false,
    );
    let mut m = Manager {
        paused: Some(job.clone()),
        hold: true,
        clear_count: Some(2),
        ..Default::default()
    };
    let mut queue = VecDeque::from([("https://example.org/2".to_owned(), 8, job.2.clone(), false)]);
    assert!(!m.clear_waiting(&mut queue));
    assert_eq!(queue.len(), 1);
    m.clear_count = Some(1);
    assert!(m.clear_waiting(&mut queue));
    assert_eq!(m.paused, Some(job));
    assert!(queue.is_empty() && !m.hold);
}

#[test]
#[ignore = "Requires packaged helpers and a local HTTP media fixture"]
fn fixture_queue_hold() {
    let root = helpers()
        .parent()
        .unwrap()
        .join(format!("queue-hold-{}", std::process::id()));
    let url = std::env::var("VIDO_FIXTURE").unwrap();
    let mut queue = VecDeque::from([
        (url.clone(), 4, root.join("video"), true),
        (url, MP3, root.join("audio"), false),
    ]);
    let mut manager = Manager::default();
    let (tx, _rx) = mpsc::channel();
    let first = manager.next_job(&mut queue).unwrap();
    manager.active = Some(first.clone());
    manager.hold = true;
    assert!(download(first.0, first.1, first.2, &tx).unwrap().is_file());
    manager.active = None;
    assert!(manager.next_job(&mut queue).is_none());
    assert!(!root.join("audio").exists());
    manager.hold = false;
    let second = manager.next_job(&mut queue).unwrap();
    assert!(download(second.0, second.1, second.2, &tx)
        .unwrap()
        .is_file());
    assert!(queue.is_empty());
}

#[test]
fn private_preview_and_retry() {
    let mut jobs = Manager {
        private: true,
        auto_preview: true,
        ..Default::default()
    };
    let url = "https://example.org/hidden";
    jobs.cache
        .push_back((url.into(), "test".into(), Instant::now()));
    jobs.observe(url, &Context::default());
    assert!(
        jobs.since.is_none()
            && jobs.pending.is_none()
            && jobs.cache.is_empty()
            && jobs.details.is_empty()
    );
    let job = (url.to_owned(), MP3, PathBuf::from("C:/Music"), true);
    jobs.failed
        .push((job.clone(), "title".into(), "error".into()));
    jobs.private = false;
    let mut waiting = VecDeque::new();
    jobs.retry(None, &mut waiting, None);
    assert_eq!(jobs.next_job(&mut waiting), Some(job));
}

#[test]
fn failed_export_respects_task_privacy_and_order() {
    let mut m = Manager::default();
    for (link, private) in [("secret", true), ("b", false), ("a", false), ("b", false)] {
        m.failed.push((
            (
                format!("https://example.org/{link}"),
                0,
                "folder".into(),
                private,
            ),
            "title".into(),
            "details".into(),
        ));
    }
    m.private = true;
    assert_eq!(
        m.failed_links(),
        ["https://example.org/b", "https://example.org/a"]
    );
    m.private = false;
    m.failed.truncate(1);
    assert!(m.failed_links().is_empty());
}

#[test]
fn changed_retry() {
    let mut m = Manager::default();
    let mut q = VecDeque::new();
    for quality in [1, 2] {
        m.failed.push((
            (
                "https://example.org/x".into(),
                quality,
                "original".into(),
                true,
            ),
            String::new(),
            String::new(),
        ));
    }
    m.retry(None, &mut q, Some(4));
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].1, 4);
    assert!(q[0].3);
    assert_eq!(q[0].2, PathBuf::from("original"));
}
