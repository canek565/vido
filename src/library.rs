use super::*;
#[path = "saved_match.rs"]
mod saved_match;
use std::path::Path;

pub(crate) fn check_file(path: &Path, play: bool) -> Result<(), &'static str> {
    if !path.is_absolute() || path.as_os_str().to_string_lossy().contains('\0') {
        return Err("Некорректный путь к файлу");
    }
    if play {
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "mp4"
                | "mkv"
                | "webm"
                | "mov"
                | "avi"
                | "m4v"
                | "flv"
                | "mpeg"
                | "mpg"
                | "mp3"
                | "aac"
                | "m4a"
                | "flac"
                | "ogg"
                | "opus"
                | "wav"
                | "weba"
        ) {
            return Err("Для этого формата используйте «Показать»");
        }
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err("Файл не найден. Возможно, его переместили или удалили.")
        }
        _ => Err("Файл недоступен. Проверьте диск и права доступа."),
    }
}

#[cfg(target_os = "linux")]
fn launch(path: &Path, play: bool) -> Result<(), &'static str> {
    check_file(path, play)?;
    let dest = if play {
        path
    } else {
        path.parent().ok_or("Папка недоступна")?
    };
    let mut child = Command::new("xdg-open")
        .arg(dest)
        .spawn()
        .map_err(|_| "Не удалось вызвать xdg-open")?;
    if child.wait().is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err("Не удалось открыть файл или папку")
    }
}
#[cfg(windows)]
fn launch(path: &Path, play: bool) -> Result<(), &'static str> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            window: isize,
            verb: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    check_file(path, play)?;
    if !play {
        return Command::new("explorer.exe")
            .arg("/select,")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|_| "Не удалось открыть Проводник");
    }
    let file: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let verb: Vec<_> = "open".encode_utf16().chain([0]).collect();
    // Both strings are NUL-terminated and remain valid throughout the call.
    let result = unsafe {
        ShellExecuteW(
            0,
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1, // SW_SHOWNORMAL
        )
    };
    if result <= 32 {
        Err("Не удалось открыть файл. Выберите проигрыватель в Windows.")
    } else {
        Ok(())
    }
}

#[derive(Default)]
pub struct FileActions {
    pending: Option<Receiver<Result<(), &'static str>>>,
    message: Option<&'static str>,
}
#[derive(Default)]
pub struct Library {
    pub saved: saved_match::SavedMatch,
    pub picks: picks::Picks,
    pub export: export::Export,
    pub dates: dates::Dates,
    pub sources: sources::Sources,
    period: dates::Period,
    pub favorites: std::collections::HashSet<PathBuf>,
    only_favorites: bool,
    include_favorites: bool,
    pub sizes: sizes::Sizes,
    pub actions: FileActions,
    query: String,
    audio: Option<bool>,
    confirm: bool,
    undo: Option<(usize, PathBuf, bool, Option<(u64, String)>, Option<String>)>,
}

impl FileActions {
    pub fn open(&mut self, ctx: &Context, path: PathBuf, play: bool) {
        if self.pending.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.message = None;
        ctx.request_repaint();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(launch(&path, play));
            ctx.request_repaint();
        });
    }
    fn feedback(&mut self, ui: &mut Ui) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ui.weak("Открываем файл…");
                }
                result => {
                    self.pending = None;
                    self.message = result.unwrap_or(Err("Не удалось открыть файл")).err();
                }
            }
        }
        if let Some(msg) = self.message {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ui.visuals().error_fg_color, msg);
                if ui.button(crate::tr("Закрыть")).clicked() {
                    self.message = None;
                }
            });
        }
    }
}

