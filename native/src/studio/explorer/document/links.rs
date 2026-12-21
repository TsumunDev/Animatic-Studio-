use super::super::{FileKey, relative};
use eframe::egui::{self, text::CharIndex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::studio::explorer) struct Place {
    pub key: FileKey,
    pub anchor: String,
}

pub(super) enum Target {
    File(Place),
    Web(String),
}

fn unescape(value: &str) -> Option<String> {
    let mut bytes = value.bytes();
    let mut out = Vec::with_capacity(value.len());
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            b
        });
    }
    let text = String::from_utf8(out).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}

pub(super) fn resolve(current: &FileKey, address: &str) -> Option<Target> {
    if address.is_empty()
        || address.len() > 4096
        || address.chars().any(char::is_control)
        || address.contains('\\')
    {
        return None;
    }
    if let Some(after) = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"))
    {
        let host = after.split(['/', '?', '#']).next()?;
        return (!host.is_empty() && !host.contains('@') && !host.chars().any(char::is_whitespace))
            .then(|| Target::Web(address.to_owned()));
    }
    let (path, anchor) = address.split_once('#').unwrap_or((address, ""));
    let cleaned = unescape(path)?;
    if cleaned.starts_with('/') || cleaned.contains([':', '\\', '?']) {
        return None;
    }
    let mut path = current.path.clone();
    if !cleaned.is_empty() {
        path.pop();
        for part in cleaned.split('/') {
            match part {
                "" | "." => {}
                ".." if !path.pop() => return None,
                ".." => {}
                _ => path.push(part),
            }
        }
    }
    if !relative(&path) {
        return None;
    }
    Some(Target::File(Place {
        key: FileKey {
            root: current.root.clone(),
            path,
        },
        anchor: unescape(anchor)?,
    }))
}

pub(super) fn slug(text: &str) -> String {
    text.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_') {
                Some(c)
            } else if c.is_whitespace() {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

pub(super) struct Link<'a> {
    pub bytes: std::ops::Range<usize>,
    pub address: &'a str,
}

pub(super) fn paragraph(
    ui: &mut egui::Ui,
    job: egui::text::LayoutJob,
    links: &[Link<'_>],
    id: usize,
    current: &FileKey,
) -> (egui::Response, Option<Place>) {
    if links.is_empty() {
        let response = ui.add(egui::Label::new(job).wrap().selectable(true));
        return (response, None);
    }
    let (origin, galley, response) = egui::Label::new(job)
        .wrap()
        .selectable(false)
        .layout_in_ui(ui);
    let mut picked = None;
    let (mut row_index, mut row_start) = (0, 0);
    let (mut byte_offset, mut char_offset) = (0, 0);
    ui.painter()
        .galley(origin, galley.clone(), ui.visuals().text_color());
    for (index, link) in links.iter().enumerate() {
        let Some(target) = resolve(current, link.address) else {
            continue;
        };
        let start = char_offset + galley.text()[byte_offset..link.bytes.start].chars().count();
        let end = start + galley.text()[link.bytes.clone()].chars().count();
        byte_offset = link.bytes.end;
        char_offset = end;
        while let Some(row) = galley.rows.get(row_index) {
            let row_end = row_start + row.char_count_excluding_newline().0;
            let left = start.max(row_start);
            let right = end.min(row_end);
            if left < right {
                let p = origin + row.pos.to_vec2();
                let rect = egui::Rect::from_min_max(
                    p + egui::vec2(row.x_offset(CharIndex(left - row_start)), 0.),
                    p + egui::vec2(row.x_offset(CharIndex(right - row_start)), row.size.y),
                )
                .intersect(ui.clip_rect());
                if !rect.is_negative() {
                    let hit = ui
                        .interact(
                            rect,
                            ui.make_persistent_id((id, index, row_index)),
                            egui::Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(link.address);
                    hit.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::Role::Link,
                            ui.is_enabled(),
                            &galley.text()[link.bytes.clone()],
                        )
                    });
                    if hit.clicked() {
                        match target {
                            Target::File(place) => picked = Some(place),
                            Target::Web(url) => ui.ctx().open_url(egui::OpenUrl::new_tab(url)),
                        }
                        break;
                    }
                }
            }
            if row_end >= end {
                break;
            }
            row_start += row.char_count_including_newline().0;
            row_index += 1;
        }
    }
    (response, picked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    #[test]
    fn resolves_local_and_web_links_within_the_open_scope() {
        let key = FileKey {
            root: PathBuf::from("workspace"),
            path: "Notes/start.md".into(),
        };
        let Target::File(place) = resolve(&key, "../Guide%20local.md#%C3%A9tape-2").unwrap() else {
            panic!("expected local file");
        };
        assert_eq!(place.key.path, PathBuf::from("Guide local.md"));
        assert_eq!(place.anchor, "étape-2");
        assert!(matches!(
            resolve(&key, "https://example.test/a"),
            Some(Target::Web(_))
        ));
        for address in [
            "../../outside.md",
            "%2Foutside.md",
            "file:///C:/test.md",
            "javascript:alert(1)",
            "https://name@host.test/page",
            "a%00.md",
            "a%3Astream",
            "a%5Cb.md",
        ] {
            assert!(resolve(&key, address).is_none(), "{address}");
        }
    }

    #[test]
    fn web_link_requests_the_browser_on_click() {
        let ctx = egui::Context::default();
        let key = FileKey {
            root: PathBuf::from("workspace"),
            path: "README.md".into(),
        };
        let text = "Voir la page";
        let url = "https://example.test/guide";
        let frame = |events| {
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut job = egui::text::LayoutJob::default();
                    job.append(text, 0., egui::TextFormat::default());
                    let _ = paragraph(
                        ui,
                        job,
                        &[Link {
                            bytes: 0..text.len(),
                            address: url,
                        }],
                        0,
                        &key,
                    );
                },
            )
        };
        let idle = frame(vec![]);
        assert!(idle.platform_output.commands.is_empty());
        let target = idle
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(galley) if galley.galley.text() == text => {
                    Some(galley.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        idle.drop_without_applying_deltas();
        frame(vec![egui::Event::PointerMoved(target)]).drop_without_applying_deltas();
        let pointer = |pressed| egui::Event::PointerButton {
            pos: target,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(vec![pointer(true)]).drop_without_applying_deltas();
        let clicked = frame(vec![pointer(false)]);
        assert!(clicked.platform_output.commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::OpenUrl(action) if action.url == url)
        }));
        clicked.drop_without_applying_deltas();
    }
}
