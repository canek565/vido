pub const TEMPLATE:&str="download:PROG:%(info.vcodec)s|%(info.acodec)s|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s|%(progress.status)s";

#[derive(Debug)]
pub struct Progress {
    pub label: String,
    pub fraction: Option<f32>,
}
pub fn size(mut n: f64) -> String {
    for unit in ["Б", "КиБ", "МиБ", "ГиБ", "ТиБ"] {
        if n < 1024. || unit == "ТиБ" {
            return format!("{n:.1} {unit}");
        }
        n /= 1024.;
    }
    unreachable!()
}
fn number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.)
}
pub fn parse(line: &str) -> Option<Progress> {
    let parts: Vec<_> = line.trim().split('|').collect();
    let [video, audio, done, total, estimate, speed, eta, status] = parts.as_slice() else {
        return None;
    };
    let stage = match (*video, *audio) {
        ("none", _) => "Аудио",
        (_, "none") => "Видео",
        _ => "Загрузка",
    };
    let done = number(done)?;
    let exact = number(total).filter(|n| *n > 0.);
    let total = exact.or_else(|| number(estimate).filter(|n| *n > 0.));
    let finished = *status == "finished";
    let fraction = if finished {
        Some(1.)
    } else {
        total.map(|n| (done / n).min(0.999) as f32)
    };
    let mut fields = vec![stage.to_owned()];
    if let Some(f) = fraction {
        fields.push(format!("{:.1}%", f * 100.));
    }
    fields.push(match total {
        Some(n) if n >= done && !finished => format!(
            "{} из {}{}",
            size(done),
            if exact.is_none() { "≈" } else { "" },
            size(n)
        ),
        _ => size(done),
    });
    if !finished {
        if let Some(n) = number(speed).filter(|n| *n > 0.) {
            fields.push(format!("{}/с", size(n)));
        }
        if let Some(n) = number(eta) {
            let s = n.ceil() as u64;
            fields.push(if s >= 3600 {
                format!("Осталось {}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            } else {
                format!("Осталось {:02}:{:02}", s / 60, s % 60)
            });
        }
    }
    Some(Progress {
        label: fields.join("  •  "),
        fraction,
    })
}

#[test]
fn streams() {
    let v = parse("avc1|none|1048576|2097152|NA|1024|3661|downloading").unwrap();
    assert_eq!(v.fraction, Some(0.5));
    assert!(
        v.label.starts_with("Видео")
            && v.label.contains("1.0 МиБ из 2.0 МиБ")
            && v.label.contains("1:01:01")
    );
    let a = parse("none|opus|10|NA|NA|NA|NA|downloading").unwrap();
    assert_eq!(a.fraction, None);
    assert_eq!(a.label, "Аудио  •  10.0 Б");
    assert!(parse("NA|NA|50|0|100|NA|NA|downloading")
        .unwrap()
        .label
        .contains("≈"));
    assert!(parse("NA|NA|NaN|0|NA|NA|NA|downloading").is_none());
    assert_eq!(
        parse("none|opus|20|NA|NA|NA|NA|finished").unwrap().fraction,
        Some(1.)
    );
}
