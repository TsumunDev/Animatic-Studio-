//! Prefer the locally installed Cascadia Code without redistributing font files.
use eframe::egui;
use std::{io::Read, path::Path, sync::OnceLock};

fn load(dir: &Path) -> Option<egui::FontData> {
    const LIMIT: u64 = 4 * 1024 * 1024;
    for name in ["CascadiaCode.ttf", "CascadiaCode-Regular.ttf"] {
        let path = dir.join(name);
        if !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= LIMIT)
        {
            continue;
        }
        let mut bytes = Vec::new();
        if std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .is_ok()
            && bytes.len() <= LIMIT as usize
        {
            let font = egui::FontData::from_owned(bytes);
            // The official variable font exposes a weight axis. Invalid font
            // data must not be passed to egui's infallible family loader.
            if !font.variation_axes().is_empty() {
                return Some(font);
            }
        }
    }
    None
}

#[cfg(windows)]
fn terminal_font() -> Option<egui::FontData> {
    use std::{
        process::Stdio,
        time::{Duration, Instant},
    };
    // WindowsApps is not enumerable by normal users. Query just the registered
    // package name and build the path beneath the protected installation root.
    let mut query = crate::backend::quiet_command(Path::new(r"C:\Windows\System32\reg.exe"))
        .args(["query",r"HKCU\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages","/f","Microsoft.WindowsTerminal_*","/k"])
        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let start = Instant::now();
    loop {
        match query.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if start.elapsed() < Duration::from_millis(250) => {
                std::thread::sleep(Duration::from_millis(5))
            }
            _ => {
                let _ = query.kill();
                let _ = query.wait();
                return None;
            }
        }
    }
    let mut output = Vec::new();
    query
        .stdout
        .take()?
        .take(4096)
        .read_to_end(&mut output)
        .ok()?;
    for line in String::from_utf8_lossy(&output).lines() {
        let Some((_, name)) = line.rsplit_once('\\') else {
            continue;
        };
        if name.starts_with("Microsoft.WindowsTerminal_")
            && name.ends_with("__8wekyb3d8bbwe")
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_'))
            && let Some(data) = load(&Path::new(r"C:\Program Files\WindowsApps").join(name))
        {
            return Some(data);
        }
    }
    None
}

fn find() -> Option<egui::FontData> {
    #[cfg(windows)]
    {
        load(Path::new(r"C:\Windows\Fonts"))
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .and_then(|root| load(&Path::new(&root).join(r"Microsoft\Windows\Fonts")))
            })
            .or_else(terminal_font)
    }
    #[cfg(not(windows))]
    {
        [
            "/Library/Fonts",
            "/usr/share/fonts/truetype/cascadia-code",
            "/usr/local/share/fonts",
        ]
        .iter()
        .find_map(|dir| load(Path::new(dir)))
    }
}

pub(super) fn install(ctx: &egui::Context) {
    static FONT: OnceLock<Option<egui::FontData>> = OnceLock::new();
    let Some(font) = FONT.get_or_init(find) else {
        return;
    };
    let mut definitions = egui::FontDefinitions::default();
    let name = "Cascadia Code";
    definitions
        .font_data
        .insert(name.into(), font.clone().into());
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        definitions
            .families
            .entry(family)
            .or_default()
            .insert(0, name.into());
    }
    ctx.set_fonts(definitions);
}
