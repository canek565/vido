#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
use eframe::egui::*;
use std::{
    collections::VecDeque,
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
};
mod lang;
use lang::tr;
mod browser;
#[cfg(target_os = "linux")]
use std::os::unix::process::CommandExt;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::desktop;
#[cfg(windows)]
mod desktop;
mod parallel;
mod studio;
const QUAL: [&str; 10] = [
    "Лучшее",
    "8K",
    "4K",
    "1440p",
    "1080p • до 60 fps",
    "720p",
    "480p",
    "144p",
    "MP3",
    "WAV",
];
fn default_folder() -> PathBuf {
    dirs::download_dir()
        .unwrap_or_else(|| dirs::home_dir().unwrap())
        .join("Vido")
}
fn destination_file() -> PathBuf {
    settings().with_file_name("destination.json")
}
const MP3: usize = 8;
struct Folders {
    main: PathBuf,
    music: Option<PathBuf>,
}
impl Folders {
    fn load(file: &std::path::Path) -> Self {
        Self {
            main: read_destination(file),
            music: read_folder(&file.with_file_name("mp3.json")),
        }
    }
    fn for_quality(&self, q: usize) -> &PathBuf {
        if q >= MP3 {
            self.music.as_ref().unwrap_or(&self.main)
        } else {
            &self.main
        }
    }
    fn set(&mut self, file: &std::path::Path, music: bool, path: PathBuf) -> std::io::Result<()> {
        if music {
            save_destination(&file.with_file_name("mp3.json"), &path)?;
            self.music = Some(path);
        } else {
            save_destination(file, &path)?;
            self.main = path;
        }
        Ok(())
    }
    fn reset_music(&mut self, file: &std::path::Path) -> std::io::Result<()> {
        match fs::remove_file(file.with_file_name("mp3.json")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => self.music = None,
        }
        Ok(())
    }
}
fn read_destination(file: &std::path::Path) -> PathBuf {
    read_folder(file).unwrap_or_else(default_folder)
}
fn read_folder(file: &std::path::Path) -> Option<PathBuf> {
    fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<PathBuf>(&b).ok())
        .filter(|p| p.is_absolute())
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
fn ffmpeg_location(dir: &std::path::Path) -> PathBuf {
    #[cfg(windows)]
    {
        dir.to_path_buf()
    }
    #[cfg(target_os = "linux")]
    {
        linux::tool(dir, "ffmpeg")
    }
}
fn tool(dir: &std::path::Path, name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        dir.join(format!("{name}.exe"))
    }
    #[cfg(target_os = "linux")]
    {
        linux::tool(dir, name)
    }
}
fn open_player(file: Option<&std::path::Path>) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut c = command(helpers().join("VidoPlayer.exe"));
    #[cfg(target_os = "linux")]
    let mut c = command("mpv".into());
    #[cfg(target_os = "linux")]
    let chosen = if file.is_none() {
        rfd::FileDialog::new().pick_file()
    } else {
        None
    };
    #[cfg(target_os = "linux")]
    let file = file.or(chosen.as_deref());
    #[cfg(target_os = "linux")]
    if file.is_none() {
        return Ok(());
    }
    if let Some(p) = file {
        c.arg(p);
    }
    let mut child = c.spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
