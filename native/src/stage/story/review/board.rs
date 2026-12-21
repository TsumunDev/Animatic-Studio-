//! Self-contained contact sheet, separate from the machine-readable review exchange.
use super::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};

fn text(s: &str) -> String {
    let v = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    if v.contains(":\\") || v.contains(":/") || v.contains("\\\\") || v.starts_with('/') {
        "[chemin masqué]".into()
    } else {
        v
    }
}
pub(super) fn publish_sheet(
    project: &Project,
    doc: &Document,
    plates: &[Plate],
    notes: bool,
) -> R<PathBuf> {
    let _guard = project.lock_for_edit()?;
    let disk = Document::load(&project.root, &doc.scope)?;
    if disk.revision != doc.revision || disk.cut != doc.cut || plates.len() != doc.cut.shots.len() {
        return Err("Revue périmée. Relance la planche.".into());
    }
    let mut html = format!(
        r#"<!doctype html><html lang="fr"><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'"><title>Storyboard · r{}</title>
<style>body{{margin:3%;background:#12161c;color:#eef3fc;font:15px Cascadia Code,monospace}}h1{{font-size:20px}}main{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,360px),1fr));gap:16px}}article{{background:#202734;padding:14px;break-inside:avoid;overflow-wrap:anywhere}}strong{{color:#ffcb78}}figure{{margin:10px auto;position:relative;width:fit-content}}img{{display:block;max-height:440px;max-width:100%;width:auto}}svg{{position:absolute;inset:0;width:100%;height:100%}}p{{margin:6px 0}}small{{color:#9fcbed}}</style>
<h1>Storyboard · r{} · {} plans · {} images · 24 i/s</h1><main>"#,
        doc.revision,
        doc.revision,
        plates.len(),
        doc.cut.total()
    );
    let cast =
        Sha256::digest(serde_json::to_vec(&doc.cut.cast).map_err(|_| "Distribution invalide.")?)
            .into();
    for (i, (s, p)) in doc.cut.shots.iter().zip(plates).enumerate() {
        let start = doc.cut.start(i);
        let frame = start + s.poster();
        write!(html,"<article><strong>P{:02} · {} i · {}</strong><p>{}</p><small>Scène {} · Plan {} · CAM {:02} · Plateau</small><figure><img alt='P{:02}' src='data:image/png;base64,",
            s.id,s.frames,s.state(&cast,start),text(&s.action),frame,s.poster(),s.camera.id,s.id).unwrap();
        STANDARD.encode_string(&p.png, &mut html);
        html.push_str("'>");
        if notes && let Some(h) = s.drawing() {
            let ink = cards::read(&project.root, h)?;
            html.push_str("<svg viewBox='0 0 65535 65535' preserveAspectRatio='none'><defs>");
            write!(html,"<marker id='a{i}' markerWidth='6' markerHeight='6' refX='5' refY='3' orient='auto'><path d='M0 0L6 3L0 6Z' fill='#ffbe55'/></marker></defs>").unwrap();
            for line in ink {
                html.push_str("<polyline fill='none' stroke='#ffbe55' stroke-width='330' points='");
                for [x, y] in line.points {
                    write!(html, "{x},{y} ").unwrap();
                }
                if line.arrow {
                    write!(html, "' marker-end='url(#a{i})").unwrap();
                }
                html.push_str("'/>");
            }
            html.push_str("</svg>");
        }
        write!(html, "</figure><p>{}</p>", text(&s.card.intent)).unwrap();
        if notes {
            for v in [&s.card.line, &s.card.gaze, &s.card.continuity, &s.notes] {
                if !v.is_empty() {
                    write!(html, "<p>{}</p>", text(v)).unwrap();
                }
            }
        }
        for c in &s.cues {
            write!(
                html,
                "<small>{} · i{} </small>",
                TRACKS[c.track as usize],
                c.absolute(start)
            )
            .unwrap();
        }
        html.push_str("</article>");
    }
    html.push_str("</main></html>");
    let digest = format!("{:x}", Sha256::digest(html.as_bytes()));
    let name = format!("Planche-r{}-{}.html", doc.revision, &digest[..16]);
    let path = project.root.join(&name);
    if path.try_exists().map_err(|_| "Planche inaccessible.")? {
        if crate::project::canonical(&path)? != path
            || !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == html.len() as u64)
            || fs::read(&path).ok().as_deref() != Some(html.as_bytes())
        {
            return Err(
                "Planche existante modifiée. Conserve-la et crée une nouvelle révision.".into(),
            );
        }
    } else {
        crate::project::atomic(&project.root, &name, html.as_bytes())?;
    }
    Ok(path)
}
#[test]
fn sheet_never_interprets_dialogue_as_html() {
    assert_eq!(text("<p>&"), "&lt;p&gt;&amp;");
    assert_eq!(text(r"C:\Users\author"), "[chemin masqué]");
}
