mod links;
pub(super) use links::Place;

use eframe::egui::{self, RichText, TextFormat, text::LayoutJob};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

pub(super) struct Document {
    text: String,
    events: Option<Vec<Event<'static>>>,
    limited: bool,
    raw: bool,
}

impl Document {
    pub(super) fn read(bytes: &[u8], markdown: bool, limited: bool) -> Option<Self> {
        let utf8 = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let text = if let Some((bom, bytes)) = bytes.split_at_checked(2)
            && matches!(bom, [0xFF, 0xFE] | [0xFE, 0xFF])
        {
            let code = if bom[0] == 0xFF {
                u16::from_le_bytes
            } else {
                u16::from_be_bytes
            };
            if !limited && !bytes.len().is_multiple_of(2) {
                return None;
            }
            String::from_utf16_lossy(
                &bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(code)
                    .collect::<Vec<_>>(),
            )
        } else {
            match std::str::from_utf8(utf8) {
                Ok(text) => text.to_owned(),
                Err(error) if limited && error.error_len().is_none() => {
                    std::str::from_utf8(&utf8[..error.valid_up_to()])
                        .ok()?
                        .to_owned()
                }
                Err(_) => return None,
            }
        };
        if text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n' | '\u{c}'))
        {
            return None;
        }
        let events = markdown.then(|| {
            let options =
                Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS | Options::ENABLE_TABLES;
            Parser::new_ext(&text, options)
                .map(Event::into_static)
                .collect()
        });
        Some(Self {
            text,
            events,
            limited,
            raw: false,
        })
    }

    pub(super) fn panel(
        &mut self,
        ui: &mut egui::Ui,
        key: &super::FileKey,
        anchor: Option<String>,
    ) -> Option<Place> {
        use super::label;
        if anchor.is_some() {
            self.raw = false;
        }
        if self.events.is_some() {
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut self.raw,
                    false,
                    label(ui.ctx(), "Prévisualiser", "Preview"),
                );
                ui.selectable_value(
                    &mut self.raw,
                    true,
                    label(ui.ctx(), "Texte source", "Source text"),
                );
            });
        }
        if self.limited {
            ui.weak(label(ui.ctx(), "Début du fichier", "Beginning of file"));
        }
        let mut scroll =
            egui::ScrollArea::vertical().id_salt(("document", &key.root, &key.path, self.raw));
        if anchor.as_ref().is_some_and(String::is_empty) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll
            .show(ui, |ui| {
                ui.set_max_width(870.);
                if let Some(events) = self.events.as_ref().filter(|_| !self.raw) {
                    markdown(ui, events, key, anchor.as_deref())
                } else {
                    ui.add(
                        egui::Label::new(RichText::new(&self.text).monospace())
                            .selectable(true)
                            .wrap(),
                    );
                    None
                }
            })
            .inner
    }
}

