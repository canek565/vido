use super::*;

#[derive(Default)]
pub struct SavedMatch {
    input: String,
    pending: Option<Receiver<Option<(PathBuf, u64)>>>,
    pub card: Option<Recent>,
}

fn candidates(link: &str, history: &[PathBuf], sources: &sources::Sources) -> Vec<PathBuf> {
    let Some(key) = sources::clean(link) else {
        return Vec::new();
    };
    history
        .iter()
        .filter(|p| sources.get(*p) == Some(&key))
        .cloned()
        .collect()
}

fn existing(paths: Vec<PathBuf>) -> Option<(PathBuf, u64)> {
    paths.into_iter().find_map(|p| {
        let bytes = sizes::local_size(&p)?;
        if bytes == 0 || check_file(&p, true).is_err() {
            return None;
        }
        Some((p, bytes))
    })
}

impl SavedMatch {
    pub fn observe(
        &mut self,
        ctx: &Context,
        link: &str,
        private: bool,
        history: &[PathBuf],
        sources: &sources::Sources,
    ) {
        let input = if private { "" } else { link.trim() };
        if self.input != input {
            *self = Self::default();
            if input.is_empty() || input.len() > 4096 {
                return;
            }
            self.input = input.to_owned();
            let paths = candidates(input, history, sources);
            if paths.is_empty() {
                return;
            }
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(existing(paths));
                ctx.request_repaint();
            });
        }
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(v) => v,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => None,
            };
            self.pending = None;
            self.card = result.map(|(path, bytes)| {
                let mut card = Recent::new(path, Some(bytes));
                card.caption =
                    format!("{}  •  {}", tr("Уже скачано"), progress::size(bytes as f64));
                card
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const URL: &str = "https://youtu.be/LXb3EKWsInQ";
    #[test]
    fn normalized_links() {
        for (link, alias) in [
            (URL, "https://www.youtube.com/shorts/LXb3EKWsInQ?si=test"),
            (
                "https://www.instagram.com/reel/ABC/",
                "https://instagram.com/reel/ABC/?utm_source=demo",
            ),
            (
                "https://www.tiktok.com/@demo/video/123",
                "https://m.tiktok.com/@demo/video/123?lang=en",
            ),
        ] {
            let files = [PathBuf::from("clip.mp4"), PathBuf::from("other.mp4")];
            let sources =
                sources::Sources::from([(files[0].clone(), sources::clean(link).unwrap())]);
            assert_eq!(candidates(alias, &files, &sources), files[..1]);
            assert!(candidates("https://youtu.be/abcdefghijk", &files, &sources).is_empty());
        }
    }
    #[test]
    fn fallback_to_existing_media() {
        let dir = std::env::temp_dir().join(format!("vido-check-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let good = dir.join("older.mp4");
        let empty = dir.join("empty.mp4");
        let bad = dir.join("other.exe");
        for (p, data) in [(&good, "video"), (&empty, ""), (&bad, "other")] {
            fs::write(p, data).unwrap();
        }
        let paths = vec![
            dir.join("deleted.mp4"),
            empty.clone(),
            bad.clone(),
            good.clone(),
        ];
        assert_eq!(existing(paths), Some((good.clone(), 5)));
        for p in [good, empty, bad] {
            fs::remove_file(p).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn private_mode_drops_pending_result() {
        let mut state = SavedMatch::default();
        let (tx, rx) = mpsc::channel();
        state.input = URL.into();
        state.pending = Some(rx);
        tx.send(Some(("clip.mp4".into(), 5))).unwrap();
        state.observe(&Context::default(), URL, true, &[], &Default::default());
        assert!(state.card.is_none() && state.pending.is_none() && state.input.is_empty());
    }
}
