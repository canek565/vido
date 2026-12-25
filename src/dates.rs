use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Dates = std::collections::HashMap<PathBuf, (u64, String)>;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(target_os = "linux")]
pub fn stamp() -> (u64, String) {
    let timestamp = now();
    let t = timestamp as libc::time_t;
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // localtime_r initializes the provided tm only on success.
    unsafe {
        if libc::localtime_r(&t, local.as_mut_ptr()).is_null() {
            return (timestamp, String::new());
        }
        let v = local.assume_init();
        (
            timestamp,
            format!(
                "{:02}.{:02}.{:04}  {:02}:{:02}",
                v.tm_mday,
                v.tm_mon + 1,
                v.tm_year + 1900,
                v.tm_hour,
                v.tm_min
            ),
        )
    }
}
#[cfg(windows)]
pub fn stamp() -> (u64, String) {
    // SYSTEMTIME is eight consecutive WORD fields in the Windows ABI.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut local = [0u16; 8];
    // The writable buffer has the size and alignment of SYSTEMTIME.
    unsafe {
        GetLocalTime(&mut local);
    }
    let [year, month, _, day, hour, minute, _, _] = local;
    (
        now(),
        format!("{day:02}.{month:02}.{year:04}  {hour:02}:{minute:02}"),
    )
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    #[default]
    All,
    Days(u64),
    Unknown,
}
impl Period {
    pub fn includes(self, date: Option<&(u64, String)>, at: u64) -> bool {
        match self {
            Self::All => true,
            Self::Unknown => date.is_none(),
            Self::Days(days) => date.is_some_and(|(when, _)| {
                at.checked_sub(*when).is_some_and(|age| age < days * 86400)
            }),
        }
    }
    pub fn picker(&mut self, ui: &mut Ui) {
        let choices = [
            (Self::All, "Всё время"),
            (Self::Days(1), "24 часа"),
            (Self::Days(7), "7 дней"),
            (Self::Days(30), "30 дней"),
            (Self::Unknown, "Без даты"),
        ];
        ComboBox::from_id_salt("history-period")
            .width(104.)
            .selected_text(choices.iter().find(|(p, _)| p == self).unwrap().1)
            .show_ui(ui, |ui| {
                for (period, title) in choices {
                    ui.selectable_value(self, period, title);
                }
            });
    }
}

#[test]
fn periods() {
    let date = stamp();
    assert_eq!(date.1.len(), 17);
    assert!(Period::Days(1).includes(Some(&date), date.0 + 86399));
    for days in [1, 7, 30] {
        let p = Period::Days(days);
        assert!(!p.includes(Some(&date), date.0 + days * 86400));
        assert!(!p.includes(None, date.0));
    }
    assert!(Period::Unknown.includes(None, date.0));
    assert!(Period::All.includes(None, date.0));
}
