use super::*;
use std::io::Write;
use std::path::Path;

fn queue_file() -> PathBuf {
    settings().with_file_name("queue.json")
}

pub fn valid(url: &str) -> bool {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .is_some_and(|rest| {
            !rest.starts_with(['/', '?', '#'])
                && !rest.is_empty()
                && !rest.chars().any(|c| c.is_control() || c.is_whitespace())
        })
}
fn store(path: &Path, current: Option<&Job>, waiting: &VecDeque<Job>) -> std::io::Result<()> {
    let items: Vec<_> = current
        .into_iter()
        .chain(waiting.iter())
        .filter(|job| !job.3)
        .map(|(url, q, path, _)| (url, q, path))
        .collect();
    if items.is_empty() {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));

    let mut f = fs::File::create(&tmp)?;
    f.write_all(&serde_json::to_vec(&items)?)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)
}
fn read(path: &Path) -> std::io::Result<VecDeque<Job>> {
    let raw = match fs::read(path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(VecDeque::new()),
        Err(e) => return Err(e),
    };
    let saved: Vec<(String, usize, PathBuf)> = serde_json::from_slice(&raw)?;
    let mut items: VecDeque<Job> = saved
        .into_iter()
        .map(|(url, q, p)| (url, q, p, false))
        .collect();
    items.retain(|(url, q, p, _)| valid(url) && *q < QUAL.len() && p.is_absolute());
    let mut seen = std::collections::HashSet::new();
    items.retain(|job| seen.insert(key(job)));
    Ok(items)
}
// Only use the ID for comparison. The downloader receives the original link.
pub fn youtube_id(link: &str) -> Option<String> {
    let url = url::Url::parse(link).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let path = url.path().trim_end_matches('/');
    let id = match url.host_str()? {
        "youtu.be" | "www.youtu.be" => path.strip_prefix('/')?.to_owned(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            if path == "/watch" {
                let mut ids = url.query_pairs().filter(|(k, _)| k == "v");
                let id = ids.next()?.1.into_owned();
                if ids.next().is_some() {
                    return None;
                }
                id
            } else {
                path.strip_prefix("/shorts/")
                    .or_else(|| path.strip_prefix("/embed/"))
                    .or_else(|| path.strip_prefix("/live/"))?
                    .to_owned()
            }
        }
        _ => return None,
    };
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some(id)
}
pub(crate) fn key(job: &Job) -> (String, usize, PathBuf) {
    (
        youtube_id(&job.0)
            .map(|id| format!("yt:{id}"))
            .unwrap_or_else(|| job.0.clone()),
        job.1,
        job.2.clone(),
    )
}
fn split_draft(input: &str) -> (String, String) {
    let (links, errors): (Vec<_>, Vec<_>) = input
        .lines()
        .filter(|line| !line.trim().is_empty())
        .partition(|line| valid(line.trim()));
    (links.join("\n"), errors.join("\n"))
}

