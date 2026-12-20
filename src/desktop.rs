use super::*;
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::{Shell::*, WindowsAndMessaging::*};
// Shell events can arrive synchronously inside the message pump. Repost them
// so the worker handles both sent and posted messages in one place.
unsafe extern "system" fn callback(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == CALLBACK {
        PostMessageW(hwnd, CALLBACK + 1, w, l);
        return 0;
    }
    DefSubclassProc(hwnd, msg, w, l)
}
const CALLBACK: u32 = WM_APP + 75;
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Ready,
    Shown,
    Restore,
    Failed,
    Closed,
}
#[derive(Default)]
pub struct Desktop {
    tray: Option<Receiver<State>>,
    notice: Option<Receiver<State>>,
    retry: bool,
    pub feedback: String,
    hidden: bool,
}
fn wide(buf: &mut [u16], s: &str) {
    for (dest, c) in buf.iter_mut().zip(s.encode_utf16()) {
        *dest = c
    }
}
fn spawn(ctx: &Context, notice: Option<&'static str>) -> Receiver<State> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let report = |state| {
            if state == State::Restore || (notice.is_none() && state == State::Failed) {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            }
            let ok = tx.send(state).is_ok();
            ctx.request_repaint();
            ok
        };
        // The message window, its icon and all calls to the shell belong to this thread.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                windows_sys::w!("Vido"),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            if hwnd.is_null() {
                report(State::Failed);
                return;
            }
            if SetWindowSubclass(hwnd, Some(callback), 1, 0) == 0 {
                DestroyWindow(hwnd);
                report(State::Failed);
                return;
            }
            let path = std::env::current_exe()
                .unwrap_or_default()
                .to_string_lossy()
                .encode_utf16()
                .chain([0])
                .collect::<Vec<_>>();
            let icon = ExtractIconW(null_mut(), path.as_ptr(), 0);
            let own = icon as usize > 1;
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = hwnd;
            data.uID = 1;
            data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            data.hIcon = if own {
                icon
            } else {
                LoadIconW(null_mut(), IDI_APPLICATION)
            };
            data.uCallbackMessage = CALLBACK;
            wide(&mut data.szTip, "Vido");
            let added = Shell_NotifyIconW(NIM_ADD, &data) != 0;
            if added {
                report(State::Ready);
                if let Some(body) = notice {
                    data.uFlags = NIF_INFO;
                    wide(&mut data.szInfoTitle, "Vido");
                    wide(&mut data.szInfo, body);
                    data.dwInfoFlags = NIIF_INFO;
                    if Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
                        report(State::Failed);
                    }
                }
                let start = Instant::now();
                let mut ping = start;
                let mut msg: MSG = zeroed();
                'run: loop {
                    while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                        if msg.message == CALLBACK + 1 {
                            match msg.lParam as u32 {
                                NIN_BALLOONSHOW => {
                                    report(State::Shown);
                                }
                                WM_LBUTTONUP | WM_RBUTTONUP | NIN_BALLOONUSERCLICK => {
                                    report(State::Restore);
                                    break 'run;
                                }
                                NIN_BALLOONTIMEOUT | NIN_BALLOONHIDE if notice.is_some() => {
                                    break 'run
                                }
                                _ => {}
                            }
                        } else {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }
                    if notice.is_some() && start.elapsed() > Duration::from_secs(18) {
                        break;
                    }
                    if ping.elapsed() > Duration::from_secs(1) {
                        ping = Instant::now();
                        if !tx.send(State::Ready).is_ok() {
                            break;
                        }
                        data.uFlags = NIF_TIP;
                        if Shell_NotifyIconW(NIM_MODIFY, &data) == 0 {
                            report(State::Failed);
                            break;
                        }
                    }
                    MsgWaitForMultipleObjects(0, null(), 0, 300, QS_ALLINPUT);
                }
                Shell_NotifyIconW(NIM_DELETE, &data);
            } else {
                report(State::Failed);
            }
            RemoveWindowSubclass(hwnd, Some(callback), 1);
            if own {
                DestroyIcon(icon);
            }
            DestroyWindow(hwnd);
            report(State::Closed);
        }
    });
    rx
}
impl Desktop {
    pub fn notify(&mut self, ctx: &Context, test: bool) {
        self.feedback = String::new();
        self.notice = Some(spawn(
            ctx,
            Some(if test {
                tr("Проверка уведомлений Vido")
            } else {
                tr("Загрузка завершена")
            }),
        ));
    }
    pub fn hide(&mut self, ctx: &Context) {
        if self.tray.is_none() {
            self.tray = Some(spawn(ctx, None));
        }
    }
    fn restore(&mut self, ctx: &Context) {
        self.tray = None;
        self.hidden = false;
        self.retry = true;
        for cmd in [
            ViewportCommand::Visible(true),
            ViewportCommand::Minimized(false),
            ViewportCommand::Focus,
        ] {
            ctx.send_viewport_cmd(cmd);
        }
    }
    pub fn poll(&mut self, ctx: &Context, enabled: bool, wake: bool) {
        let minimized = ctx.input(|i| i.viewport().minimized == Some(true));
        if !minimized {
            self.retry = false;
        }
        if wake && self.tray.is_some() {
            self.restore(ctx);
        }
        if enabled && minimized && !self.retry && !wake {
            self.hide(ctx);
        }
        if let Some(rx) = &self.tray {
            match rx.try_recv() {
                Ok(State::Ready) if !self.hidden => {
                    self.hidden = true;
                    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                }
                Ok(State::Restore) => self.restore(ctx),
                Ok(State::Failed | State::Closed) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.feedback = tr("Трей недоступен").into();
                    self.restore(ctx);
                }
                _ => {}
            }
        }
        if let Some(rx) = &self.notice {
            let states: Vec<_> = rx.try_iter().collect();
            for state in states {
                match state {
                    State::Shown => {
                        self.feedback = tr("Windows подтвердила показ уведомления").into()
                    }
                    State::Restore => self.restore(ctx),
                    State::Failed => self.feedback = tr("Уведомления недоступны").into(),
                    State::Closed => {
                        self.notice = None;
                        if self.feedback.is_empty() {
                            self.feedback = tr("Windows не подтвердила показ").into();
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
#[test]
#[ignore]
fn windows_notice() {
    let rx = spawn(&Context::default(), Some("Vido · Проверка уведомлений"));
    let start = Instant::now();
    loop {
        let state = rx.recv_timeout(Duration::from_secs(4)).unwrap();
        println!("{state:?}");
        if state == State::Shown {
            break;
        }
        assert!(state == State::Ready && start.elapsed() < Duration::from_secs(17));
    }
    std::thread::sleep(Duration::from_secs(3));
}
#[test]
#[ignore]
fn windows_tray() {
    let rx = spawn(&Context::default(), None);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        State::Ready
    );
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(4)).unwrap(),
        State::Ready
    );
}
