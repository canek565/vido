use super::*;
use std::path::Path;

const PRESETS: &[u32] = &[0, 128, 256, 512, 1024, 2048, 4096, 8192, 16384, 32768];

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Rate(u32);

impl Rate {
    pub fn load(file: &Path) -> Self {
        Self(
            fs::read_to_string(file)
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .filter(|k| PRESETS.contains(k))
                .unwrap_or_default(),
        )
    }
    fn save(self, file: &Path) -> std::io::Result<()> {
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, self.0.to_string())
    }
    pub fn label(self) -> String {
        match self.0 {
            0 => crate::tr("Без ограничения").into(),
            n if n < 1024 => format!("{n} КиБ/с"),
            n => format!("{} МиБ/с", n / 1024),
        }
    }
    pub fn apply(self, c: &mut Command) {
        // Concurrent fragments can each use the full yt-dlp rate.
        if self.0 == 0 {
            c.args(["-N", "4"]);
        } else {
            c.args(["-N", "1", "--limit-rate"])
                .arg((self.0 * 1024).to_string());
        }
    }
}

impl Vido {
    pub fn speed_settings(&mut self, ui: &mut Ui) {
        let previous = self.jobs.rate;
        ui.horizontal(|ui| {
            ui.strong(crate::tr("Скорость загрузки"));
            ComboBox::from_id_salt("speed-limit")
                .width(176.)
                .selected_text(previous.label())
                .show_ui(ui, |ui| {
                    for &n in PRESETS {
                        ui.selectable_value(&mut self.jobs.rate, Rate(n), Rate(n).label());
                    }
                });
        });
        if previous != self.jobs.rate {
            if let Err(e) = self.jobs.rate.save(&settings().with_file_name("rate.txt")) {
                self.error = format!("Не удалось запомнить скорость. {e}");
            }
        }
        if self.jobs.active.is_some() && self.jobs.active_rate != self.jobs.rate {
            ui.weak("Для текущего файла нажмите «Пауза», затем «Продолжить».");
        } else {
            ui.weak(crate::tr(
                "Применяется при запуске или возобновлении загрузки.",
            ));
        }
    }
}

#[test]
fn rate_settings() {
    let file = std::env::temp_dir().join(format!("vido-rate-{}.txt", std::process::id()));
    Rate(2048).save(&file).unwrap();
    let rate = Rate::load(&file);
    assert_eq!(rate.label(), "2 МиБ/с");
    let mut c = Command::new("test");
    rate.apply(&mut c);
    assert_eq!(
        c.get_args().collect::<Vec<_>>(),
        ["-N", "1", "--limit-rate", "2097152"]
    );
    fs::write(&file, "-5").unwrap();
    let mut c = Command::new("test");
    Rate::load(&file).apply(&mut c);
    assert_eq!(c.get_args().collect::<Vec<_>>(), ["-N", "4"]);
    fs::remove_file(file).unwrap();
}

#[test]
#[ignore = "Requires packaged helpers and local HTTP video fixture"]
fn fixture_limit() {
    let dir = helpers()
        .parent()
        .unwrap()
        .join(format!("limited-{}", std::process::id()));
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        download_control(
            std::env::var("VIDO_FIXTURE").unwrap(),
            4,
            dir,
            &tx,
            Signal::default(),
            Rate(128),
            Default::default(),
        )
    });
    let mut start = None;
    let mut elapsed = None;
    for e in rx {
        if let Event::Progress(p) = e {
            let first = start.get_or_insert_with(std::time::Instant::now);
            if p.fraction == Some(1.) {
                elapsed = Some(first.elapsed());
            }
        }
    }
    let bytes = worker.join().unwrap().unwrap().metadata().unwrap().len();
    let seconds = elapsed.unwrap().as_secs_f64();
    println!("{bytes} bytes in {seconds:.2}s");
    assert!(seconds >= bytes as f64 / (128. * 1024.) * 0.8);
}