pub struct Recent {
    caption: String,
    path: PathBuf,
    actions: FileActions,
    copied_until: Option<std::time::Instant>,
}
impl Recent {
    pub fn new(path: PathBuf, bytes: Option<u64>) -> Self {
        Self {
            caption: bytes
                .map(|n| format!("{}  •  Последняя загрузка", progress::size(n as f64)))
                .unwrap_or_else(|| crate::tr("Последняя загрузка").into()),
            path,
            actions: Default::default(),
            copied_until: None,
        }
    }
    pub fn listed(&self, history: &[PathBuf]) -> bool {
        history.contains(&self.path)
    }
    pub fn show(&mut self, ui: &mut Ui, hi: Color32) -> bool {
        let mut hide = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            let name = self.path.file_name().unwrap_or_default().to_string_lossy();
            let title_width = (ui.available_width() - 322.).max(80.);
            ui.vertical(|ui| {
                ui.set_width(title_width);
                ui.spacing_mut().item_spacing.y = 2.;
                ui.add(Label::new(RichText::new(&self.caption).size(12.).color(hi)).truncate());
                ui.add(Label::new(name.as_ref()).truncate())
                    .on_hover_text(self.path.display().to_string());
            });
            for (label, play) in [(crate::tr("Открыть"), true), (crate::tr("Показать"), false)]
            {
                if ui
                    .add_enabled(
                        self.actions.pending.is_none(),
                        Button::new(label).min_size(vec2(78., 32.)),
                    )
                    .on_hover_text(if play {
                        crate::tr("Открыть в проигрывателе")
                    } else {
                        "Выделить в Проводнике"
                    })
                    .clicked()
                {
                    self.actions.open(ui.ctx(), self.path.clone(), play);
                }
            }
            let copied = self
                .copied_until
                .is_some_and(|t| std::time::Instant::now() < t);
            if ui
                .add_sized(
                    [96., 32.],
                    Button::new(if copied {
                        crate::tr("Скопировано")
                    } else {
                        crate::tr("Копировать")
                    }),
                )
                .on_hover_text("Скопировать полный путь к файлу")
                .clicked()
            {
                ui.ctx().copy_text(self.path.display().to_string());
                let duration = std::time::Duration::from_secs(2);
                self.copied_until = Some(std::time::Instant::now() + duration);
                ui.ctx().request_repaint_after(duration);
            }
            hide = ui
                .add_sized([26., 32.], Button::new("×").frame(false))
                .on_hover_text("Скрыть карточку")
                .clicked();
        });
        self.actions.feedback(ui);
        hide
    }
}

