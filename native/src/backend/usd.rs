//! USD runs in an isolated offline Blender process, with a fixed local script.
use super::{
    Tools, directory, file, has_extension, parse_json, quiet_command, run, under, world_root,
};
use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Report {
    schema: String,
    file: String,
    settings: String,
    animation: bool,
    materialx: bool,
    mesh_prims: u64,
    textures: u64,
    animated_prims: u64,
}

fn destination(
    parent: &Path,
    world: Option<&Path>,
    source: &Path,
    animated: bool,
) -> Result<PathBuf, String> {
    let parent = directory(parent)?;
    if let Some(world) = world
        && under(&parent, world_root(&directory(world)?))
    {
        return Err("Choisis un dossier hors du monde sélectionné.".into());
    }
    if parent.ancestors().any(|d| {
        d.join("level.dat").exists()
            || d.join("region").is_dir()
            || d.file_name().is_some_and(|s| {
                ["dimensions", "region", "entities", "poi"]
                    .iter()
                    .any(|k| s.eq_ignore_ascii_case(k))
            })
    }) {
        return Err("Le dossier USD doit être hors de la sauvegarde Minecraft.".into());
    }
    let mut name = source
        .file_stem()
        .ok_or("Nom de scène invalide.")?
        .to_owned();
    if name.to_string_lossy().contains(':') {
        return Err("Nom de scène invalide.".into());
    }
    name.push(if animated { "-usd-animation" } else { "-usd" });
    let dest = parent.join(name);
    match fs::symlink_metadata(&dest) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(dest),
        Ok(_) => Err(format!(
            "{} existe déjà. Choisis un autre dossier parent.",
            dest.display()
        )),
        Err(e) => Err(format!("Impossible de vérifier le dossier USD · {e}")),
    }
}

impl Tools {
    pub(crate) fn export_usd(
        &self,
        source: &Path,
        parent: &Path,
        world: Option<&Path>,
        animated: bool,
        materialx: bool,
    ) -> Result<String, String> {
        let source = file(source)?;
        if !has_extension(&source, "blend") {
            return Err("Sélectionne une scène .blend compacte.".into());
        }
        let dest = destination(parent, world, &source, animated)?;
        let mut cmd = quiet_command(&file(
            self.blender
                .as_deref()
                .ok_or("Choisis Blender dans Outils.")?,
        )?);
        cmd.args([
            "-b",
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(file(&self.pipeline.with_file_name("export_usd.py"))?)
        .arg("--")
        .arg(source)
        .arg(&dest);
        if animated {
            cmd.arg("--animation");
        }
        if materialx {
            cmd.arg("--materialx");
        }
        let raw = run(cmd, "Export USD")?;
        let line = raw
            .split(|&v| v == b'\n')
            .find_map(|s| s.strip_prefix(b"GEONEXIS_USD "))
            .ok_or("Rapport USD absent.")?;
        let report: Report = parse_json(line, "USD")?;
        if report.schema != "geonexis-usd-v1"
            || report.file != "scene.usdc"
            || report.settings != "settings.json"
            || report.animation != animated
            || report.materialx != materialx
            || report.mesh_prims == 0
            || report.textures > 4096
            || !fs::symlink_metadata(&dest).is_ok_and(|m| m.is_dir())
            || ["scene.usdc", "shot.usda", "settings.json"]
                .iter()
                .any(|p| {
                    !fs::symlink_metadata(dest.join(p)).is_ok_and(|m| m.is_file() && m.len() > 0)
                })
        {
            return Err("Le dossier publié ne correspond pas au rapport USD.".into());
        }
        Ok(format!(
            "USD · {} maillages · {} textures · {} éléments animés · {}",
            report.mesh_prims,
            report.textures,
            report.animated_prims,
            dest.display()
        ))
    }
}

#[test]
fn refuse_world_and_existing_directory() {
    let root = std::env::temp_dir().join(format!(
        "gx-usd-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let file = Path::new("test.blend");
    let dest = destination(&root, None, file, true).unwrap();
    fs::create_dir(&dest).unwrap();
    assert!(destination(&root, None, file, true).is_err());
    assert!(destination(&root, Some(&root), file, false).is_err());
    assert!(destination(&root, None, file, false).is_ok());
    fs::remove_dir(dest).unwrap();
    fs::remove_dir(root).unwrap();
}
