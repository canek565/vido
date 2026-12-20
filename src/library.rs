use super::*;
use std::path::Path;

fn check_file(path: &Path, play: bool) -> Result<(), &'static str> {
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
    pub sizes: sizes::Sizes,
    pub actions: FileActions,
    query: String,
    audio: Option<bool>,
    confirm: bool,
    undo: Option<(usize, PathBuf)>,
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
                if ui.button("Закрыть").clicked() {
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
                .unwrap_or_else(|| "Последняя загрузка".into()),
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
            for (label, play) in [("Открыть", true), ("Показать", false)] {
                if ui
                    .add_enabled(
                        self.actions.pending.is_none(),
                        Button::new(label).min_size(vec2(78., 32.)),
                    )
                    .on_hover_text(if play {
                        "Открыть в проигрывателе"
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
                        "Скопировано"
                    } else {
                        "Копировать"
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
    pub fn matches(&self, entries: &[PathBuf]) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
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
                (self.audio.is_none_or(|a| a == audio)
                    && p.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&q))
                .then_some(i)
            })
            .collect()
    }
    pub fn remove(&mut self, entries: &mut Vec<PathBuf>, i: usize) {
        self.confirm = false;
        self.undo = Some((i, entries.remove(i)));
    }
    fn restore(&mut self, entries: &mut Vec<PathBuf>) {
        if let Some((i, p)) = self.undo.take() {
            if !entries.contains(&p) {
                entries.insert(i.min(entries.len()).min(79), p);
                entries.truncate(80);
            }
        }
    }
    pub fn toolbar(&mut self, ui: &mut Ui, entries: &mut Vec<PathBuf>) -> bool {
        let mut changed = false;
        self.actions.feedback(ui);
        if !entries.is_empty() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() - 94., 32.],
                    TextEdit::singleline(&mut self.query).hint_text("Поиск по названию"),
                );
                if ui.button("Сбросить").clicked() {
                    self.query.clear();
                    self.audio = None;
                    self.sizes.largest = false;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (kind, label) in [(None, "Все"), (Some(false), "Видео"), (Some(true), "Аудио")]
                {
                    ui.selectable_value(&mut self.audio, kind, label);
                }

                if !self.confirm && ui.button("Очистить всё").clicked() {
                    self.confirm = true;
                }
            });
        }
        if self.confirm {
            ui.horizontal_wrapped(|ui| {
                ui.label("Очистить всю историю? Файлы останутся на диске.");
                if ui.button("Очистить").clicked() {
                    entries.clear();
                    *self = Self::default();
                    changed = true;
                }
                if ui.button("Отмена").clicked() {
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