impl Library {
    pub fn reset_view(&mut self) {
        let favorites = std::mem::take(&mut self.favorites);
        *self = Self {
            favorites,
            dates: std::mem::take(&mut self.dates),
            sources: std::mem::take(&mut self.sources),
            ..Default::default()
        };
    }
    fn clear_history(&mut self, entries: &mut Vec<PathBuf>) {
        if self.include_favorites {
            self.favorites.clear();
        }
        entries.retain(|p| self.favorites.contains(p));
        self.sources.retain(|p, _| self.favorites.contains(p));
        self.dates.retain(|p, _| self.favorites.contains(p));
        self.reset_view();
    }
    pub fn trim(&mut self, entries: &mut Vec<PathBuf>) {
        let mut ordinary = 0;
        entries.retain(|p| {
            if self.favorites.contains(p) {
                return true;
            }
            ordinary += 1;
            if ordinary > 80 {
                self.dates.remove(p);
                self.sources.remove(p);
                false
            } else {
                true
            }
        });
    }
    pub fn toggle(&mut self, path: &Path) {
        if !self.favorites.remove(path) {
            self.favorites.insert(path.to_owned());
        }
        self.confirm = false;
        self.include_favorites = false;
    }
    pub fn star(&self, ui: &mut Ui, path: &Path, hi: Color32, sub: Color32) -> bool {
        let marked = self.favorites.contains(path);
        let (rect, response) = ui.allocate_exact_size(vec2(26., 34.), Sense::click());
        let color = if marked || response.hovered() {
            hi
        } else {
            sub
        };
        let points: Vec<_> = (0..10)
            .map(|i| {
                let angle = std::f32::consts::PI * (i as f32 / 5. - 0.5);
                rect.center() + Vec2::angled(angle) * if i % 2 == 0 { 11. } else { 5. }
            })
            .collect();
        let p = ui.painter();
        if marked {
            for i in 0..10 {
                p.add(Shape::convex_polygon(
                    vec![rect.center(), points[i], points[(i + 1) % 10]],
                    color,
                    Stroke::NONE,
                ));
            }
        }
        p.add(Shape::closed_line(points, Stroke::new(1.5_f32, color)));
        response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if marked {
                crate::tr("Убрать из избранного")
            } else {
                crate::tr("В избранное")
            })
            .clicked()
    }

    pub fn matches(&self, entries: &[PathBuf]) -> Vec<usize> {
        let at = dates::now();
        let raw = self.query.trim();
        let link = sources::clean(raw);
        let q = raw.to_lowercase();
        entries
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let ext = p
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                let audio = matches!(
                    ext.as_str(),
                    "mp3" | "aac" | "m4a" | "flac" | "ogg" | "opus" | "wav" | "weba"
                );
                (self.period.includes(self.dates.get(p), at)
                    && (!self.only_favorites || self.favorites.contains(p))
                    && self.audio.is_none_or(|a| a == audio)
                    && (q.is_empty() || {
                        let source = self.sources.get(p);
                        if let Some(url) = &link {
                            source == Some(url)
                        } else {
                            let name = p
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .to_lowercase();
                            let url = source.map(|u| u.to_lowercase()).unwrap_or_default();
                            q.split_whitespace()
                                .all(|word| name.contains(word) || url.contains(word))
                        }
                    }))
                .then_some(i)
            })
            .collect()
    }
    pub fn remove(&mut self, entries: &mut Vec<PathBuf>, i: usize) {
        self.confirm = false;
        let path = entries.remove(i);
        let marked = self.favorites.remove(&path);
        let date = self.dates.remove(&path);
        let source = self.sources.remove(&path);
        self.undo = Some((i, path, marked, date, source));
    }
    fn restore(&mut self, entries: &mut Vec<PathBuf>) {
        if let Some((i, p, marked, date, source)) = self.undo.take() {
            if marked {
                self.favorites.insert(p.clone());
            }
            if !entries.contains(&p) {
                if let Some(source) = source {
                    self.sources.insert(p.clone(), source);
                }
                if let Some(date) = date {
                    self.dates.insert(p.clone(), date);
                }
                let limit = entries
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !self.favorites.contains(*v))
                    .nth(79)
                    .map(|(i, _)| i)
                    .unwrap_or(entries.len());
                entries.insert(i.min(if marked { entries.len() } else { limit }), p);
                self.trim(entries);
            }
        }
    }
    pub fn toolbar(&mut self, ui: &mut Ui, entries: &mut Vec<PathBuf>) -> bool {
        let mut changed = false;
        self.actions.feedback(ui);
        if !entries.is_empty() {
            ui.horizontal(|ui| {
                let search = ui.add_sized(
                    [ui.available_width() - 212., 32.],
                    TextEdit::singleline(&mut self.query)
                        .hint_text(crate::tr("Название, сайт или ссылка · Ctrl+F")),
                );
                if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
                    search.request_focus();
                }
                self.period.picker(ui);
                if ui.button("Сбросить").clicked() {
                    self.period = Default::default();
                    self.query.clear();
                    self.audio = None;
                    self.sizes.largest = false;
                    self.only_favorites = false;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (kind, label) in [
                    (None, crate::tr("Все")),
                    (Some(false), crate::tr("Видео")),
                    (Some(true), "Аудио"),
                ] {
                    ui.selectable_value(&mut self.audio, kind, label);
                }

                ui.toggle_value(
                    &mut self.only_favorites,
                    format!("Избранное ({})", self.favorites.len()),
                );
                if !self.confirm && self.picks.button(ui) {
                    self.export = Default::default();
                }
                if !self.picks.active
                    && !self.confirm
                    && ui.button(crate::tr("Очистить…")).clicked()
                {
                    self.include_favorites = false;
                    self.confirm = true;
                }
            });
        }
        if self.confirm {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::tr("Очистить историю? Файлы останутся на диске."));
                if !self.favorites.is_empty() {
                    ui.checkbox(&mut self.include_favorites, "Включая избранное");
                }
                if ui.button(crate::tr("Очистить")).clicked() {
                    self.clear_history(entries);
                    changed = true;
                }
                if ui.button(crate::tr("Отмена")).clicked() {
                    self.confirm = false;
                }
            });
        } else if self.undo.is_some() {
            ui.horizontal(|ui| {
                ui.label("Запись убрана из истории");
                if ui.button("Вернуть").clicked() {
                    self.restore(entries);
                    changed = true;
                }
            });
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_paths() {
        let dir = std::env::temp_dir().join(format!("vido-media-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let media = dir.join("Видео & звук.MP4");
        assert!(check_file(&media, true).is_err());
        fs::write(&media, b"test").unwrap();
        assert!(check_file(&media, true).is_ok());
        let other = dir.join("video.mp4.exe");
        fs::rename(&media, &other).unwrap();
        assert!(check_file(&media, false).is_err());
        assert!(check_file(&other, true).is_err());
        assert!(check_file(&other, false).is_ok());
        assert!(check_file(&dir, false).is_err());
        fs::remove_file(other).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn search_sources() {
        let items = ["Концерт лето.mp4", "Лето.mp3"].map(PathBuf::from);
        let mut l = Library::default();
        l.sources.insert(
            items[0].clone(),
            sources::clean("https://youtu.be/LXb3EKWsInQ").unwrap(),
        );
        for q in [
            "лето YouTube концерт",
            "https://youtu.be/LXb3EKWsInQ?si=test",
            "mp4 концерт",
        ] {
            l.query = q.into();
            assert_eq!(l.matches(&items), [0]);
        }
        l.query = "youtube mp3".into();
        assert!(l.matches(&items).is_empty());
    }
    #[test]
    fn search_and_filter() {
        let items = ["песня/фильм.mp4", "ПЕСНЯ.MP3", "песня.webm"].map(PathBuf::from);
        let mut l = Library {
            query: " песНя ".into(),
            ..Default::default()
        };
        assert_eq!(l.matches(&items), [1, 2]);
        l.audio = Some(true);
        assert_eq!(l.matches(&items), [1]);
        l.audio = Some(false);
        assert_eq!(l.matches(&items), [2]);
    }
    #[test]
    fn undo_filtered_index() {
        let mut items = vec![PathBuf::from("a.mp4"), PathBuf::from("b.mp3")];
        let mut l = Library {
            audio: Some(true),
            ..Default::default()
        };
        let i = l.matches(&items)[0];
        l.remove(&mut items, i);
        assert_eq!(items, [PathBuf::from("a.mp4")]);
        l.restore(&mut items);
        assert_eq!(l.matches(&items), [1]);
        l.remove(&mut items, 1);
        items.insert(0, "b.mp3".into());
        l.restore(&mut items);
        assert_eq!(items.len(), 2);
    }
}

#[test]
fn recent_card() {
    let path = PathBuf::from("C:/Музыка/Очень длинное название трека.mp3");
    let mut card = Recent::new(path.clone(), Some(12345678));
    assert!(card.listed(&[path]));
    assert!(!card.listed(&[]));
    let ctx = Context::default();
    for width in [450., 530., 710.] {
        let _ = ctx.run(RawInput::default(), |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let row = ui.scope(|ui| {
                    ui.set_width(width);
                    assert!(!card.show(ui, Color32::WHITE));
                });
                assert!(
                    row.response.rect.width() <= width + 1.,
                    "{width} -> {:?}",
                    row.response.rect
                );
            });
        });
    }
}

