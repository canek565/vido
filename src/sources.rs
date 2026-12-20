use super::*;

pub type Sources = std::collections::HashMap<PathBuf, String>;

pub fn clean(link: &str) -> Option<String> {
    if let Some(id) = queue::youtube_id(link) {
        return Some(format!("https://www.youtube.com/watch?v={id}"));
    }
    let url = url::Url::parse(link).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    match (url.host_str()?, parts.as_slice()) {
        ("www.instagram.com" | "instagram.com", [kind @ ("reel" | "p" | "tv"), id])
            if (1..=32).contains(&id.len())
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) =>
        {
            Some(format!("https://www.instagram.com/{kind}/{id}/"))
        }
        ("www.tiktok.com" | "tiktok.com" | "m.tiktok.com", [user, "video", id])
            if user.starts_with('@')
                && (2..=40).contains(&user.len())
                && user[1..]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
                && (1..=24).contains(&id.len())
                && id.bytes().all(|c| c.is_ascii_digit()) =>
        {
            Some(format!("https://www.tiktok.com/{user}/video/{id}"))
        }
        _ => None,
    }
}
pub fn platform(link: &str) -> &'static str {
    if link.starts_with("https://www.youtube.com/") {
        "YouTube"
    } else if link.starts_with("https://www.instagram.com/") {
        "Instagram"
    } else {
        "TikTok"
    }
}

#[test]
fn clean_links() {
    for (input, output) in [
        (
            "https://youtu.be/LXb3EKWsInQ?si=private#test",
            "https://www.youtube.com/watch?v=LXb3EKWsInQ",
        ),
        (
            "https://instagram.com/reel/abc-123/?igsh=private",
            "https://www.instagram.com/reel/abc-123/",
        ),
        (
            "https://m.tiktok.com/@music.1/video/1234567?token=private",
            "https://www.tiktok.com/@music.1/video/1234567",
        ),
    ] {
        assert_eq!(clean(input).as_deref(), Some(output));
        assert_eq!(clean(output).as_deref(), Some(output));
    }
    for input in [
        "https://youtube.com.example.org/watch?v=LXb3EKWsInQ",
        "https://user:pass@instagram.com/p/id/",
        "https://files.example/secret.mp4",
        "file:///test",
        "https://www.instagram.com/reel/abc/private",
    ] {
        assert!(clean(input).is_none());
    }
}

pub fn row(ui: &mut Ui, link: &str, current: &str) -> bool {
    let mut insert = false;
    ui.horizontal_wrapped(|ui| {
        ui.weak(platform(link));
        let occupied = !current.trim().is_empty() && current.trim() != link;
        let label = if occupied {
            "Заменить ссылку"
        } else {
            "Вставить ссылку"
        };
        insert = ui
            .button(label)
            .on_hover_text(format!(
                "Перенести на главный экран для выбора качества\n{link}"
            ))
            .clicked();
        if ui
            .button(crate::tr("Копировать"))
            .on_hover_text(link)
            .clicked()
        {
            ui.ctx().copy_text(link.to_owned());
        }
    });
    insert
}
