use super::*;
use std::{collections::HashMap, path::Path};

#[derive(Default)]
pub struct Sizes {
    values: HashMap<PathBuf, Option<u64>>,
    pending: Option<Receiver<(PathBuf, Option<u64>)>>,
    pub largest: bool,
}

pub(crate) fn local_size(path: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        // Never probe UNC shares or device paths when opening the history.
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return None;
        };
        if !path.is_absolute()
            || !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        {
            return None;
        }
    }
    if !path.is_absolute() {
        return None;
    }
    fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file())
        .map(|m| m.len())
}
impl Sizes {
    pub fn downloaded(&mut self, path: PathBuf, bytes: Option<u64>) {
        self.values.insert(path, bytes);
    }
    pub fn update(&mut self, entries: &[PathBuf], ctx: &Context) {
        if self.pending.is_none() {
            let paths: Vec<_> = entries
                .iter()
                .filter(|p| !self.values.contains_key(*p))
                .cloned()
                .collect();
            if paths.is_empty() {
                return;
            }
            let ctx = ctx.clone();
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                for path in paths {
                    let size = local_size(&path);
                    if tx.send((path, size)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
                drop(tx);
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            loop {
                match rx.try_recv() {
                    Ok((p, s)) => {
                        self.values.entry(p).or_insert(s);
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.pending = None;
                        ctx.request_repaint();
                        break;
                    }
                }
            }
        }
    }
    pub fn label(&self, path: &Path) -> String {
        match self.values.get(path) {
            Some(Some(n)) => progress::size(*n as f64),
            Some(None) => "Размер недоступен".into(),
            None => "Проверяем…".into(),
        }
    }
    pub fn sort(&self, entries: &[PathBuf], indices: &mut [usize]) {
        if self.largest && self.pending.is_none() {
            indices.sort_by_key(|&i| {
                std::cmp::Reverse(self.values.get(&entries[i]).copied().flatten())
            });
        }
    }
    fn summary(&self, entries: &[PathBuf], indices: &[usize]) -> String {
        let mut bytes = 0u128;
        let mut unknown = 0;
        for &i in indices {
            if let Some(Some(size)) = self.values.get(&entries[i]) {
                bytes += *size as u128;
            } else {
                unknown += 1;
            }
        }
        let mut text = format!("{} из {}", indices.len(), entries.len());
        if indices.len() > unknown {
            text += &format!("  •  {}", progress::size(bytes as f64));
        }
        if self.pending.is_some() {
            text += "  •  Проверяем…";
        } else if unknown > 0 {
            text += &format!("  •  Без размера: {unknown}");
        }
        text
    }
    pub fn controls(&mut self, ui: &mut Ui, entries: &[PathBuf], indices: &[usize]) {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.largest, "Сначала крупные");
            ui.weak(self.summary(entries, indices));
            if ui
                .add_enabled(self.pending.is_none(), Button::new("Обновить"))
                .on_hover_text("Проверить размеры файлов заново")
                .clicked()
            {
                self.values.clear();
                ui.ctx().request_repaint();
            }
        });
    }
}
#[test]
fn file_sizes() {
    let paths = ["small", "missing", "big", "same"].map(PathBuf::from);
    let mut sizes = Sizes {
        largest: true,
        ..Default::default()
    };
    for (path, n) in paths.iter().zip([Some(1024), None, Some(3072), Some(1024)]) {
        sizes.values.insert(path.clone(), n);
    }
    let mut indices = [0, 1, 2, 3];
    sizes.sort(&paths, &mut indices);
    assert_eq!(indices, [2, 0, 3, 1]);
    assert_eq!(sizes.summary(&paths, &[0, 2]), "2 из 4  •  4.0 КиБ");
    assert!(sizes.summary(&paths, &indices).contains("Без размера: 1"));
    assert!(local_size(Path::new(r"\\server\files\clip.mp4")).is_none());
    let file = std::env::temp_dir().join(format!("vido-size-{}.mp4", std::process::id()));
    fs::write(&file, [1; 123]).unwrap();
    assert_eq!(local_size(&file), Some(123));
    fs::remove_file(&file).unwrap();
    assert_eq!(local_size(&file), None);
}

#[test]
fn preserve_sort_during_download() {
    let mut sizes = Sizes {
        largest: true,
        ..Default::default()
    };
    let path = PathBuf::from("a.mp4");
    let (tx, rx) = mpsc::channel();
    sizes.pending = Some(rx);
    tx.send((path.clone(), Some(1))).unwrap();
    drop(tx);
    sizes.downloaded(path.clone(), Some(2048));
    sizes.update(std::slice::from_ref(&path), &Context::default());
    assert_eq!(sizes.label(&path), "2.0 КиБ");
    assert!(sizes.largest);
    sizes.update(&[], &Context::default());
    assert!(sizes.pending.is_none());
}