#[test]
fn favorite_retention() {
    let mut l = Library::default();
    let mut entries: Vec<PathBuf> = (0..90).map(|n| format!("Ролик {n}.mp4").into()).collect();
    let favorite = entries[89].clone();
    l.toggle(&favorite);
    l.reset_view();
    l.trim(&mut entries);
    assert_eq!(entries.len(), 81);
    l.only_favorites = true;
    l.query = "ролик".into();
    assert_eq!(l.matches(&entries), [80]);
    l.audio = Some(true);
    assert!(l.matches(&entries).is_empty());
    l.remove(&mut entries, 80);
    assert!(l.favorites.is_empty());
    l.restore(&mut entries);
    assert!(l.favorites.contains(&favorite));
    l.clear_history(&mut entries);
    assert_eq!(entries, [favorite]);
    l.include_favorites = true;
    l.clear_history(&mut entries);
    assert!(entries.is_empty() && l.favorites.is_empty());
}

#[test]
fn history_upgrade() {
    let paths = vec![PathBuf::from("C:/Моя музыка/песня.mp3")];
    let old = serde_json::to_vec(&(&paths, 12, 8)).unwrap();
    let (entries, theme, quality, mut stars, dates, sources) = read_history(&old).unwrap();
    assert_eq!(entries, paths);
    assert_eq!((theme, quality), (12, 8));
    assert!(stars.is_empty() && dates.is_empty());
    stars.insert(paths[0].clone());
    let new = serde_json::to_vec(&(&entries, theme, quality, &stars)).unwrap();
    assert_eq!(
        read_history(&new).unwrap(),
        (entries, theme, quality, stars, dates, sources)
    );
}

