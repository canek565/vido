use super::*;
use std::path::Path;

pub fn tool(dir: &Path, name: &str) -> PathBuf {
    let bundled = dir.join(name);
    if bundled.is_file() {
        return bundled;
    }
    std::env::var_os("PATH")
        .and_then(|p| {
            std::env::split_paths(&p)
                .filter(|d| d.is_absolute())
                .map(|d| d.join(name))
                .find(|p| p.is_file())
        })
        .unwrap_or_else(|| PathBuf::from("/usr/bin").join(name))
}

pub mod browser {
    use super::*;
    use std::os::unix::{fs::DirBuilderExt, io::AsRawFd, net::UnixDatagram};
    pub struct Inbox {
        sock: UnixDatagram,
        _lock: fs::File,
    }
    pub fn start() -> Option<(Option<Inbox>, String)> {
        let arg = std::env::args()
            .nth(1)
            .and_then(|s| crate::browser::link(&s))
            .unwrap_or_default();
        let dir = dirs::runtime_dir()
            .unwrap_or_else(|| settings().parent().unwrap().to_owned())
            .join("vido-ipc");
        let path = dir.join("inbox");
        let setup = || -> std::io::Result<Option<Inbox>> {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)?;
            let lock = fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(dir.join("lock"))?;
            // Hold the lock for the lifetime of the listening socket, including after a crash recovery.
            if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
                let socket = UnixDatagram::unbound()?;
                socket.set_write_timeout(Some(std::time::Duration::from_secs(1)))?;
                socket.send_to(arg.as_bytes(), &path)?;
                return Ok(None);
            }
            if path.exists() {
                fs::remove_file(&path)?;
            }
            let sock = UnixDatagram::bind(&path)?;
            sock.set_nonblocking(true)?;
            Ok(Some(Inbox { sock, _lock: lock }))
        };
        match setup() {
            Ok(None) => None,
            Ok(Some(i)) => Some((Some(i), arg)),
            Err(e) => {
                eprintln!("Vido IPC: {e}");
                Some((None, arg))
            }
        }
    }
    pub fn poll(
        inbox: &mut Option<Inbox>,
        ctx: &Context,
        jobs: &mut Manager,
        _: &mut String,
    ) -> bool {
        let Some(i) = inbox else { return false };
        ctx.request_repaint_after(std::time::Duration::from_millis(450));
        let mut b = [0; 8192];
        let Ok(n) = i.sock.recv(&mut b) else {
            return false;
        };
        if jobs.closing || jobs.confirm_exit {
            return false;
        }
        if let Ok(s) = std::str::from_utf8(&b[..n]) {
            if queue::valid(s) {
                if !jobs.draft.lines().any(|line| line.trim() == s) {
                    jobs.append_links(s);
                }
                jobs.list = true;
            }
        }
        restore(ctx);
        true
    }
}
fn restore(ctx: &Context) {
    for c in [
        ViewportCommand::Visible(true),
        ViewportCommand::Minimized(false),
        ViewportCommand::Focus,
    ] {
        ctx.send_viewport_cmd(c);
    }
    ctx.request_repaint();
}
pub mod desktop {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    struct Tray(Context, Sender<()>);
    impl Tray {
        fn show(&self) {
            let _ = self.1.send(());
            restore(&self.0);
        }
    }
    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "vido".into()
        }
        fn title(&self) -> String {
            "Vido".into()
        }
        fn icon_name(&self) -> String {
            "vido".into()
        }
        fn activate(&mut self, _: i32, _: i32) {
            self.show();
        }
        fn watcher_offline(&self, _: ksni::OfflineReason) -> bool {
            self.show();
            false
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            vec![ksni::menu::StandardItem {
                label: tr("Открыть").into(),
                activate: Box::new(|t: &mut Self| t.show()),
                ..Default::default()
            }
            .into()]
        }
    }
    #[derive(Default)]
    pub struct Desktop {
        pub feedback: String,
        handle: Option<Handle<Tray>>,
        wake: Option<Receiver<()>>,
        attempted: bool,
        pending: Option<Receiver<Result<Handle<Tray>, String>>>,
        message: Option<Receiver<bool>>,
    }
    impl Desktop {
        pub fn notify(&mut self, ctx: &Context, test: bool) {
            let body = if test {
                tr("Проверка уведомлений Vido")
            } else {
                tr("Загрузка завершена")
            };
            let (tx, rx) = mpsc::channel();
            self.message = Some(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(
                    Command::new("notify-send")
                        .args(["-a", "Vido", "-i", "vido", "Vido", body])
                        .status()
                        .is_ok_and(|s| s.success()),
                );
                ctx.request_repaint();
            });
        }
        pub fn hide(&mut self, ctx: &Context) {
            if self.pending.is_some() || self.handle.is_some() {
                return;
            }
            self.attempted = true;
            let (tx, rx) = mpsc::channel();
            self.wake = Some(rx);
            let (done, wait) = mpsc::channel();
            self.pending = Some(wait);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = done.send(Tray(ctx.clone(), tx).spawn().map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
        }
        pub fn poll(&mut self, ctx: &Context, enabled: bool, incoming: bool) {
            if let Some(Ok(ok)) = self.message.as_ref().map(|r| r.try_recv()) {
                self.feedback = if ok {
                    "Уведомление отправлено".into()
                } else {
                    tr("Уведомления недоступны").into()
                };
                self.message = None;
            }
            let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
            if !minimized {
                self.attempted = false;
            }
            if incoming || self.wake.as_ref().is_some_and(|r| r.try_recv().is_ok()) {
                self.pending = None;
                self.wake = None;
                self.attempted = true;
                if let Some(h) = self.handle.take() {
                    h.shutdown();
                }
                restore(ctx);
                return;
            }
            if enabled && minimized && !self.attempted {
                self.hide(ctx);
            }
            if let Some(Ok(result)) = self.pending.as_ref().map(|r| r.try_recv()) {
                self.pending = None;
                match result {
                    Ok(handle) => {
                        self.handle = Some(handle);
                        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    }
                    Err(_) => {
                        self.feedback = tr("Трей недоступен").into();
                        self.wake = None;
                    }
                }
            }
        }
    }
}