fn markdown(
    ui: &mut egui::Ui,
    events: &[Event<'static>],
    key: &super::FileKey,
    anchor: Option<&str>,
) -> Option<Place> {
    let body = egui::TextStyle::Body.resolve(ui.style());
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let mut format = TextFormat::simple(body.clone(), ui.visuals().text_color());
    let mut job = LayoutJob::default();
    let mut lists = Vec::new();
    let mut quote = 0usize;
    let mut spans = Vec::new();
    let mut link = None;
    let mut requested = None;
    let mut block = 0usize;
    let mut headings = std::collections::BTreeMap::new();
    let mut flush = |ui: &mut egui::Ui,
                     job: &mut LayoutJob,
                     spans: &mut Vec<links::Link<'_>>,
                     heading: bool| {
        if job.is_empty() {
            return;
        }
        let current_slug = heading.then(|| {
            let base = links::slug(&job.text);
            let occurrences = headings.entry(base.clone()).or_insert(0usize);
            let slug = if *occurrences > 0 {
                format!("{base}-{occurrences}")
            } else {
                base
            };
            *occurrences += 1;
            slug
        });
        let (response, destination) = links::paragraph(ui, std::mem::take(job), spans, block, key);
        block += 1;
        spans.clear();
        if destination.is_some() {
            requested = destination;
        }
        if current_slug.is_some() && current_slug.as_deref() == anchor {
            response.scroll_to_me(Some(egui::Align::Min));
        }
    };
    for event in events {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                flush(ui, &mut job, &mut spans, false);
                format.font_id.size = body.size + 2. * (7. - *level as u8 as f32);
                ui.add_space(5.);
            }
            Event::Start(Tag::CodeBlock(_)) => {
                flush(ui, &mut job, &mut spans, false);
                format.font_id.clone_from(&mono);
                format.background = ui.visuals().faint_bg_color;
            }
            Event::Start(Tag::Strong) => format.color = ui.visuals().strong_text_color(),
            Event::Start(Tag::Emphasis) => format.italics = true,
            Event::Start(Tag::Strikethrough) => {
                format.strikethrough = egui::Stroke::new(1., format.color)
            }
            Event::Start(Tag::Link { dest_url, .. }) if links::resolve(key, dest_url).is_some() => {
                link = Some((job.text.len(), dest_url.as_ref()));
                format.color = ui.visuals().hyperlink_color;
                format.underline = egui::Stroke::new(1., format.color);
            }
            Event::Start(Tag::BlockQuote(_)) => quote = quote.saturating_add(1),
            Event::Start(Tag::List(start)) => lists.push(*start),
            Event::Start(Tag::Item) => {
                let bullet = match lists.last_mut().and_then(Option::as_mut) {
                    Some(n) => {
                        let bullet = format!("{n}. ");
                        *n = n.saturating_add(1);
                        bullet
                    }
                    None => "• ".into(),
                };
                job.append(
                    &bullet,
                    (lists.len().saturating_sub(1).min(12) * 13) as f32,
                    format.clone(),
                );
            }
            Event::Start(Tag::Paragraph) if quote > 0 => job.append("│ ", 0., format.clone()),
            Event::End(TagEnd::Heading(_) | TagEnd::CodeBlock) => {
                flush(
                    ui,
                    &mut job,
                    &mut spans,
                    matches!(event, Event::End(TagEnd::Heading(_))),
                );
                format.font_id.clone_from(&body);
                format.background = egui::Color32::TRANSPARENT;
            }
            Event::End(TagEnd::Strong) => format.color = ui.visuals().text_color(),
            Event::End(TagEnd::Emphasis) => format.italics = false,
            Event::End(TagEnd::Strikethrough) => format.strikethrough = egui::Stroke::NONE,
            Event::End(TagEnd::Link) => {
                if let Some((start, address)) = link.take() {
                    spans.push(links::Link {
                        bytes: start..job.text.len(),
                        address,
                    });
                }
                format.color = ui.visuals().text_color();
                format.underline = egui::Stroke::NONE;
            }
            Event::End(TagEnd::BlockQuote(_)) => quote = quote.saturating_sub(1),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::TableRow | TagEnd::TableHead) => {
                flush(ui, &mut job, &mut spans, false)
            }
            Event::End(TagEnd::TableCell) => job.append("  │  ", 0., format.clone()),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                job.append(text, 0., format.clone())
            }
            Event::Code(text) => job.append(
                text,
                0.,
                TextFormat {
                    font_id: mono.clone(),
                    background: ui.visuals().faint_bg_color,
                    ..format.clone()
                },
            ),
            Event::TaskListMarker(done) => {
                job.append(if *done { "[x] " } else { "[ ] " }, 0., format.clone())
            }
            Event::SoftBreak => job.append(" ", 0., format.clone()),
            Event::HardBreak => job.append("\n", 0., format.clone()),
            Event::Rule => {
                flush(ui, &mut job, &mut spans, false);
                ui.separator();
            }
            _ => {}
        }
    }
    flush(ui, &mut job, &mut spans, false);
    requested
}
