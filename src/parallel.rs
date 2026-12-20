use super::*;
pub struct Worker {
    pub job: Job,
    signal: Signal,
    rx: Receiver<Event>,
    title: String,
    status: String,
    fraction: Option<f32>,
}
impl Worker {
    pub fn row(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 110.).max(80.), 24.],
                Label::new(&self.title).truncate(),
            )
            .on_hover_text(&self.title);
            if ui.button(crate::tr("Отменить")).clicked() {
                self.signal.store(2, Ordering::Relaxed);
            }
        });
        ui.add(ProgressBar::new(self.fraction.unwrap_or_default()).text(&self.status));
        ui.separator();
    }
}
fn same(a: &Job, b: &Job) -> bool {
    a.2 == b.2 && queue::key(a).0 == queue::key(b).0
}
impl Manager {
    pub fn collides(&self, j: Option<&Job>) -> bool {
        j.is_some_and(|j| self.workers.iter().any(|w| same(j, &w.job)))
    }
}
impl Vido {
    pub fn parallel_tick(&mut self, ctx: &Context) {
        let mut changed = false;
        for i in (0..self.jobs.workers.len()).rev() {
            let w = &mut self.jobs.workers[i];
            if self.jobs.closing {
                let _ = w
                    .signal
                    .compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
            }
            let events: Vec<_> = w.rx.try_iter().collect();
            for ev in events {
                let w = &mut self.jobs.workers[i];
                match ev {
                    Event::Title(t) => w.title = t,
                    Event::Progress(p) => {
                        w.fraction = p.fraction;
                        w.status = p.label;
                    }
                    Event::Stage(s) => w.status = s,
                    Event::Stopped(pause) => {
                        let w = self.jobs.workers.remove(i);
                        if pause {
                            self.queue.push_front(w.job);
                        }
                        changed = true;
                        break;
                    }
                    Event::Done(r, bytes) => {
                        let w = self.jobs.workers.remove(i);
                        let private = w.job.3;
                        let src = if private {
                            None
                        } else {
                            sources::clean(&w.job.0)
                        };
                        if let Err(e) = &r {
                            self.jobs.failed.push((w.job, w.title, e.clone()));
                        }
                        let previous = self.status.clone();
                        self.finish_task(r, bytes, private, src);
                        if self.rx.is_some() {
                            self.status = previous;
                        }
                        changed = true;
                        break;
                    }
                }
            }
        }
        while self.rx.is_some()
            && !self.jobs.closing
            && !self.jobs.confirm_exit
            && !self.jobs.hold
            && self.jobs.workers.len() + 1 < self.studio.parallel
        {
            let Some(i) = self.queue.iter().position(|j| {
                !self.jobs.collides(Some(j))
                    && !self.jobs.active.as_ref().is_some_and(|a| same(a, j))
            }) else {
                break;
            };
            let job = self.queue.remove(i).unwrap();
            let (url, q, out, _) = job.clone();
            let (tx, rx) = mpsc::channel();
            let signal = Signal::default();
            self.jobs.workers.push(Worker {
                title: url.clone(),
                job,
                rx,
                signal: signal.clone(),
                fraction: None,
                status: "Подключение…".into(),
            });
            let opt = self.studio.options.clone();
            let rate = self.jobs.rate;
            std::thread::spawn(move || {
                let r = download_control(url, q, out, &tx, signal.clone(), rate, opt);
                let end = if r.as_ref().err().is_some_and(|s| s == "stopped") {
                    Event::Stopped(signal.load(Ordering::Relaxed) == 1)
                } else {
                    let size = r
                        .as_ref()
                        .ok()
                        .and_then(|p| p.metadata().ok())
                        .map(|m| m.len());
                    Event::Done(r, size)
                };
                let _ = tx.send(end);
            });
            changed = true;
        }
        if changed {
            self.save_queue();
        }
        if !self.jobs.workers.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
}
#[test]
fn same_output() {
    let j = ("https://example.org/test".into(), 4, "dir".into(), false);
    let mut b = j.clone();
    b.1 = 5;
    assert!(same(&j, &b));
    b.2 = "other".into();
    assert!(!same(&j, &b));
}

#[test]
#[ignore]
fn fixture_three_workers() {
    let root = helpers()
        .parent()
        .unwrap()
        .join(format!("three-{}", std::process::id()));
    let jobs: Vec<_> = (0..3)
        .map(|i| {
            let url = std::env::var("VIDO_FIXTURE")
                .unwrap()
                .replace("sample.mp4", &format!("file{i}.mp4"));
            let dir = root.clone();
            std::thread::spawn(move || {
                let (tx, _rx) = mpsc::channel();
                download(url, 4, dir, &tx).unwrap()
            })
        })
        .collect();
    let files: std::collections::HashSet<_> = jobs.into_iter().map(|j| j.join().unwrap()).collect();
    assert_eq!(files.len(), 3);
    assert!(files.iter().all(|p| p.metadata().unwrap().len() > 0));
}
