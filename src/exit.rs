use super::*;

#[derive(Default, Debug, PartialEq)]
pub struct ExitRisk {
    private: usize,
    failed: usize,
    draft: usize,
    save_error: bool,
}
impl ExitRisk {
    pub fn any(&self) -> bool {
        self != &Self::default()
    }
}

impl Manager {
    pub fn exit_risk(&self, queue: &VecDeque<Job>) -> ExitRisk {
        ExitRisk {
            private: self
                .active
                .iter()
                .chain(self.paused.iter())
                .chain(self.workers.iter().map(|w| &w.job))
                .chain(queue.iter())
                .filter(|job| job.3)
                .count(),
            failed: self.failed.len(),
            draft: self.draft.lines().filter(|s| !s.trim().is_empty()).count(),
            save_error: self.queue_save_error,
        }
    }

    pub fn request_exit(&mut self, queue: &VecDeque<Job>) {
        if self.closing {
            return;
        }
        if self.exit_risk(queue).any() || self.confirm_exit {
            self.confirm_exit = true;
        } else {
            self.begin_exit();
        }
    }

    fn begin_exit(&mut self) {
        self.confirm_exit = false;
        self.accepted_save_error = self.queue_save_error;
        self.closing = true;
        let _ = self
            .signal
            .compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub fn exit_dialog(&mut self, ctx: &Context, queue: &VecDeque<Job>) {
        if !self.confirm_exit {
            return;
        }
        let risk = self.exit_risk(queue);
        let response = Modal::new(Id::new("confirm-exit")).show(ctx, |ui| {
            ui.set_width(380.);
            ui.spacing_mut().item_spacing = vec2(10., 12.);
            ui.heading(crate::tr("Закрыть Vido?"));
            if risk.save_error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    "Не удалось сохранить очередь. После выхода часть задач может потеряться.",
                );
            }
            if risk.private > 0 {
                ui.label(format!(
                    "После выхода не восстановятся задачи без истории ({}).",
                    risk.private
                ));
            }
            if risk.failed > 0 {
                ui.label(format!(
                    "Список «Не удалось» будет очищен. Записей в нём — {}.",
                    risk.failed
                ));
                self.save_failed_button(ui);
            }
            if risk.draft > 0 {
                ui.label(format!(
                    "После выхода черновик закроется. Строк в нём — {}.",
                    risk.draft
                ));
                self.save_draft_button(ui);
            }
            if !risk.any() {
                ui.label("Все временные задачи завершены.");
            }
            ui.weak("Скачанные файлы останутся на диске.");
            ui.horizontal(|ui| {
                let stay = ui
                    .add_sized([184., 36.], Button::new(crate::tr("Остаться")))
                    .clicked();
                let exit = ui
                    .add_sized([184., 36.], Button::new(crate::tr("Выйти")))
                    .clicked();
                (stay, exit)
            })
            .inner
        });
        if response.inner.0 || response.should_close() {
            self.confirm_exit = false;
            ctx.request_repaint();
        } else if response.inner.1 {
            self.begin_exit();
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn job(private: bool) -> Job {
        (
            "https://example.org/test".into(),
            4,
            PathBuf::from("C:/out"),
            private,
        )
    }
    #[test]
    fn protect_private_tasks() {
        let mut m = Manager::default();
        m.active = Some(job(false));
        let mut queue = VecDeque::from([job(true), job(false)]);
        m.request_exit(&queue);
        assert!(m.confirm_exit && !m.closing);
        assert_eq!(m.signal.load(Ordering::Relaxed), 0);
        m.active = None;
        assert!(m.next_job(&mut queue).is_none());
        assert_eq!(queue.len(), 2);
        m.confirm_exit = false;
        assert_eq!(m.next_job(&mut queue), Some(job(true)));
        m.paused = Some(job(true));
        m.request_exit(&queue);
        assert!(m.confirm_exit);
        m.begin_exit();
        assert!(m.closing && !m.confirm_exit);
        assert_eq!(m.signal.load(Ordering::Relaxed), 1);
    }
    #[test]
    fn exit_risks() {
        let mut m = Manager::default();
        let queue = VecDeque::from([job(false)]);
        m.private = true;
        assert!(!m.exit_risk(&queue).any());
        m.active = Some(job(true));
        m.draft = "one\n  \ntwo".into();
        m.failed.push((job(false), "title".into(), "error".into()));
        m.queue_save_error = true;
        assert_eq!(
            m.exit_risk(&queue),
            ExitRisk {
                private: 1,
                failed: 1,
                draft: 2,
                save_error: true
            }
        );
        let mut normal = Manager::default();
        normal.active = Some(job(false));
        normal.request_exit(&queue);
        assert!(normal.closing && !normal.confirm_exit);
    }
}

#[test]
fn escape_preserves_draft() {
    let ctx = Context::default();
    let queue = VecDeque::new();
    let mut m = Manager::default();
    m.draft = "https://example.org/unfinished".into();
    m.request_exit(&queue);
    for _ in 0..2 {
        let _ = ctx.run(RawInput::default(), |ctx| m.exit_dialog(ctx, &queue));
    }
    assert!(m.confirm_exit);
    let mut input = RawInput::default();
    input.events.push(eframe::egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    let _ = ctx.run(input, |ctx| m.exit_dialog(ctx, &queue));
    assert!(!m.confirm_exit && !m.closing);
    assert_eq!(m.draft, "https://example.org/unfinished");
}
