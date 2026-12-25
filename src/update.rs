use super::*;
use std::time::{Duration, Instant};
const VERSION: &str = env!("CARGO_PKG_VERSION");
fn cache() -> PathBuf {
    #[cfg(target_os = "linux")]
    return dirs::data_local_dir()
        .unwrap_or_else(|| settings().parent().unwrap().to_owned())
        .join("vido/linux-x64");
    #[cfg(windows)]
    settings().parent().unwrap().join("updates")
}
fn helper(mode: &str) -> Option<Command> {
    let dir = std::env::current_exe().ok()?.parent()?.to_owned();
    let mut c = command(dir.join(if cfg!(windows) { "node.exe" } else { "node" }));
    c.current_dir(dir)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env("VIDO_VERIFY_KEY", include_str!("release.pem"))
        .arg("-e")
        .arg(include_str!("update.cjs"))
        .arg(mode)
        .arg(VERSION)
        .arg(cache());
    Some(c)
}
#[derive(Default)]
pub struct Updates {
    pending: Option<Receiver<String>>,
    ready: Option<String>,
    checked: Option<Instant>,
    failed: bool,
    progress: Option<u8>,
    reopen: bool,
}
impl Updates {
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, color: Color32, idle: bool) {
        #[cfg(target_os = "linux")]
        if managed() {
            ui.put(
                rect,
                Hyperlink::from_label_and_url(
                    format!("v{VERSION} ↗"),
                    "https://github.com/canek565/vido/blob/main/linux/README.md",
                ),
            );
            return;
        }
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.pending {
            let latest = rx.try_iter().last();
            if let Some(msg) = latest {
                if let Ok(p) = msg.parse::<u8>() {
                    self.progress = Some(p);
                } else {
                    self.pending = None;
                    self.failed = msg.is_empty();
                    if msg.starts_with('v') {
                        self.ready = Some(msg);
                    }
                }
            }
        }
        let due = self
            .checked
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(4 * 3600));
        let text = if let Some(tag) = &self.ready {
            if idle {
                "Обновить сейчас".into()
            } else {
                format!("{tag} при выходе")
            }
        } else if self.pending.is_some() {
            self.progress
                .map_or("Проверка…".into(), |p| format!("Загрузка {p}%"))
        } else if self.failed {
            crate::tr("Повторить").into()
        } else {
            format!("v{VERSION}  ↻")
        };
        let tip = if self.ready.is_some() {
            "Новая версия проверена и установится после закрытия Vido"
        } else if self.failed {
            "Не удалось проверить обновление. Повторить"
        } else {
            "Проверить обновления на GitHub"
        };
        let response = ui
            .interact(rect, Id::new("updates"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tip);
        if self.ready.is_some() && idle && response.clicked() {
            self.reopen = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(13.),
            color,
        );
        if self.pending.is_none() && self.ready.is_none() && (due || response.clicked()) {
            self.progress = None;
            self.checked = Some(Instant::now());
            let (tx, rx) = mpsc::channel();
            self.pending = Some(rx);
            std::thread::spawn(move || {
                let mut result = String::new();
                if let Some(mut child) =
                    helper("check").and_then(|mut c| c.stdout(Stdio::piped()).spawn().ok())
                {
                    for msg in BufReader::new(child.stdout.take().unwrap())
                        .lines()
                        .map_while(Result::ok)
                    {
                        if msg.parse::<u8>().is_ok() {
                            let _ = tx.send(msg);
                            ctx.request_repaint();
                        } else {
                            result = msg;
                        }
                    }
                    if !child.wait().is_ok_and(|s| s.success()) {
                        result.clear();
                    }
                }
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
        ui.ctx()
            .request_repaint_after(Duration::from_secs(4 * 3600));
    }
    pub fn install(&self, _inbox: &mut Option<browser::Inbox>) {
        let Some(tag) = &self.ready else { return };
        if !helper("verify").is_some_and(|mut c| c.arg(tag).status().is_ok_and(|s| s.success())) {
            return;
        }
        #[cfg(target_os = "linux")]
        if self.reopen {
            drop(_inbox.take());
            let _ = command(cache().join(tag).join("vido")).spawn();
        }
        #[cfg(windows)]
        self.install_windows(tag);
    }
    #[cfg(windows)]
    fn install_windows(&self, tag: &str) {
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(PathBuf::from))
        else {
            return;
        };
        let _ = command(cache().join(format!("{tag}.exe")))
            .args([
                "/VERYSILENT",
                "/NORESTART",
                "/SUPPRESSMSGBOXES",
                "/NOCLOSEAPPLICATIONS",
                "/SP-",
            ])
            .arg(if self.reopen {
                "/VIDOREOPEN=1"
            } else {
                "/VIDOREOPEN=0"
            })
            .arg(format!("/DIR={}", dir.display()))
            .spawn();
    }
}

#[cfg(target_os = "linux")]
fn version(tag: &str) -> Option<[u32; 3]> {
    tag.strip_prefix('v')?
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .ok()?
        .try_into()
        .ok()
}

#[cfg(target_os = "linux")]
fn managed() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
        || std::env::current_exe().is_ok_and(|p| p.with_file_name("managed").exists())
}

#[cfg(target_os = "linux")]
pub fn launch_updated() {
    if managed() {
        return;
    }
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let Ok(tag) = fs::read_to_string(cache().join("current")) else {
        return;
    };
    if version(&tag) > version(concat!("v", env!("CARGO_PKG_VERSION"))) {
        let _ = Command::new(cache().join(tag).join("vido"))
            .args(std::env::args_os().skip(1))
            .exec();
    }
}

#[test]
#[cfg(target_os = "linux")]
fn linux_versions() {
    assert!(version("v1.12.0") > version("v1.9.9"));
    assert!(version("v1.12.0/../../tmp").is_none());
    assert!(version("v1.2").is_none());
}