#[test]
fn dated_history() {
    let p = PathBuf::from("C:/Мои видео/ролик.mp4");
    let old = PathBuf::from("C:/old.mp3");
    let mut entries = vec![p.clone(), old];
    let mut l = Library::default();
    l.dates.insert(p.clone(), dates::stamp());
    l.toggle(&p);
    l.reset_view();
    l.period = dates::Period::Unknown;
    assert_eq!(l.matches(&entries), [1]);
    l.period = dates::Period::Days(7);
    assert_eq!(l.matches(&entries), [0]);
    l.remove(&mut entries, 0);
    assert!(l.dates.is_empty());
    l.restore(&mut entries);
    l.clear_history(&mut entries);
    let bytes = serde_json::to_vec(&(&entries, 1, 4, &l.favorites, &l.dates)).unwrap();
    assert_eq!(read_history(&bytes).unwrap().4.get(&p), l.dates.get(&p));
    assert_eq!(l.dates.len(), 1);
    l.include_favorites = true;
    l.clear_history(&mut entries);
    assert!(l.dates.is_empty());
}

#[test]
fn source_lifecycle() {
    let p = PathBuf::from("C:/Видео/фильм.mp4");
    let mut entries = vec![p.clone()];
    let mut l = Library::default();
    let link = sources::clean("https://youtu.be/LXb3EKWsInQ?si=test").unwrap();
    l.sources.insert(p.clone(), link.clone());
    l.dates.insert(p.clone(), dates::stamp());
    l.toggle(&p);
    l.reset_view();
    l.remove(&mut entries, 0);
    assert!(l.sources.is_empty());
    l.restore(&mut entries);
    l.clear_history(&mut entries);
    let bytes = serde_json::to_vec(&(&entries, 0, 4, &l.favorites, &l.dates, &l.sources)).unwrap();
    let saved = read_history(&bytes).unwrap();
    assert_eq!(saved.5.get(&p), Some(&link));
    assert!(saved.3.contains(&p) && saved.4.contains_key(&p));
    l.include_favorites = true;
    l.clear_history(&mut entries);
    assert!(l.sources.is_empty());
}
