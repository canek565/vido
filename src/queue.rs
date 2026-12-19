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
    if current.is_none() && waiting.is_empty() {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        };
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let items: Vec<_> = current.into_iter().chain(waiting.iter()).collect();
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
    let mut items: VecDeque<Job> = serde_json::from_slice(&raw)?;
    items.retain(|(url, q, p)| valid(url) && *q < QUAL.len() && p.is_absolute());
    Ok(items)
}
fn batch(
    input: &str,
    q: usize,
    dir: &Path,
    existing: impl Iterator<Item = Job>,
) -> Result<Vec<Job>, String> {
    let mut known: std::collections::HashSet<_> = existing.collect();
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
        let job = (url.to_owned(), q, dir.to_owned());
        if known.insert(job.clone()) {
            add.push(job);
        }
    }
    if add.is_empty() {
        return Err("Нет новых ссылок для добавления".into());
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
        if let Err(e) = store(&queue_file(), current, &self.queue) {
            self.error = format!("Не удалось сохранить очередь. {e}");
        }
    }
    pub fn enqueue(&mut self, ctx: &Context) {
        let existing = self
            .jobs
            .active
            .iter()
            .chain(self.jobs.paused.iter())
            .chain(self.queue.iter())
            .cloned();
        match batch(&self.url, self.q, &self.destination, existing) {
            Ok(items) => {
                self.jobs.show = items.len() > 1;
                self.jobs.failed.retain(|(job, _, _)| !items.contains(job));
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
        Window::new("Список ссылок")
            .open(&mut open)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(width.min(585.) - 32.);
                ui.spacing_mut().item_spacing = vec2(10., 10.);
                ui.label("Вставьте по одной ссылке на строку. Повторы будут пропущены.");
                ScrollArea::vertical()
                    .id_salt("paste-list")
                    .max_height(178.)
                    .show(ui, |ui| {
                        let field = ui.add(
                            TextEdit::multiline(&mut self.jobs.draft)
                                .desired_rows(7)
                                .desired_width(f32::INFINITY)
                                .hint_text("https://…"),
                        );
                        if field.changed() {
                            self.jobs.problem.clear();
                        }
                    });
                ui.horizontal(|ui| {
                    ui.label("Качество");
                    ComboBox::from_id_salt("batch-quality")
                        .selected_text(QUAL[self.q])
                        .show_ui(ui, |ui| {
                            for (i, v) in QUAL.iter().enumerate() {
                                ui.selectable_value(&mut self.q, i, *v);
                            }
                        });
                    if ui.button("Вставить").clicked() {
                        if let Ok(s) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                            self.jobs.draft = s;
                            self.jobs.problem.clear();
                        }
                    }
                });
                ui.add(Label::new(format!("Папка   {}", self.destination.display())).truncate())
                    .on_hover_text(self.destination.display().to_string());
                if !self.jobs.problem.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.jobs.problem);
                }
                let n = self
                    .jobs
                    .draft
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .count();
                submit = ui
                    .add_enabled(
                        n > 0,
                        Button::new(
                            RichText::new(format!("Добавить в очередь  ·  {n}"))
                                .color(Color32::WHITE),
                        )
                        .min_size(vec2(ui.available_width(), 38.))
                        .fill(ui.visuals().selection.bg_fill),
                    )
                    .clicked();
            });
        if submit {
            let prev = std::mem::take(&mut self.url);
            self.url = std::mem::take(&mut self.jobs.draft);
            self.enqueue(ctx);
            if self.url.is_empty() {
                open = false;
                self.jobs.problem.clear();
            } else {
                self.jobs.draft = std::mem::take(&mut self.url);
                self.jobs.problem = std::mem::take(&mut self.error);
            }
            self.url = prev;
        }
        self.jobs.list = open;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_order() {
        let dir = std::env::temp_dir().join(format!("vido-q-{}", std::process::id()));
        let file = dir.join("queue.json");
        let first = (
            "https://example.org/a".to_string(),
            4,
            dir.join("Мои видео"),
        );
        let second = ("https://example.org/b".to_string(), 8, dir.join("Music"));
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
        assert!(batch("https://example.org/a", 2, &dir, list.into_iter()).is_err());
        assert!(batch("https://ok\nfile:///bad", 2, &dir, std::iter::empty()).is_err());
    }
}
