use super::*;
use std::{io::Read, path::Path};

pub(crate) const LIMIT: usize = 1024 * 1024;
const ENCODING: &str = "Сохраните TXT в UTF-8 или UTF-16 с меткой порядка байтов.";
fn decode(data: &[u8]) -> Result<String, &'static str> {
    if data.len() > LIMIT {
        return Err("Размер TXT не должен превышать 1 МиБ.");
    }
    let raw = if data.starts_with(&[255, 254]) || data.starts_with(&[254, 255]) {
        if data.len() % 2 != 0 {
            return Err(ENCODING);
        }
        let words = data[2..]
            .chunks_exact(2)
            .map(|b| {
                if data[0] == 255 {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            })
            .collect::<Vec<_>>();
        String::from_utf16(&words).map_err(|_| ENCODING)?
    } else {
        std::str::from_utf8(data)
            .map_err(|_| ENCODING)?
            .trim_start_matches('\u{feff}')
            .to_owned()
    };
    if raw.contains('\0') {
        return Err(ENCODING);
    }
    let lines = raw
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return Err("В файле нет ссылок.");
    }
    Ok(lines.join("\n"))
}
pub(crate) fn read(path: &Path) -> Result<String, &'static str> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
    {
        return Err("Выберите текстовый файл с расширением .txt");
    }
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(LIMIT as u64 + 1).read_to_end(&mut data))
        .map_err(|_| "Не удалось прочитать TXT. Проверьте доступ к файлу.")?;
    decode(&data)
}
#[derive(Default)]
pub struct Import {
    saved: Option<(Id, Result<(), String>)>,
    pending: Option<Receiver<Result<String, &'static str>>>,
    error: Option<&'static str>,
}
impl Import {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    fn start(&mut self, ctx: &Context, path: PathBuf) {
        if self.busy() {
            return;
        }
        self.error = None;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read(&path));
            ctx.request_repaint();
        });
    }
    pub fn cancel(&mut self) {
        *self = Self::default();
    }
}
impl Manager {
    pub fn append_links(&mut self, s: &str) {
        if s.trim().is_empty() {
            return;
        }
        if !self.draft.is_empty() && !self.draft.ends_with('\n') {
            self.draft.push('\n');
        }
        self.draft.push_str(s.trim());
        self.import.error = None;
    }
    pub fn handle_txt(&mut self, ctx: &Context) {
        if self.confirm_exit || self.closing {
            return;
        }
        if let Some(rx) = &self.import.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                result => {
                    self.import.pending = None;
                    match result.unwrap_or(Err("Не удалось прочитать файл."))
                    {
                        Ok(text) => self.append_links(&text),
                        Err(msg) => self.import.error = Some(msg),
                    }
                }
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() || self.import.busy() {
            return;
        }
        self.list = true;
        if dropped.len() == 1 {
            if let Some(path) = dropped[0].path.clone() {
                self.import.start(ctx, path);
                return;
            }
        }
        self.import.error = Some("Перетащите один TXT-файл со ссылками.");
    }
    pub fn save_draft_button(&mut self, ui: &mut Ui) {
        let stamp = Id::new(&self.draft);
        if self
            .import
            .saved
            .as_ref()
            .is_some_and(|(id, _)| *id != stamp)
        {
            self.import.saved = None;
        }
        if ui
            .add_enabled(
                !self.import.busy() && !self.draft.trim().is_empty(),
                Button::new(crate::tr("Сохранить черновик в TXT")),
            )
            .on_hover_text(
                "Записать весь текст в выбранный файл, включая повторы и строки с ошибками",
            )
            .clicked()
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Текстовый файл", &["txt"])
                .set_file_name("Vido-draft.txt")
                .save_file()
            {
                let result = export::save(&path, &self.draft)
                    .map_err(|e| format!("Не удалось сохранить TXT. {e}"));
                self.import.saved = Some((stamp, result));
            }
        }
        if let Some((_, result)) = &self.import.saved {
            match result {
                Ok(()) => {
                    ui.weak(crate::tr("Копия сохранена в TXT"));
                }
                Err(msg) => {
                    ui.colored_label(ui.visuals().error_fg_color, msg);
                }
            }
        }
    }
    pub fn import_bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if self.import.busy() {
                ui.spinner();
                ui.label("Читаем список…");
                if ui.button(crate::tr("Отмена")).clicked() {
                    self.import.cancel();
                }
            } else {
                if ui.button(crate::tr("Открыть TXT")).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(crate::tr("Список ссылок"), &["txt"])
                        .pick_file()
                    {
                        self.import.start(ui.ctx(), path);
                    }
                }
                self.save_draft_button(ui);
            }
        });
        ui.weak(crate::tr(
            "Можно перетащить TXT в окно. По одной ссылке на строку.",
        ));
        if let Some(msg) = self.import.error {
            ui.colored_label(ui.visuals().error_fg_color, msg);
        }
    }
}

#[test]
fn txt_formats() {
    let expected = "https://example.org/тест#part";
    let s = format!("# заметка\r\n  {expected}  \r\n\r\n");
    assert_eq!(decode(format!("\u{feff}{s}").as_bytes()).unwrap(), expected);
    for le in [true, false] {
        let bytes: Vec<_> = format!("\u{feff}{s}")
            .encode_utf16()
            .flat_map(|u| if le { u.to_le_bytes() } else { u.to_be_bytes() })
            .collect();
        assert_eq!(decode(&bytes).unwrap(), expected);
    }
    assert!(decode(&[255, 254, 1]).is_err());
    assert!(decode(&vec![32; LIMIT + 1]).is_err());
    assert!(decode(b"# empty").is_err());
    assert!(decode(b"a\0b").is_err());
}

#[test]
fn drop_keeps_draft() {
    let ctx = Context::default();
    let mut m = Manager::default();
    m.append_links("https://example.org/old");
    let path = std::env::temp_dir().join(format!("vido-drop-{}.TXT", std::process::id()));
    fs::write(&path, "https://example.org/new").unwrap();
    let mut input = RawInput::default();
    input.dropped_files.push(DroppedFile {
        path: Some(path.clone()),
        ..Default::default()
    });
    let _ = ctx.run(input, |ctx| m.handle_txt(ctx));
    for _ in 0..100 {
        if !m.import.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        let _ = ctx.run(RawInput::default(), |ctx| m.handle_txt(ctx));
    }
    fs::remove_file(path).unwrap();
    assert!(m.list && !m.import.busy() && m.active.is_none());
    assert_eq!(m.draft, "https://example.org/old\nhttps://example.org/new");
}

#[test]
fn draft_txt_roundtrip() {
    let dir = std::env::temp_dir().join(format!("vido-draft-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("черновик.txt");
    let draft = "https://example.org/ролик\nошибка в ссылке\nhttps://example.org/ролик";
    export::save(&path, draft).unwrap();
    assert_eq!(read(&path).unwrap(), draft);
    assert!(export::save(&path, &"a".repeat(LIMIT + 1)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), draft);
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