fn batch(
    input: &str,
    q: usize,
    dir: &Path,
    existing: impl Iterator<Item = Job>,
) -> Result<Vec<Job>, String> {
    let mut known: std::collections::HashSet<_> = existing.map(|job| key(&job)).collect();
    let mut add = Vec::new();
    for (i, line) in input.lines().enumerate() {
        let url = line.trim();
        if url.is_empty() {
            continue;
        }
        if !valid(url) {
            return Err(format!(
                "Проверьте строку {}. Нужна одна ссылка на строку.",
                i + 1
            ));
        }
        let job = (url.to_owned(), q, dir.to_owned(), false);
        if known.insert(key(&job)) {
            add.push(job);
        }
    }

    Ok(add)
}
impl Vido {
    pub fn restore_queue(&mut self) {
        match read(&queue_file()) {
            Ok(mut items) if !items.is_empty() => {
                let job = items.pop_front().unwrap();
                self.jobs.title = job.0.clone();
                self.jobs.paused = Some(job);
                self.queue = items;
                self.status = format!(
                    "Восстановлено задач: {}. Нажмите «Продолжить».",
                    1 + self.queue.len()
                );
            }
            Err(_) => self.error = "Не удалось прочитать сохранённую очередь".into(),
            _ => {}
        }
    }
    pub fn save_queue(&mut self) {
        let current = self.jobs.active.as_ref().or(self.jobs.paused.as_ref());
        let waiting = self
            .jobs
            .workers
            .iter()
            .map(|w| &w.job)
            .chain(self.queue.iter())
            .cloned()
            .collect();
        let result = store(&queue_file(), current, &waiting);
        self.jobs.queue_save_error = result.is_err();
        if let Err(e) = result {
            self.error = format!("Не удалось сохранить очередь. {e}");
        }
    }
    fn plan(&self, input: &str) -> Result<Vec<Job>, String> {
        let existing = self
            .jobs
            .active
            .iter()
            .chain(self.jobs.paused.iter())
            .chain(self.jobs.workers.iter().map(|w| &w.job))
            .chain(self.queue.iter())
            .cloned();
        batch(input, self.q, self.folders.for_quality(self.q), existing)
    }
    pub fn enqueue(&mut self, ctx: &Context) {
        match self.plan(&self.url) {
            Ok(items) if items.is_empty() => {
                self.error = if self.url.trim().is_empty() {
                    crate::tr("Вставьте ссылку").into()
                } else {
                    "Этот ролик уже в очереди с тем же качеством и папкой".into()
                }
            }
            Ok(mut items) => {
                for job in &mut items {
                    job.3 = self.jobs.private;
                }
                self.jobs.show = items.len() > 1;
                let added: std::collections::HashSet<_> = items.iter().map(key).collect();
                self.jobs
                    .failed
                    .retain(|(job, _, _)| !added.contains(&key(job)));
                self.queue.extend(items);
                self.url.clear();
                self.error.clear();
                self.persist();
                self.save_queue();
                ctx.request_repaint();
            }
            Err(e) => self.error = e,
        }
    }
    pub fn list_window(&mut self, ctx: &Context, width: f32) {
        let mut open = self.jobs.list;
        let mut submit = false;
        let mut partial = None;
        Window::new(crate::tr("Список ссылок"))
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(width.min(585.) - 32.);
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                if self.jobs.private {
                    ui.strong("Без истории · Очередь не восстановится после выхода");
                }
                self.jobs.import_bar(ui);
                self.studio.playlist(ui, &self.jobs.draft);
                ScrollArea::vertical()
                    .id_salt("paste-list")
                    .max_height(178.)
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut self.jobs.draft)
                                .desired_rows(7)
                                .desired_width(f32::INFINITY)
                                .hint_text("https://…"),
                        );
                    });
                ui.horizontal(|ui| {
                    ui.label(crate::tr("Качество"));
                    ComboBox::from_id_salt("batch-quality")
                        .selected_text(crate::tr(QUAL[self.q]))
                        .show_ui(ui, |ui| {
                            for (i, v) in QUAL.iter().enumerate() {
                                ui.selectable_value(&mut self.q, i, crate::tr(v));
                            }
                        });
                    if ui.button(crate::tr("Вставить")).clicked() {
                        if let Ok(s) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            self.jobs.append_links(&s);
                        }
                    }
                });
                ui.add(
                    Label::new(format!(
                        "Папка   {}",
                        self.folders.for_quality(self.q).display()
                    ))
                    .truncate(),
                )
                .on_hover_text(self.folders.for_quality(self.q).display().to_string());
                let total = self
                    .jobs
                    .draft
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .count();
                let n = match self.plan(&self.jobs.draft) {
                    Ok(items) => {
                        if total > 0 {
                            ui.weak(format!(
                                "Новых задач: {}    •    Повторов: {}",
                                items.len(),
                                total - items.len()
                            ));
                        }
                        items.len()
                    }
                    Err(reason) => {
                        ui.colored_label(ui.visuals().error_fg_color, reason);
                        let (links, errors) = split_draft(&self.jobs.draft);
                        let count = self.plan(&links).map_or(0, |items| items.len());
                        if count > 0 {
                            ui.weak(format!(
                                "Останется в черновике для исправления: {}",
                                errors.lines().count()
                            ));
                            partial = Some((links, errors));
                        }
                        count
                    }
                };
                let label = if partial.is_some() {
                    format!("{}  ·  {n}", crate::tr("Добавить только корректные ссылки"))
                } else {
                    format!("{}  ·  {n}", crate::tr("Добавить в очередь"))
                };
                submit = ui
                    .add_enabled(
                        n > 0
                            && !self.jobs.import.busy()
                            && !self.studio.reading_playlist()
                            && !(studio::playlist_url(self.jobs.draft.trim())
                                && self.jobs.draft.contains("/playlist?")),
                        Button::new(RichText::new(label).color(Color32::WHITE))
                            .min_size(vec2(ui.available_width(), 38.))
                            .fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked();
            });
        if submit {
            let prev = std::mem::take(&mut self.url);
            self.url = partial
                .as_mut()
                .map(|(links, _)| std::mem::take(links))
                .unwrap_or_else(|| std::mem::take(&mut self.jobs.draft));
            self.enqueue(ctx);
            if self.url.is_empty() {
                if let Some((_, errors)) = partial {
                    self.jobs.draft = errors;
                } else {
                    open = false;
                }
            } else if partial.is_none() {
                self.jobs.draft = std::mem::take(&mut self.url);
            }
            self.url = prev;
        }
        if !open {
            self.studio.cancel_playlist();
            self.jobs.import.cancel();
        }
        self.jobs.list = open;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_draft_keeps_errors_and_deduplicates_links() {
        let (links, errors) = split_draft("  ошибка  \r\nhttps://example.org/a\n\nhttps://example.org/a\nhttps://bad link\nhttps://example.org/b");
        assert_eq!(errors, "  ошибка  \nhttps://bad link");
        let jobs = batch(&links, 0, Path::new("."), std::iter::empty()).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs[0].0, "https://example.org/a");
        assert_eq!(jobs[1].0, "https://example.org/b");
        assert_eq!(split_draft("oops\n???").0, "");
    }
    #[test]
    fn resume_order() {
        let dir = std::env::temp_dir().join(format!("vido-q-{}", std::process::id()));
        let file = dir.join("queue.json");
        let first = (
            "https://example.org/a".to_string(),
            4,
            dir.join("Мои видео"),
            false,
        );
        let second = (
            "https://example.org/b".to_string(),
            8,
            dir.join("Music"),
            false,
        );
        let waiting = VecDeque::from([second.clone()]);
        store(&file, Some(&first), &waiting).unwrap();
        assert_eq!(read(&file).unwrap(), VecDeque::from([first, second]));
        store(&file, None, &waiting).unwrap();
        assert_eq!(read(&file).unwrap(), waiting);
        store(&file, None, &VecDeque::new()).unwrap();
        assert!(!file.exists());
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn youtube_duplicates() {
        let dir = std::env::temp_dir();
        let link = "https://youtu.be/Abc_12-4567?si=share";
        let list=format!("{link}\nhttps://www.youtube.com/watch?t=50&v=Abc_12-4567\nhttps://m.youtube.com/shorts/Abc_12-4567#x\nhttps://youtube.com/live/Abc_12-4567");
        let jobs = batch(&list, 4, &dir, std::iter::empty()).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].0, link);
        let alt = "https://youtube.com/embed/Abc_12-4567";
        assert!(batch(alt, 4, &dir, jobs.clone().into_iter())
            .unwrap()
            .is_empty());
        assert_eq!(
            batch(alt, 8, &dir, jobs.clone().into_iter()).unwrap().len(),
            1
        );
        assert_eq!(
            batch(alt, 4, &dir.join("other"), jobs.into_iter())
                .unwrap()
                .len(),
            1
        );
        assert_ne!(youtube_id(link), youtube_id(&link.to_lowercase()));
        for url in [
            "https://youtu.be/invalid",
            "https://youtu.be.example.org/Abc_12-4567",
            "https://youtube.com/playlist?list=Abc_12-4567",
            "https://youtube.com/watch?v=Abc_12-4567&v=Abc_12-4568",
        ] {
            assert_eq!(youtube_id(url), None);
        }
    }
    #[test]
    fn list_validation() {
        let dir = std::env::temp_dir();
        let list = batch(
            " https://example.org/a\r\n\nhttps://example.org/a\nhttps://example.org/b",
            2,
            &dir,
            std::iter::empty(),
        )
        .unwrap();
        assert_eq!(list.len(), 2);
        assert!(batch("https://example.org/a", 2, &dir, list.into_iter())
            .unwrap()
            .is_empty());
        assert!(batch("https://ok\nfile:///bad", 2, &dir, std::iter::empty()).is_err());
    }
}

#[test]
fn mixed_private_queue() {
    let dir = std::env::temp_dir().join(format!("vido-private-{}", std::process::id()));
    let file = dir.join("queue.json");
    let job = |id: &str, private| {
        (
            format!("https://example.org/{id}"),
            4,
            dir.join(id),
            private,
        )
    };
    let a = job("one", false);
    let b = job("two", false);
    let hidden = job("hidden", true);
    let waiting = VecDeque::from([a.clone(), hidden.clone(), b.clone()]);
    store(&file, Some(&hidden), &waiting).unwrap();
    assert!(!fs::read_to_string(&file).unwrap().contains("hidden"));
    assert_eq!(read(&file).unwrap(), VecDeque::from([a.clone(), b]));
    let only = VecDeque::from([hidden.clone()]);
    store(&file, Some(&a), &only).unwrap();
    assert_eq!(read(&file).unwrap(), VecDeque::from([a]));
    store(&file, None, &only).unwrap();
    assert!(!file.exists());
    fs::remove_dir(dir).unwrap();
}
