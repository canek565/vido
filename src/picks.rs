use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Picks {
    pub active: bool,
    paths: Vec<PathBuf>,
    history: EditHistory,
    editing: Option<Vec<PathBuf>>,
}
impl Picks {
    pub fn button(&mut self, ui: &mut Ui) -> bool {
        let label = if self.active {
            crate::tr("Завершить выбор")
        } else {
            crate::tr("Выбрать")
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
            if ui
                .add_enabled(
                    !indices.is_empty(),
                    Button::new(format!("Выбрано: {}  ·  Порядок", indices.len())),
                )
                .clicked()
            {
                self.editing = Some(self.paths.clone());
            }
            if hidden > 0 {
                ui.weak(format!("Скрыто: {hidden}"))
                    .on_hover_text("Скрытые фильтрами записи тоже войдут в подборку");
            }
            if ui
                .button(crate::tr("Выбрать найденные"))
                .on_hover_text("Добавить показанные записи со ссылками в текущем порядке")
                .clicked()
            {
                self.add_visible(entries, visible, sources);
                indices = self.indices(entries, sources);
            }
            if ui
                .add_enabled(!indices.is_empty(), Button::new(crate::tr("Снять все")))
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

#[derive(Default)]
struct EditHistory {
    undo: Vec<Vec<PathBuf>>,
    redo: Vec<Vec<PathBuf>>,
}

impl EditHistory {
    fn record(&mut self, paths: &[PathBuf]) {
        if self.undo.len() == 50 {
            self.undo.remove(0);
        }
        self.undo.push(paths.to_vec());
        self.redo.clear();
    }

    fn step(&mut self, paths: &mut Vec<PathBuf>, forward: bool) {
        let (src, dest) = if forward {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(previous) = src.pop() {
            dest.push(std::mem::replace(paths, previous));
        }
    }
}

#[test]
fn restore_removed_and_branch() {
    let mut h = EditHistory::default();
    let mut p = ["a", "b", "c"].map(PathBuf::from).to_vec();
    let original = p.clone();
    h.record(&p);
    p.remove(1);
    h.record(&p);
    p.reverse();
    h.step(&mut p, false);
    h.step(&mut p, false);
    assert_eq!(p, original);
    h.step(&mut p, true);
    assert_eq!(p, [original[0].clone(), original[2].clone()]);
    h.record(&p);
    p.clear();
    h.step(&mut p, true);
    assert!(p.is_empty());
    h.step(&mut p, false);
    assert_eq!(p.len(), 2);
}

struct Dragged(usize);

fn move_to(paths: &mut Vec<PathBuf>, from: usize, to: usize) {
    if from != to && from < paths.len() && to < paths.len() {
        let path = paths.remove(from);
        paths.insert(to, path);
    }
}

impl Picks {
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    fn finish(&mut self, apply: bool) {
        self.history = EditHistory::default();
        if let Some(paths) = self.editing.take() {
            if apply {
                self.paths = paths;
            }
        }
    }

    pub fn editor(&mut self, ctx: &Context, hi: Color32) {
        let Some(paths) = self.editing.as_mut() else {
            return;
        };
        let dialog = Modal::new(Id::new("selection-order")).show(ctx, |ui| {
            ui.set_width(452.);
            ui.spacing_mut().item_spacing = vec2(8., 10.);
            ui.horizontal(|ui| {
                ui.heading(format!("Порядок подборки · {}", paths.len()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(paths.len() > 1, Button::new(crate::tr("Развернуть")))
                        .on_hover_text("Поменять порядок на обратный")
                        .clicked()
                    {
                        self.history.record(paths);
                        paths.reverse();
                    }
                });
            });

            ui.horizontal(|ui| {
                for (forward, label, tip, key) in [
                    (
                        false,
                        crate::tr("Назад"),
                        "Отменить действие (Ctrl+Z)",
                        Key::Z,
                    ),
                    (
                        true,
                        crate::tr("Вперёд"),
                        "Повторить действие (Ctrl+Y)",
                        Key::Y,
                    ),
                ] {
                    let stack = if forward {
                        &self.history.redo
                    } else {
                        &self.history.undo
                    };
                    let clicked = ui
                        .add_enabled(!stack.is_empty(), Button::new(label))
                        .on_hover_text(tip)
                        .clicked();
                    if clicked || ui.input_mut(|input| input.consume_key(Modifiers::CTRL, key)) {
                        self.history.step(paths, forward);
                    }
                }
                ui.weak("Тяните за точки или нажимайте стрелки.");
            });
            let mut movement = None;
            let mut remove = None;
            ScrollArea::vertical()
                .id_salt("order-rows")
                .max_height((ctx.screen_rect().height() - 250.).clamp(120., 360.))
                .show(ui, |ui| {
                    if paths.is_empty() {
                        ui.label("Подборка пуста. История сохранена.");
                    }
                    for (i, path) in paths.iter().enumerate() {
                        let row = ui
                            .horizontal(|ui| {
                                let (rect, handle) =
                                    ui.allocate_exact_size(vec2(24., 32.), Sense::drag());
                                #[cfg(test)]
                                ctx.data_mut(|data| {
                                    data.insert_temp(Id::new(("test-handle", i)), rect.center())
                                });
                                handle.dnd_set_drag_payload(Dragged(i));
                                if handle.dragged() {
                                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                                }
                                for x in [-3., 3.] {
                                    for y in [-6., 0., 6.] {
                                        ui.painter().circle_filled(
                                            rect.center() + vec2(x, y),
                                            1.5,
                                            hi,
                                        );
                                    }
                                }
                                let name = path.file_name().unwrap_or_default().to_string_lossy();
                                ui.add_sized(
                                    [ui.available_width() - 124., 32.],
                                    Label::new(format!("{}. {}", i + 1, name)).truncate(),
                                )
                                .on_hover_text(path.display().to_string());
                                for (enabled, label, tip, target) in [
                                    (i > 0, "↑", "Выше", i.saturating_sub(1)),
                                    (i + 1 < paths.len(), "↓", "Ниже", i + 1),
                                ] {
                                    if ui
                                        .add_enabled(
                                            enabled,
                                            Button::new(label).min_size(vec2(32., 30.)),
                                        )
                                        .on_hover_text(tip)
                                        .clicked()
                                    {
                                        movement = Some((i, target));
                                    }
                                }
                                if ui
                                    .add_sized([30., 30.], Button::new("×"))
                                    .on_hover_text("Убрать только из подборки")
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            })
                            .response;
                        if let Some(source) = row.dnd_hover_payload::<Dragged>() {
                            let y = if source.0 < i {
                                row.rect.bottom() + 2.
                            } else {
                                row.rect.top() - 2.
                            };
                            ui.painter()
                                .hline(row.rect.x_range(), y, Stroke::new(2.0_f32, hi));
                        }
                        if let Some(source) = row.dnd_release_payload::<Dragged>() {
                            movement = Some((source.0, i));
                        }
                    }
                });
            if let Some((from, to)) = movement {
                if from != to && from < paths.len() && to < paths.len() {
                    self.history.record(paths);
                    move_to(paths, from, to);
                }
            }
            if let Some(i) = remove {
                self.history.record(paths);
                paths.remove(i);
            }
            ui.separator();
            ui.horizontal(|ui| {
                let cancel = ui
                    .add_sized([220., 36.], Button::new(crate::tr("Отмена")))
                    .clicked();
                let apply = ui
                    .add_sized([220., 36.], Button::new(crate::tr("Применить")))
                    .clicked();
                (cancel, apply)
            })
            .inner
        });
        if dialog.should_close() || dialog.inner.0 {
            self.finish(false);
        } else if dialog.inner.1 {
            self.finish(true);
        }
    }
}

#[test]
fn order_apply_and_cancel() {
    let items = ["a", "b", "c", "d"].map(PathBuf::from);
    let mut picks = Picks {
        active: true,
        paths: items.to_vec(),
        history: EditHistory::default(),
        editing: Some(items.to_vec()),
    };
    let edit = picks.editing.as_mut().unwrap();
    move_to(edit, 0, 3);
    assert_eq!(
        edit.iter().collect::<Vec<_>>(),
        [&items[1], &items[2], &items[3], &items[0]]
    );
    edit.remove(1);
    picks.finish(false);
    assert_eq!(picks.paths, items);
    picks.editing = Some(items.to_vec());
    let edit = picks.editing.as_mut().unwrap();
    move_to(edit, 3, 1);
    edit.reverse();
    edit.remove(1);
    picks.finish(true);
    let sources = items.iter().map(|p| (p.clone(), "link".into())).collect();
    assert_eq!(picks.indices(&items, &sources), [2, 3, 0]);
}

#[test]
fn drag_in_editor() {
    use eframe::egui::Event as Input;
    let ctx = Context::default();
    let paths = ["first.mp4", "second.mp4", "third.mp4"].map(PathBuf::from);
    let mut picks = Picks {
        active: true,
        paths: paths.to_vec(),
        history: EditHistory::default(),
        editing: Some(paths.to_vec()),
    };
    let mut frame = |events: Vec<Input>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(620., 590.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| picks.editor(ctx, Color32::WHITE));
    };
    for _ in 0..4 {
        frame(vec![]);
    }
    let handle = |i: usize| {
        ctx.data_mut(|d| d.get_temp::<Pos2>(Id::new(("test-handle", i))))
            .unwrap()
    };
    let from = handle(0);
    let to = handle(2) + vec2(60., 0.);
    let button = |pos, pressed| Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Input::PointerMoved(from)]);
    frame(vec![button(from, true)]);
    frame(vec![Input::PointerMoved(from + vec2(0., 12.))]);
    frame(vec![Input::PointerMoved(to)]);
    frame(vec![button(to, false)]);
    let shortcut = |key| Input::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::CTRL,
    };
    frame(vec![shortcut(Key::Z)]);
    assert_eq!(picks.editing.as_deref(), Some(paths.as_slice()));
    let _ = ctx.run(
        RawInput {
            events: vec![shortcut(Key::Y)],
            ..Default::default()
        },
        |ctx| picks.editor(ctx, Color32::WHITE),
    );
    assert_eq!(picks.editing.as_ref().unwrap().last(), Some(&paths[0]));
    picks.finish(false);
    assert!(picks.history.undo.is_empty() && picks.history.redo.is_empty());
    assert_eq!(picks.paths, paths);
}