fn command(path: PathBuf) -> Command {
    let mut c = Command::new(path);
    #[cfg(target_os = "linux")]
    c.process_group(0);
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    c
}
mod exit;
mod export;
mod import;
mod jobs;
mod speed;
use speed::Rate;
mod progress;
mod queue;
use jobs::*;
use std::sync::atomic::Ordering;
enum Event {
    Title(String),
    Stopped(bool),
    Progress(progress::Progress),
    Stage(String),
    Done(Result<PathBuf, String>, Option<u64>),
}
#[cfg(test)]
fn download(url: String, q: usize, out: PathBuf, tx: &Sender<Event>) -> Result<PathBuf, String> {
    download_control(
        url,
        q,
        out,
        tx,
        Signal::default(),
        Rate::default(),
        Default::default(),
    )
}
fn download_control(
    url: String,
    q: usize,
    out: PathBuf,
    tx: &Sender<Event>,
    signal: Signal,
    rate: Rate,
    options: studio::Options,
) -> Result<PathBuf, String> {
    let dir = helpers();
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let mut c = command(tool(&dir, "yt-dlp"));
    c.current_dir(&out)
        .args([
            "--ignore-config",
            "--no-playlist",
            "--no-simulate",
            #[cfg(windows)]
            "--windows-filenames",
            "--trim-filenames",
            "145",
            "--newline",
            "--encoding",
            "utf-8",
            "--progress",
            "--continue",
            "--print",
            "before_dl:TITLE:%(title)s",
            "--progress-template",
            progress::TEMPLATE,
            "--print",
            "post_process:PROCESS:%(id)s",
            "--print",
            "after_move:FILE:%(filepath)s",
            "--ffmpeg-location",
        ])
        .arg(ffmpeg_location(&dir))
        .arg("--js-runtimes")
        .arg(format!("node:{}", tool(&dir, "node").display()));
    rate.apply(&mut c);
    // Set one output template per quality so different sizes can coexist.
    let template = if q > MP3 {
        "%(title).120s [%(id)s] - WAV.%(ext)s"
    } else if q >= MP3 {
        "%(title).120s [%(id)s] - MP3.%(ext)s"
    } else {
        "%(title).120s [%(id)s] - %(height&{}p|Video)s.%(ext)s"
    };
    options.apply(&mut c, q, template)?;
    if q >= MP3 {
        c.args([
            "-x",
            "--audio-format",
            if q == MP3 { "mp3" } else { "wav" },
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
            if options.webm() {
                "res,fps:60,vcodec:vp9,acodec:opus"
            } else {
                "res,fps:60,vcodec:h264,acodec:m4a"
            },
            "--merge-output-format",
            if options.webm() {
                "webm/mkv"
            } else {
                "mp4/mkv"
            },
        ]);
    }
    #[cfg(test)]
    c.arg("--verbose");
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
            .inspect(|line| {
                #[cfg(test)]
                if !line.contains("http") {
                    println!("{line}");
                }
                #[cfg(not(test))]
                let _ = line;
            })
            .last()
            .unwrap_or_default()
    });
    let stdout = child.stdout.take().unwrap();
    let events = tx.clone();
    let reader = std::thread::spawn(move || {
        let mut file = None;
        for l in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(p) = l.strip_prefix("FILE:") {
                file = Some(out.join(p))
            }
            if let Some(p) = l.strip_prefix("TITLE:") {
                let _ = events.send(Event::Title(p.to_owned()));
            }
            if let Some(p) = l.strip_prefix("PROG:") {
                if let Some(info) = progress::parse(p) {
                    let _ = events.send(Event::Progress(info));
                }
            }
            if l.starts_with("PROCESS:") {
                let _ = events.send(Event::Stage(
                    if q >= MP3 {
                        crate::tr("Готовим аудио")
                    } else {
                        "Обрабатываем видео"
                    }
                    .into(),
                ));
            }
        }

        file
    });
    let mut stopped = false;
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if signal.load(Ordering::Relaxed) > 0 && stop(&mut child) {
            stopped = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let file = reader.join().map_err(|_| "Ошибка чтения")?;
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    let msg = errors.join().unwrap_or_default();
    if stopped {
        return Err("stopped".into());
    }
    if ok {
        if let Some(path) = file.filter(|p| p.metadata().is_ok_and(|m| m.len() > 0)) {
            let _ = tx.send(Event::Stage(crate::tr("Проверяем звук…").into()));
            let audio = command(tool(&dir, "ffmpeg"))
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
    inbox: Option<browser::Inbox>,
    covers: studio::Covers,
    studio: studio::Studio,
    jobs: Manager,
    show_history: bool,
    library: library::Library,
    recent: Option<library::Recent>,
    show_themes: bool,
    updates: update::Updates,
    url: String,
    q: usize,
    theme: usize,
    history: Vec<PathBuf>,
    folders: Folders,
    queue: VecDeque<Job>,
    rx: Option<Receiver<Event>>,
    status: String,
    error: String,
}
impl Vido {
    fn persist(&mut self) {
        self.library.saved = Default::default();
        let p = settings();
        let data = serde_json::to_vec(&(
            &self.history,
            self.theme,
            self.q,
            &self.library.favorites,
            &self.library.dates,
            &self.library.sources,
        ));
        let temp = p.with_extension(format!("{}.tmp", std::process::id()));
        let result = fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| fs::write(&temp, data?))
            .and_then(|_| fs::rename(&temp, &p));
        if let Err(e) = result {
            self.error = format!("Не удалось сохранить историю. {e}");
        }
    }

    fn finish_task(
        &mut self,
        r: Result<PathBuf, String>,
        bytes: Option<u64>,
        private: bool,
        source: Option<String>,
    ) {
        match r {
            Ok(_) if private => {
                self.status = crate::tr("Готово • Файл сохранён без записи в историю").into();
                self.recent = None;
            }
            Ok(p) => {
                self.studio.notify();
                self.status = crate::tr("Готово • Файл сохранён").into();
                self.history.retain(|x| x != &p);
                self.recent = Some(library::Recent::new(p.clone(), bytes));
                self.library.sizes.downloaded(p.clone(), bytes);
                self.library.dates.insert(p.clone(), dates::stamp());
                self.library.sources.remove(&p);
                if let Some(link) = source {
                    self.library.sources.insert(p.clone(), link);
                }
                self.history.insert(0, p);
                self.library.trim(&mut self.history);
                self.persist()
            }
            Err(e) => {
                self.status = crate::tr("Загрузка не удалась").into();
                self.error = e
            }
        }
    }
    fn tick(&mut self, ctx: &Context) {
        self.parallel_tick(ctx);
        if let Some(rx) = &self.rx {
            let events: Vec<_> = rx.try_iter().collect();
            for e in events {
                match e {
                    Event::Title(s) => self.jobs.title = s,
                    Event::Stopped(pause) => {
                        self.jobs.fraction = None;
                        self.rx = None;
                        if pause {
                            self.jobs.paused = self.jobs.active.take();
                            self.status = crate::tr("Загрузка приостановлена").into();
                        } else {
                            self.jobs.active = None;
                            self.jobs.title.clear();
                            self.status = crate::tr("Загрузка отменена").into();
                            self.save_queue();
                        }
                    }
                    Event::Progress(s) => {
                        self.jobs.fraction = s.fraction;
                        self.status = s.label;
                    }
                    Event::Stage(s) => {
                        self.jobs.fraction = None;
                        self.status = s;
                    }
                    Event::Done(r, bytes) => {
                        let private = self.jobs.active.as_ref().is_some_and(|job| job.3);
                        let mut source = None;
                        if let Some(job) = self.jobs.active.take() {
                            if r.is_ok() && !private {
                                source = sources::clean(&job.0);
                            }
                            if let Err(reason) = &r {
                                self.jobs.failed.push((
                                    job,
                                    self.jobs.title.clone(),
                                    reason.clone(),
                                ));
                            }
                            self.jobs.title.clear();
                        }
                        self.jobs.fraction = None;
                        self.rx = None;
                        self.save_queue();
                        self.finish_task(r, bytes, private, source);
                    }
                }
            }
        }
        if self.rx.is_none()
            && self.jobs.workers.len() < self.studio.parallel
            && !self
                .jobs
                .collides(self.jobs.paused.as_ref().or(self.queue.front()))
        {
            if let Some((url, q, out, private)) = self.jobs.next_job(&mut self.queue) {
                let (tx, rx) = mpsc::channel();
                self.rx = Some(rx);
                self.jobs.active = Some((url.clone(), q, out.clone(), private));
                self.jobs.signal = Signal::default();
                let signal = self.jobs.signal.clone();
                let rate = self.jobs.rate;
                self.jobs.active_rate = rate;
                self.jobs.title = url.clone();
                self.error.clear();
                let options = self.studio.options.clone();
                self.status = format!("{} • {}", crate::tr("Получаем видео"), crate::tr(QUAL[q]));
                std::thread::spawn(move || {
                    let r = download_control(url, q, out, &tx, signal.clone(), rate, options);
                    if r.as_ref().err().is_some_and(|e| e == "stopped") {
                        let _ = tx.send(Event::Stopped(signal.load(Ordering::Relaxed) == 1));
                        return;
                    }
                    let bytes = r
                        .as_ref()
                        .ok()
                        .and_then(|p| p.metadata().ok())
                        .map(|m| m.len());
                    let _ = tx.send(Event::Done(r, bytes));
                });
            }
        }
        if self.rx.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
}

mod dates;
mod library;
mod picks;
mod sizes;
mod sources;
mod ui;
mod update;
type SavedHistory = (
    Vec<PathBuf>,
    usize,
    usize,
    std::collections::HashSet<PathBuf>,
    dates::Dates,
    sources::Sources,
);
fn read_history(bytes: &[u8]) -> Option<SavedHistory> {
    type Previous = (
        Vec<PathBuf>,
        usize,
        usize,
        std::collections::HashSet<PathBuf>,
        dates::Dates,
    );
    if let Ok(mut saved) = serde_json::from_slice::<SavedHistory>(bytes).or_else(|_| {
        serde_json::from_slice::<Previous>(bytes)
            .map(|(p, t, q, f, d)| (p, t, q, f, d, Default::default()))
    }) {
        saved
            .5
            .retain(|p, link| saved.0.contains(p) && sources::clean(link).as_ref() == Some(link));
        saved.4.retain(|p, _| saved.0.contains(p));
        saved.3.retain(|path| saved.0.contains(path));
        return Some(saved);
    }
    let (paths, t, q, mut stars): (
        Vec<PathBuf>,
        usize,
        usize,
        std::collections::HashSet<PathBuf>,
    ) = serde_json::from_slice(bytes)
        .or_else(|_| {
            serde_json::from_slice::<(Vec<PathBuf>, usize, usize)>(bytes)
                .map(|(p, t, q)| (p, t, q, Default::default()))
        })
        .ok()?;
    stars.retain(|p| paths.contains(p));
    Some((paths, t, q, stars, Default::default(), Default::default()))
}
fn main() -> eframe::Result {
    #[cfg(target_os = "linux")]
    update::launch_updated();
    lang::load();
    let Some((inbox, initial)) = browser::start() else {
        return Ok(());
    };
    let (history, t, q, favorites, dates, sources) = fs::read(settings())
        .ok()
        .and_then(|b| read_history(&b))
        .unwrap_or((
            vec![],
            0,
            4,
            Default::default(),
            Default::default(),
            Default::default(),
        ));
    let mut library = library::Library::default();
    library.favorites = favorites;
    library.dates = dates;
    library.sources = sources;
    let icon = IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 256,
        height: 256,
    };
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_drag_and_drop(true)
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
            let mut app = Vido {
                studio: studio::Studio::load(),
                jobs: Manager::configured(),
                show_history: false,
                library,
                recent: None,
                show_themes: false,
                updates: Default::default(),
                inbox,
                covers: Default::default(),
                url: String::new(),
                q: q.min(QUAL.len() - 1),
                theme: ui::theme_index(t),
                history,
                folders: Folders::load(&destination_file()),
                queue: VecDeque::new(),
                rx: None,
                status: String::new(),
                error: String::new(),
            };
            if !initial.is_empty() {
                app.jobs.append_links(&initial);
                app.jobs.list = true;
            }
            app.restore_queue();
            Ok(Box::new(app))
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

#[test]
#[ignore = "Requires packaged helpers and a local HTTP media fixture"]
fn fixture_progress() {
    let (tx, rx) = mpsc::channel();
    let out = helpers()
        .parent()
        .unwrap()
        .join(format!("fixture-{}", std::process::id()));
    let file = download(std::env::var("VIDO_FIXTURE").unwrap(), 4, out, &tx).unwrap();
    let mut complete = false;
    let mut stages = vec![];
    for e in rx.try_iter() {
        match e {
            Event::Progress(p) => {
                println!("{}", p.label);
                complete |= p.fraction == Some(1.);
            }
            Event::Stage(s) => stages.push(s),
            _ => {}
        }
    }
    assert!(file.is_file() && complete);
    assert_eq!(stages, ["Обрабатываем видео", crate::tr("Проверяем звук…")]);
}

#[test]
fn separate_music_folder() {
    let dir = std::env::temp_dir().join(format!("vido-music-{}", std::process::id()));
    let file = dir.join("destination.json");
    let videos = dir.join("Видео");
    let music = dir.join("Музыка");
    save_destination(&file, &videos).unwrap();
    let mut folders = Folders::load(&file);
    assert_eq!(folders.for_quality(MP3), &videos);
    folders.set(&file, true, music.clone()).unwrap();
    let mut folders = Folders::load(&file);
    let queued = folders.for_quality(MP3).clone();
    assert_eq!(queued, music);
    for q in 0..MP3 {
        assert_eq!(folders.for_quality(q), &videos);
    }
    folders.set(&file, false, dir.clone()).unwrap();
    assert_eq!(folders.for_quality(MP3), &music);
    folders.reset_music(&file).unwrap();
    assert_eq!(Folders::load(&file).for_quality(MP3), &dir);
    assert_eq!(queued, music);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
#[ignore = "Requires packaged helpers and a local HTTP media fixture"]
fn fixture_music() {
    let root = helpers()
        .parent()
        .unwrap()
        .join(format!("media-{}", std::process::id()));
    let folders = Folders {
        main: root.join("Видео"),
        music: Some(root.join("Моя музыка")),
    };
    let url = std::env::var("VIDO_FIXTURE").unwrap();
    let (tx, _rx) = mpsc::channel();
    for (q, name, ext) in [(4, "Видео", "mp4"), (MP3, "Моя музыка", "mp3")] {
        let saved = download(url.clone(), q, folders.for_quality(q).clone(), &tx).unwrap();
        assert_eq!(saved.parent().unwrap(), root.join(name));
        assert_eq!(saved.extension().unwrap(), ext);
        assert!(saved.metadata().unwrap().len() > 0);
    }
}
