use super::*;
use std::{collections::HashSet, io::Write, path::Path};

#[derive(Default)]
struct Selection<'a> {
    links: Vec<&'a str>,
    missing: usize,
    duplicates: usize,
}

impl<'a> Selection<'a> {
    fn collect(entries: &[PathBuf], indices: &[usize], sources: &'a sources::Sources) -> Self {
        let mut seen = HashSet::new();
        let mut result = Self::default();
        for &i in indices {
            match sources.get(&entries[i]).map(String::as_str) {
                None => result.missing += 1,
                Some(url) if seen.insert(url) => result.links.push(url),
                Some(_) => result.duplicates += 1,
            }
        }
        result
    }
    fn text(&self) -> String {
        self.links.join("\r\n")
    }
}

// Write beside the destination so a failed write leaves any existing file intact.
pub(crate) fn save(path: &Path, text: &str) -> std::io::Result<()> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("txt"))
        || text.is_empty()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Выберите файл с расширением .txt",
        ));
    }
    if text.len() > import::LIMIT {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Список больше 1 МиБ. Сократите список.",
        ));
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = file
        .write_all(text.as_bytes())
        .and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[derive(Default)]
pub struct Export {
    feedback: Option<Result<String, String>>,
}
impl Export {
    pub fn controls(
        &mut self,
        ui: &mut Ui,
        entries: &[PathBuf],
        indices: &[usize],
        sources: &sources::Sources,
    ) -> Option<String> {
        let selected = Selection::collect(entries, indices, sources);
        let n = selected.links.len();
        let mut draft = None;
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("Ссылок: {n}")).on_hover_text(format!(
                "Без ссылки: {}\nПовторов: {}\nПовторяющиеся ссылки учитываются один раз.",
                selected.missing, selected.duplicates
            ));
            ui.add_enabled_ui(n > 0, |ui| {
                if ui
                    .button(crate::tr("Сохранить TXT"))
                    .on_hover_text("Только уникальные ссылки из текущей выборки")
                    .clicked()
                {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Текстовый файл", &["txt"])
                        .set_file_name("Vido-links.txt")
                        .save_file()
                    {
                        self.feedback = Some(
                            save(&path, &selected.text())
                                .map(|_| format!("Сохранено ссылок: {n}"))
                                .map_err(|e| format!("Не удалось сохранить TXT. {e}")),
                        );
                    }
                }
                if ui
                    .button(crate::tr("Копировать"))
                    .on_hover_text("Скопировать ссылки по одной на строку")
                    .clicked()
                {
                    match arboard::Clipboard::new().and_then(|mut c| c.set_text(selected.text())) {
                        Ok(()) => self.feedback = Some(Ok(format!("Скопировано ссылок: {n}"))),
                        Err(_) => self.feedback = Some(Err("Буфер обмена недоступен".into())),
                    }
                }
                if ui
                    .button("В список")
                    .on_hover_text("Добавить в черновик без запуска скачивания")
                    .clicked()
                {
                    draft = Some(selected.text());
                }
            });
        });
        if let Some(result) = &self.feedback {
            let mut dismiss = false;
            ui.horizontal_wrapped(|ui| {
                match result {
                    Ok(msg) => ui.label(msg),
                    Err(msg) => ui.colored_label(ui.visuals().error_fg_color, msg),
                };
                dismiss = ui.button(crate::tr("Закрыть")).clicked();
            });
            if dismiss {
                self.feedback = None;
            }
        }
        draft
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtered_round_trip() {
        let paths = [
            "личное.mp4",
            "video.mp4",
            "audio.mp3",
            "missing.mp4",
            "clip.mp4",
        ]
        .map(PathBuf::from);
        let a = "https://www.youtube.com/watch?v=LXb3EKWsInQ";
        let b = "https://www.instagram.com/reel/abc/";
        let sources = sources::Sources::from([
            (paths[0].clone(), "https://example.org/private".into()),
            (paths[1].clone(), a.into()),
            (paths[2].clone(), a.into()),
            (paths[4].clone(), b.into()),
        ]);
        let selection = Selection::collect(&paths, &[4, 3, 2, 1], &sources);
        assert_eq!(selection.links, [b, a]);
        assert_eq!((selection.missing, selection.duplicates), (1, 1));
        let path = std::env::temp_dir().join(format!("vido-export-{}.txt", std::process::id()));
        save(&path, &selection.text()).unwrap();
        assert_eq!(import::read(&path).unwrap(), format!("{b}\n{a}"));
        assert!(save(&path, "").is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), format!("{b}\r\n{a}"));
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn draft_append() {
        let mut jobs = Manager::default();
        jobs.append_links("https://example.org/first");
        jobs.append_links("https://example.org/second\r\nhttps://example.org/third");
        assert_eq!(jobs.draft.lines().count(), 3);
        assert!(jobs.active.is_none());
    }
}
