#![cfg_attr(not(test), windows_subsystem = "windows")]
use eframe::egui::*;
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
};
const QUAL: [&str; 9] = [
    "Лучшее",
    "8K",
    "4K",
    "1440p",
    "1080p • до 60 fps",
    "720p",
    "480p",
    "144p",
    "MP3",
];
fn default_folder() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap())
        .join("Vido")
}
fn destination_file() -> PathBuf {
    settings().with_file_name("destination.json")
}
fn read_destination(file: &std::path::Path) -> PathBuf {
    fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<PathBuf>(&b).ok())
        .filter(|p| p.is_absolute())
        .unwrap_or_else(default_folder)
}
fn save_destination(file: &std::path::Path, dir: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(file, serde_json::to_vec(dir)?)
}
fn settings() -> PathBuf {
    dirs::data_local_dir()
        .unwrap()
        .join("Vido")
        .join("history.json")
}
fn command(path: PathBuf) -> Command {
    let mut c = Command::new(path);
    c.creation_flags(0x08000000);
    c
}
enum Event {
    Progress(String),
    Done(Result<PathBuf, String>),
}
fn download(url: String, q: usize, out: PathBuf, tx: &Sender<Event>) -> Result<PathBuf, String> {
    #[cfg(test)]
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-bin");
    #[cfg(not(test))]
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();

    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut c = command(dir.join("yt-dlp.exe"));
    c.current_dir(&out)
        .args([
            "--ignore-config",
            "--no-playlist",
            "--no-simulate",
            "--windows-filenames",
            "--trim-filenames",
            "145",
            "--newline",
            "--encoding",
            "utf-8",
            "--progress",
            "--progress-template",
            "download:PROG:%(progress._percent_str)s  %(progress._speed_str)s",
            "--print",
            "after_move:FILE:%(filepath)s",
            "--ffmpeg-location",
        ])
        .arg(&dir)
        .arg("--js-runtimes")
        .arg(format!("node:{}", dir.join("node.exe").display()))
        .args(["-N", "4"]);
    // Set one output template per quality so different sizes can coexist.
    let template = if q == 8 {
        "%(title).120s [%(id)s] - MP3.%(ext)s"
    } else {
        "%(title).120s [%(id)s] - %(height)sp.%(ext)s"
    };
    c.args(["-o", template]);
    if q == 8 {
        c.args([
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "-f",
            "ba/b",
        ]);
    } else {
        let h = [65535, 4320, 2160, 1440, 1080, 720, 480, 144][q];
        let f = format!("bv[height<={h}]+ba/b[height<={h}]/wv+ba/w");
        c.args([
            "-f",
            &f,
            "-S",
            "res,fps:60,vcodec:h264,acodec:m4a",
            "--merge-output-format",
            "mp4/mkv",
        ]);
    }
    let mut child = c
        .args(["--", &url])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let err = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        BufReader::new(err)
            .lines()
            .map_while(Result::ok)
            .last()
            .unwrap_or_default()
    });
    let mut file = None;
    for l in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        if let Some(p) = l.strip_prefix("FILE:") {
            file = Some(out.join(p))
        }
        if let Some(p) = l.strip_prefix("PROG:") {
            let _ = tx.send(Event::Progress(p.trim().to_owned()));
        }
    }
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    let msg = errors.join().unwrap_or_default();
    if ok {
        if let Some(path) = file.filter(|p| p.metadata().is_ok_and(|m| m.len() > 0)) {
            let audio = command(dir.join("ffmpeg.exe"))
                .args(["-v", "error", "-i"])
                .arg(&path)
                .args(["-map", "0:a:0", "-t", "1", "-f", "null", "-"])
                .status();
            if !audio.is_ok_and(|s| s.success()) {
                return Err("Файл сохранён, но не удалось подтвердить звук".into());
            }
            return Ok(path);
        }
    }
    Err(if msg.is_empty() {
        "Файл не найден".into()
    } else {
        msg.chars().take(155).collect()
    })
}
struct Vido {
    show_history: bool,
    show_themes: bool,
    updates: update::Updates,
    url: String,
    q: usize,
    theme: usize,
    history: Vec<PathBuf>,
    destination: PathBuf,
    queue: VecDeque<(String, usize, PathBuf)>,
    rx: Option<Receiver<Event>>,
    status: String,
    error: String,
}
impl Vido {
    fn persist(&self) {
        let p = settings();
        let _ = fs::create_dir_all(p.parent().unwrap());
        let _ = fs::write(
            p,
            serde_json::to_vec(&(&self.history, self.theme, self.q)).unwrap(),
        );
    }
    fn tick(&mut self, ctx: &Context) {
        if let Some(rx) = &self.rx {
            let events: Vec<_> = rx.try_iter().collect();
            for e in events {
                match e {
                    Event::Progress(s) => self.status = s,
                    Event::Done(r) => {
                        self.rx = None;
                        match r {
                            Ok(p) => {
                                self.status = "Готово • Файл сохранён".into();
                                self.history.retain(|x| x != &p);
                                self.history.insert(0, p);
                                self.history.truncate(80);
                                self.persist()
                            }
                            Err(e) => {
                                self.status = "Загрузка не удалась".into();
                                self.error = e
                            }
                        }
                    }
                }
            }
        }
        if self.rx.is_none() {
            if let Some((url, q, out)) = self.queue.pop_front() {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                self.status = format!("Получаем видео • {}", QUAL[q]);
                std::thread::spawn(move || {
                    let r = download(url, q, out, &tx);
                    let _ = tx.send(Event::Done(r));
                });
            }
        }
        if self.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

mod ui;
mod update;
fn main() -> eframe::Result {
    let (history, t, q): (Vec<PathBuf>, usize, usize) = fs::read(settings())
        .ok()
        .and_then(|s| serde_json::from_slice(&s).ok())
        .unwrap_or((vec![], 0, 4));
    let icon = IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 256,
        height: 256,
    };
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([910., 690.])
            .with_min_inner_size([620., 590.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Vido",
        opts,
        Box::new(move |cc| {
            cc.egui_ctx
                .set_pixels_per_point(cc.egui_ctx.pixels_per_point() * 1.05);
            ui::fonts(&cc.egui_ctx);
            Ok(Box::new(Vido {
                show_history: false,
                show_themes: false,
                updates: Default::default(),
                url: String::new(),
                q: q.min(8),
                theme: ui::theme_index(t),
                history,
                destination: read_destination(&destination_file()),
                queue: VecDeque::new(),
                rx: None,
                status: String::new(),
                error: String::new(),
            }))
        }),
    )
}

#[test]
#[ignore = "Downloads public videos with the packaged helpers"]
fn youtube_files() {
    let (tx, _rx) = mpsc::channel();
    let mut ok = 0;
    for id in ["YboUUyuEgIM", "LXb3EKWsInQ", "WhWc3b3KhnY"] {
        let result = download(format!("https://youtu.be/{id}"), 4, default_folder(), &tx);
        println!("{id}: {result:?}");
        if result.is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 3);
}

#[test]
fn folder_settings() {
    let dir = std::env::temp_dir().join(format!("vido-test-{}", std::process::id()));
    let file = dir.join("destination.json");
    assert_eq!(read_destination(&file), default_folder());
    let dest = dir.join("Мои видео 2026");
    save_destination(&file, &dest).unwrap();
    assert_eq!(read_destination(&file), dest);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
#[test]
#[ignore = "Downloads a public video to a custom directory"]
fn custom_download() {
    let (tx, _rx) = mpsc::channel();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/Мои видео 2026");
    let file = download("https://youtu.be/YboUUyuEgIM".into(), 4, out.clone(), &tx).unwrap();
    assert_eq!(file.parent(), Some(out.as_path()));
    println!(
        "Saved {} bytes to {}",
        file.metadata().unwrap().len(),
        file.display()
    );
}
