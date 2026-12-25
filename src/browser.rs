use super::*;
#[cfg(windows)]
pub type Inbox = fs::File;
#[cfg(target_os = "linux")]
pub use crate::linux::browser::*;
#[cfg(windows)]
use std::io::{Read, Write};
#[cfg(windows)]
use std::os::windows::io::{FromRawHandle, RawHandle};
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateMailslotW(
        name: *const u16,
        max: u32,
        timeout: u32,
        attributes: *mut std::ffi::c_void,
    ) -> RawHandle;
}
pub(crate) fn link(s: &str) -> Option<String> {
    let u = url::Url::parse(s).ok()?;
    if u.scheme() != "vido" || u.host_str() != Some("add") {
        return None;
    }
    let (_, s) = u.query_pairs().find(|(k, _)| k == "url")?;
    let parsed = url::Url::parse(&s).ok()?;
    (queue::valid(&s)
        && parsed.host_str().is_some()
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && s.len() < 8000)
        .then(|| s.into_owned())
}
#[cfg(windows)]
pub fn start() -> Option<(Option<fs::File>, String)> {
    let arg = std::env::args()
        .nth(1)
        .and_then(|s| link(&s))
        .unwrap_or_default();
    let name = format!(
        r"\\.\mailslot\Vido-{}",
        std::env::var("USERNAME").unwrap_or_default()
    );
    let wide = name.encode_utf16().chain([0]).collect::<Vec<_>>();
    // Reads never block the GUI. A second invocation only forwards the URL.
    let h = unsafe { CreateMailslotW(wide.as_ptr(), 8192, 0, std::ptr::null_mut()) };
    if h as isize == -1 {
        if !arg.is_empty()
            && fs::OpenOptions::new()
                .write(true)
                .open(name)
                .and_then(|mut f| f.write_all(arg.as_bytes()))
                .is_ok()
        {
            return None;
        }
        return Some((None, arg));
    }
    Some((Some(unsafe { fs::File::from_raw_handle(h) }), arg))
}
#[cfg(windows)]
pub fn poll(
    file: &mut Option<fs::File>,
    ctx: &Context,
    jobs: &mut Manager,
    _url: &mut String,
) -> bool {
    let Some(f) = file else { return false };
    ctx.request_repaint_after(std::time::Duration::from_millis(650));
    let mut b = [0; 8192];
    if let Ok(n) = f.read(&mut b) {
        if let Ok(s) = std::str::from_utf8(&b[..n]) {
            if queue::valid(s) && !jobs.closing && !jobs.confirm_exit {
                if !jobs.draft.lines().any(|line| line.trim() == s) {
                    jobs.append_links(s);
                }
                jobs.list = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                return true;
            }
        }
    }
    false
}
#[test]
fn protocol() {
    assert_eq!(
        link("vido://add?url=https%3A%2F%2Fexample.org%2Fx%3Fa%3D1%26b%3D2").unwrap(),
        "https://example.org/x?a=1&b=2"
    );
    assert!(link("vido://add?url=file:///C:/test").is_none());
    assert!(link("vido://add?url=https://x%0Ay").is_none());
}
