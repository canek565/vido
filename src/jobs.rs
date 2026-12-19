use super::*;
use std::sync::{
    atomic::{AtomicU8, Ordering},
    Arc,
};
pub type Signal = Arc<AtomicU8>;
pub type Job = (String, usize, PathBuf);
pub fn helpers() -> PathBuf {
    #[cfg(test)]
    {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-bin")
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
fn preview(url: &str) -> Option<String> {
    let dir = helpers();
    let mut c = command(dir.join("yt-dlp.exe"));
    let output = c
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
        .arg(format!("node:{}", dir.join("node.exe").display()))
        .args([
            "--print",
            "%(title)s  •  %(uploader,channel|Автор неизвестен)s  •  %(duration_string|эфир)s",
            "--",
            url,
        ])
        .output()
        .ok()?;
    let title = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !title.is_empty()).then_some(title)
}
#[derive(Default)]
pub struct Manager {
    pub active: Option<Job>,
    pub fraction: Option<f32>,
    pub failed: Vec<(Job, String, String)>,
    pub paused: Option<Job>,
    pub signal: Signal,
    pub title: String,
    pub show: bool,
    pub closing: bool,
    pub list: bool,
    pub draft: String,
    pub problem: String,
    input: String,
    since: Option<std::time::Instant>,
    pending: Option<Receiver<(String, Option<String>)>>,
    pub details: String,
}
impl Manager {
    fn retry(&mut self, index: Option<usize>, queue: &mut VecDeque<Job>) {
        if let Some(i) = index {
            queue.push_back(self.failed.remove(i).0);
        } else {
            queue.extend(self.failed.drain(..).map(|f| f.0));
        }
    }

    pub fn observe(&mut self, url: &str, ctx: &Context) {
        if self.input != url {
            self.input = url.into();
            self.details.clear();
            self.since = (url.starts_with("https://") || url.starts_with("http://"))
                .then(std::time::Instant::now);
        }
        if let Some((old, data)) = self.pending.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pending = None;
            if old == url {
                self.details = data.unwrap_or_else(|| {
                    "Предпросмотр недоступен. Можно попробовать скачать.".into()
                });
            }
        }
        if let Some(start) = self.since {
            if start.elapsed().as_millis() < 750 {
                ctx.request_repaint_after(std::time::Duration::from_millis(760));
            } else if self.pending.is_none() {
                self.since = None;
                self.details = "Получаем название, автора и длительность…".into();
                let url = self.input.clone();
                let (tx, rx) = mpsc::channel();
                self.pending = Some(rx);
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let info = preview(&url);
                    let _ = tx.send((url, info));
                    ctx.request_repaint();
                });
            }
        }
    }
}
impl Vido {
    pub fn controls(&mut self, ui: &mut Ui, hi: Color32) {
        if self.rx.is_none()
            && self.jobs.paused.is_none()
            && self.queue.is_empty()
            && self.jobs.failed.is_empty()
        {
            return;
        }
        ui.horizontal(|ui| {
            if let Some(job) = self.jobs.paused.clone() {
                ui.label("Пауза");
                if ui.button("Продолжить").clicked() {
                    self.jobs.paused = None;
                    self.queue.push_front(job);
                    ui.ctx().request_repaint();
                }
                if ui.button("Отменить").clicked() {
                    self.jobs.paused = None;
                    self.status = "Отменено".into();
                    self.save_queue();
                    ui.ctx().request_repaint();
                }
            } else if self.rx.is_some() {
                let live = self.jobs.signal.load(Ordering::Relaxed) == 0;
                for (i, name) in ["Пауза", "Отменить"].iter().enumerate() {
                    if ui.add_enabled(live, Button::new(*name)).clicked() {
                        self.jobs.signal.store(i as u8 + 1, Ordering::Relaxed);
                    }
                }
            }
            if ui
                .button(format!("Очередь ({})", self.queue.len()))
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
        let mut next = None;
        let mut retry = None;
        let mut dismiss = None;
        let mut all = false;
        Window::new("Очередь загрузок")
            .open(&mut self.jobs.show)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(width.min(620.) - 48.);
                if let Some((url, q, path)) =
                    self.jobs.active.as_ref().or(self.jobs.paused.as_ref())
                {
                    ui.strong(if self.jobs.paused.is_some() {
                        "На паузе"
                    } else {
                        "Сейчас скачивается"
                    });
                    ui.add(
                        Label::new(format!(
                            "{}  •  {}",
                            QUAL[*q],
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
                    ui.weak("Нет ожидающих загрузок");
                }
                ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                    if !self.jobs.failed.is_empty() {
                        ui.horizontal(|ui| {
                            ui.strong(format!("Не удалось · {}", self.jobs.failed.len()));
                            all = ui.button("Повторить все").clicked();
                        });
                        for (i, ((url, q, path), title, reason)) in
                            self.jobs.failed.iter().enumerate()
                        {
                            ui.push_id(("failed", i), |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [ui.available_width() - 188., 30.],
                                        Label::new(format!("{}  •  {}", QUAL[*q], title))
                                            .truncate(),
                                    )
                                    .on_hover_text(format!(
                                        "{}\n{}",
                                        url,
                                        path.display()
                                    ));
                                    if ui.button("Повторить").clicked() {
                                        retry = Some(i);
                                    }
                                    if ui.button("Убрать").clicked() {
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
                            ui.strong("Ожидают загрузки");
                        }
                    }

                    for (i, (url, q, path)) in self.queue.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [ui.available_width() - 210., 36.],
                                Label::new(format!("{}. {}  •  {}", i + 1, QUAL[*q], url))
                                    .truncate(),
                            )
                            .on_hover_text(format!(
                                "{}\n{}",
                                url,
                                path.display()
                            ));
                            if ui.add_enabled(i > 0, Button::new("Следующим")).clicked() {
                                next = Some(i);
                            }
                            if ui.button("Убрать").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                });
            });
        if all || retry.is_some() {
            self.jobs.retry(retry, &mut self.queue);
            self.error.clear();
            self.save_queue();
            ctx.request_repaint();
        } else if let Some(i) = dismiss {
            self.jobs.failed.remove(i);
            if self.jobs.failed.is_empty() && self.status == "Загрузка не удалась"
            {
                self.status.clear();
                self.error.clear();
            }
        }
        if let Some(i) = next {
            if let Some(job) = self.queue.remove(i) {
                self.queue.push_front(job);
                self.save_queue();
            }
        }
        if let Some(i) = remove {
            self.queue.remove(i);
            self.save_queue();
        }
    }
}
#[test]
#[ignore]
fn real_controls() {
    let url = "https://youtu.be/LXb3EKWsInQ";
    println!("Preview {:?}", preview(url).unwrap());
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("control-test-{}", std::process::id()));
    for action in [1, 0, 2] {
        let (tx, rx) = mpsc::channel();
        let signal = Signal::default();
        let ctl = signal.clone();
        let path = out.clone();
        let worker = std::thread::spawn(move || {
            download_control(url.into(), if action == 2 { 5 } else { 4 }, path, &tx, ctl)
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
            )
        })
        .collect();
    let mut pending = VecDeque::from([jobs[0].clone()]);
    for job in &jobs[1..] {
        manager
            .failed
            .push((job.clone(), "title".into(), "error".into()));
    }
    manager.retry(Some(1), &mut pending);
    assert_eq!(pending.back(), Some(&jobs[2]));
    assert_eq!(manager.failed.len(), 2);
    manager.retry(None, &mut pending);
    assert!(manager.failed.is_empty());
    assert_eq!(pending, [0, 2, 1, 3].map(|i: usize| jobs[i].clone()));
}
