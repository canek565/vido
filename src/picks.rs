use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Picks {
    pub active: bool,
    paths: Vec<PathBuf>,
}
impl Picks {
    pub fn button(&mut self, ui: &mut Ui) -> bool {
        let label = if self.active {
            "Завершить выбор"
        } else {
            "Выбрать"
        };
        if ui
            .selectable_label(self.active, label)
            .on_hover_text("Отметить записи для работы со ссылками")
            .clicked()
        {
            self.active = !self.active;
            self.paths.clear();
            true
        } else {
            false
        }
    }
    fn mark(&mut self, path: &PathBuf, checked: bool) {
        if checked {
            if !self.paths.contains(path) {
                self.paths.push(path.clone());
            }
        } else {
            self.paths.retain(|p| p != path);
        }
    }
    fn add_visible(&mut self, entries: &[PathBuf], visible: &[usize], sources: &sources::Sources) {
        let mut known: std::collections::HashSet<_> = self.paths.iter().cloned().collect();
        for &i in visible {
            let path = &entries[i];
            if sources.contains_key(path) && known.insert(path.clone()) {
                self.paths.push(path.clone());
            }
        }
    }
    fn indices(&mut self, entries: &[PathBuf], sources: &sources::Sources) -> Vec<usize> {
        let positions: HashMap<_, _> = entries.iter().enumerate().map(|(i, p)| (p, i)).collect();
        self.paths
            .retain(|p| sources.contains_key(p) && positions.contains_key(p));
        self.paths.iter().map(|p| positions[p]).collect()
    }
    pub fn controls(
        &mut self,
        ui: &mut Ui,
        entries: &[PathBuf],
        visible: &[usize],
        sources: &sources::Sources,
    ) -> Vec<usize> {
        let mut indices = self.indices(entries, sources);
        ui.horizontal_wrapped(|ui| {
            let shown: std::collections::HashSet<_> = visible.iter().copied().collect();
            let hidden = indices.iter().filter(|i| !shown.contains(*i)).count();
            ui.menu_button(format!("Выбрано: {}", indices.len()), |ui| {
                ui.set_width(310.);
                if indices.is_empty() {
                    ui.weak("Отметьте записи со ссылками");
                } else {
                    ui.strong("Порядок выбора");
                    ScrollArea::vertical().max_height(202.).show(ui, |ui| {
                        for (position, &i) in indices.iter().enumerate() {
                            let path = &entries[i];
                            let name = path.file_name().unwrap_or_default().to_string_lossy();
                            ui.add(Label::new(format!("{}. {name}", position + 1)).truncate())
                                .on_hover_text(path.display().to_string());
                        }
                    });
                }
            });
            if hidden > 0 {
                ui.weak(format!("Скрыто: {hidden}"))
                    .on_hover_text("Скрытые фильтрами записи тоже войдут в подборку");
            }
            if ui
                .button("Выбрать найденные")
                .on_hover_text("Добавить показанные записи со ссылками в текущем порядке")
                .clicked()
            {
                self.add_visible(entries, visible, sources);
                indices = self.indices(entries, sources);
            }
            if ui
                .add_enabled(!indices.is_empty(), Button::new("Снять все"))
                .clicked()
            {
                self.paths.clear();
                indices.clear();
            }
        });
        indices
    }
    pub fn row(
        &mut self,
        ui: &mut Ui,
        path: &PathBuf,
        source: Option<&String>,
        hi: Color32,
        panel: Color32,
    ) {
        let rank = self.paths.iter().position(|p| p == path);
        let mut checked = rank.is_some();
        let label = path.file_name().unwrap_or_default().to_string_lossy();
        let fill = if checked {
            ui.visuals().selection.bg_fill.linear_multiply(0.23)
        } else {
            panel
        };
        Frame::new()
            .fill(fill)
            .corner_radius(10)
            .inner_margin(9)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(i) = rank {
                        ui.colored_label(hi, format!("№{}", i + 1));
                    }
                    let platform = source.map_or("Нет ссылки", |s| sources::platform(s));
                    let width = ui.available_width() - 110.;
                    ui.add_enabled_ui(source.is_some(), |ui| {
                        ui.set_width(width);
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Truncate);
                        let response = ui
                            .checkbox(&mut checked, label.as_ref())
                            .on_hover_text(path.display().to_string());
                        if response.changed() {
                            self.mark(path, checked);
                        }
                    });
                    ui.weak(platform);
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_history_resets_selection_only() {
        let path = PathBuf::from("sample.mp4");
        let mut library = library::Library::default();
        library.favorites.insert(path.clone());
        library.picks.active = true;
        library.picks.mark(&path, true);
        library.reset_view();
        assert!(library.favorites.contains(&path));
        assert!(!library.picks.active && library.picks.paths.is_empty());
    }
    #[test]
    fn selection_order() {
        let mut entries = ["one.mp4", "two.mp3", "old.mp4", "three.mp4"]
            .map(PathBuf::from)
            .to_vec();
        let mut sources = sources::Sources::new();
        for i in [0, 1, 3] {
            sources.insert(entries[i].clone(), format!("https://example.org/{i}"));
        }
        let mut picks = Picks::default();
        picks.add_visible(&entries, &[3, 2, 0], &sources);
        picks.add_visible(&entries, &[1, 0], &sources);
        assert_eq!(picks.indices(&entries, &sources), [3, 0, 1]);
        entries.insert(0, "latest.mp4".into());
        assert_eq!(picks.indices(&entries, &sources), [4, 1, 2]);
        sources.remove(&entries[1]);
        picks.mark(&entries[4], false);
        assert_eq!(picks.indices(&entries, &sources), [2]);
    }
}
