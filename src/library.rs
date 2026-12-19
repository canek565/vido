use super::*;

#[derive(Default)]
pub struct Library {
    query: String,
    audio: Option<bool>,
    confirm: bool,
    undo: Option<(usize, PathBuf)>,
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
        if !entries.is_empty() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() - 94., 32.],
                    TextEdit::singleline(&mut self.query).hint_text("Поиск по названию"),
                );
                if ui.button("Сбросить").clicked() {
                    self.query.clear();
                    self.audio = None;
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (kind, label) in [(None, "Все"), (Some(false), "Видео"), (Some(true), "Аудио")]
                {
                    ui.selectable_value(&mut self.audio, kind, label);
                }
                ui.weak(format!(
                    "{} из {}",
                    self.matches(entries).len(),
                    entries.len()
                ));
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
