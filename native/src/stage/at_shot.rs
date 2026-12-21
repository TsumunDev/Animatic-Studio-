//! A camera jump is available only for the last verified full export of this session.
use super::*;
use crate::project::canonical;
use std::{
    io::Read,
    process::{Command, Stdio},
};

const STALE: &str = "Copie différente du montage ou des caméras. Crée une nouvelle copie Blender.";
pub(super) enum Done {
    Copy(PathBuf, Option<Receipt>),
    Production(Box<transfer::production::Report>),
    Checked(u32, R<()>),
}
pub(super) struct Receipt {
    cut: Box<story::Cut>,
    cameras: Vec<Camera>,
    origin: [i32; 3],
    head: u32,
    revision: u64,
    hashes: [String; 3],
}

#[derive(serde::Deserialize)]
struct Metadata {
    version: u32,
    revision: u64,
    head: u32,
    origin: [i32; 3],
    frames: u32,
    shots: Vec<Plan>,
}
#[derive(serde::Deserialize)]
struct Plan {
    id: u64,
    camera: u64,
    revision: u64,
    frames: u32,
}

pub(super) fn digest(path: &Path, limit: u64) -> R<String> {
    if canonical(path)? != path || !path.is_file() {
        return Err(STALE.into());
    }
    let mut file = std::fs::File::open(path)
        .map_err(|_| STALE)?
        .take(limit + 1);
    let mut hash = Sha256::new();
    if std::io::copy(&mut file, &mut hash).map_err(|_| STALE)? > limit {
        return Err(STALE.into());
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn fingerprints(path: &Path) -> R<[String; 3]> {
    Ok([
        digest(path, 8u64 << 30)?,
        digest(&path.with_file_name("cameras.json"), 256 << 10)?,
        digest(&path.with_file_name("performance.json"), 64 << 20)?,
    ])
}

impl Receipt {
    pub(super) fn new(board: &story::Board, rig: &Rig, origin: [i32; 3]) -> Self {
        Self {
            cut: Box::new(board.doc.cut.clone()),
            cameras: rig.cameras.clone(),
            origin,
            head: board.doc.pos.head,
            revision: board.doc.revision,
            hashes: Default::default(),
        }
    }
    fn matches(&self, m: &Metadata) -> bool {
        m.version == 1
            && m.revision == self.revision
            && m.head == self.head
            && m.origin == self.origin
            && m.frames == self.cut.total()
            && m.shots.len() == self.cut.shots.len()
            && m.shots.iter().zip(&self.cut.shots).all(|(p, s)| {
                (p.id, p.camera, p.revision, p.frames)
                    == (s.id, s.camera.id, s.camera.revision, s.frames)
            })
    }
    pub(super) fn seal(mut self, path: &Path) -> R<Self> {
        self.hashes = fingerprints(path)?;
        let file =
            std::fs::File::open(path.with_file_name("performance.json")).map_err(|_| STALE)?;
        let m: Metadata =
            serde_json::from_reader(std::io::BufReader::new(file.take((64 << 20) + 1)))
                .map_err(|_| STALE)?;
        if !self.matches(&m) {
            return Err(STALE.into());
        }
        Ok(self)
    }
    fn command(&self, blender: &Path, path: &Path, head: u32, background: bool) -> R<Command> {
        let (i, _) = self.cut.locate(head).ok_or(STALE)?;
        let shot = &self.cut.shots[i];
        let exe = canonical(blender)?;
        if !exe.is_file() {
            return Err("Choisis Blender dans Outils.".into());
        }
        let mut cmd = Command::new(exe);
        if background {
            cmd.arg("--background");
        }
        cmd.args([
            "--factory-startup",
            "--disable-autoexec",
            "--offline-mode",
            "--python-exit-code",
            "1",
            "--python-expr",
            OPEN,
            "--",
        ])
        .arg(path)
        .arg(&self.hashes[0])
        .args([
            (head + 1).to_string(),
            (self.cut.start(i) + 1).to_string(),
            self.cut.total().to_string(),
            self.revision.to_string(),
            shot.id.to_string(),
            shot.camera.id.to_string(),
            shot.camera.revision.to_string(),
        ]);
        Ok(cmd)
    }
}

impl Live {
    pub(super) fn open_at_shot_button(&mut self, ui: &mut egui::Ui) {
        if self.transfer.is_some() {
            return;
        }
        let (Some(path), Some(receipt)) = (&self.last_copy, &self.receipt) else {
            return;
        };
        let head = self.board.doc.pos.head;
        let Some((i, _)) = self.board.doc.cut.locate(head) else {
            return;
        };
        let shot = &self.board.doc.cut.shots[i];
        let ready = !self.dirty()
            && self.board.playing.is_none()
            && !self.board.pending
            && self.board.doc.cut == *receipt.cut
            && self.rig.cameras == receipt.cameras;
        let button = egui::Button::new(format!("Ouvrir au plan {:02} · image {}", i + 1, head));
        if ui
            .add_enabled(ready, button)
            .on_hover_text(format!(
                "{} · {} · format {:.3}\nImage {} du montage → image {} dans Blender.\n{}",
                shot.action,
                shot.camera.name,
                shot.camera.view.aspect,
                head,
                head + 1,
                path.display()
            ))
            .on_disabled_hover_text(if self.board.playing.is_some() || self.board.pending {
                "Mets en pause et attends l’enregistrement."
            } else {
                STALE
            })
            .clicked()
        {
            let expected = receipt.hashes.clone();
            let path = path.clone();
            self.transfer = Some(thread::spawn(move || {
                let check = fingerprints(&path).and_then(|actual| {
                    if actual == expected {
                        Ok(())
                    } else {
                        Err(STALE.into())
                    }
                });
                Ok(Done::Checked(head, check))
            }));
        }
    }
    pub(super) fn finish_open_at_shot(&mut self, head: u32, check: R<()>) {
        let result = check.and_then(|_| self.launch_at_shot(head));
        self.failed = result.is_err();
        self.notice = result
            .err()
            .unwrap_or_else(|| format!("Ouverture dans Blender · image {}", head + 1));
    }
    fn launch_at_shot(&self, head: u32) -> R<()> {
        let r = self.receipt.as_ref().ok_or(STALE)?;
        let path = self.last_copy.as_deref().ok_or(STALE)?;
        if self.board.pending
            || self.board.playing.is_some()
            || self.dirty()
            || self.board.doc.pos.head != head
            || self.board.doc.cut != *r.cut
            || self.rig.cameras != r.cameras
            || self.floor.origin != r.origin
            || canonical(path)? != path
            || !path.starts_with(&self.project.root)
        {
            return Err(STALE.into());
        }
        let _lock = self.project.lock_for_edit()?;
        self.project.state()?;
        let rig = Rig::open(&self.project, &self.frame, self.rig.free)?;
        let disk = story::Board::open(&self.project, &rig, None)?;
        // Compare the published representation, allowing navigation since export.
        let published: story::Cut =
            serde_json::from_slice(&serde_json::to_vec(&r.cut).map_err(|_| STALE)?)
                .map_err(|_| STALE)?;
        if (disk.doc.cut != published && disk.doc.cut != *r.cut)
            || disk.doc.scope != self.board.doc.scope
            || disk.doc.revision != self.board.doc.revision
            || disk.doc.pos.head != head
            || rig.revision() != self.rig.revision()
            || rig.cameras != r.cameras
        {
            return Err(STALE.into());
        }
        let exe = self
            .project
            .tools
            .blender
            .as_deref()
            .ok_or("Choisis Blender dans Outils.")?;
        let mut child = r
            .command(exe, path, head, false)?
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Impossible de lancer Blender.")?;
        thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
}

// Fixed launcher. Arguments are data, and no Python stored in the .blend is trusted.
pub(super) const OPEN: &str = r#"
import bpy, hashlib, os, sys
path, digest, frame, start, total, rev, shot, camera, version = sys.argv[sys.argv.index("--")+1:]
with open(path, "rb") as stream:
    if os.fstat(stream.fileno()).st_size > (8 << 30) or hashlib.file_digest(stream, "sha256").hexdigest() != digest:
        raise ValueError("Changed Blender copy")
if "FINISHED" not in bpy.ops.wm.open_mainfile(filepath=path, load_ui=False, use_scripts=False):
    raise ValueError("Cannot open verified copy")
scene = bpy.context.scene
if (scene.get("geonexis_performance") != 1 or scene.get("geonexis_performance_revision") != rev
    or scene.frame_start != 1 or scene.frame_end != int(total)
    or scene.render.fps != 24 or scene.render.fps_base != 1):
    raise ValueError("Changed performance")
cam, = [m.camera for m in scene.timeline_markers if m.frame == int(start) and m.camera
        and m.camera.get("gx_shot") == shot and m.camera.get("gx_camera") == camera
        and m.camera.get("gx_revision") == version]
scene.frame_set(int(frame))
scene.camera = cam
render = scene.render
aspect = cam["gx_aspect"]
render.resolution_x = round(aspect * render.resolution_y)
ratio = aspect * render.resolution_y / render.resolution_x
render.pixel_aspect_x = max(1.0, ratio)
render.pixel_aspect_y = max(1.0, 1.0 / ratio)
if bpy.context.screen:
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            area.spaces.active.camera = cam
            area.spaces.active.region_3d.view_perspective = "CAMERA"
if scene.frame_current != int(frame) or scene.camera != cam:
    raise ValueError("Wrong camera or frame")
print("GX_SHOT_OK", frame, shot, flush=True)
"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_changed_camera_frame_or_export() {
        let mut cut = story::Cut::default();
        let camera = Camera {
            id: 42,
            name: "Cadre".into(),
            locked: false,
            revision: 7,
            view: View::default(),
        };
        cut.push(camera.clone());
        cut.push(camera.clone());
        cut.shots[0].frames = 168;
        let mut m = Metadata {
            version: 1,
            head: 167,
            origin: [0; 3],
            frames: cut.total(),
            revision: 12,
            shots: cut
                .shots
                .iter()
                .map(|s| Plan {
                    id: s.id,
                    camera: s.camera.id,
                    revision: s.camera.revision,
                    frames: s.frames,
                })
                .collect(),
        };
        let r = Receipt {
            cut: Box::new(cut),
            cameras: vec![camera],
            head: 167,
            revision: 12,
            origin: [0; 3],
            hashes: Default::default(),
        };
        assert!(r.matches(&m));
        let exe = std::env::current_exe().unwrap();
        for (head, start, id) in [(167, "1", "1"), (168, "169", "2")] {
            let command = r
                .command(&exe, Path::new("Cameras.blend"), head, true)
                .unwrap();
            let args = command
                .get_args()
                .map(|arg| arg.to_str().unwrap())
                .collect::<Vec<_>>();
            assert!(args.contains(&"--disable-autoexec"));
            let tail = &args[args.len() - 7..];
            assert_eq!(tail[0], (head + 1).to_string());
            assert_eq!((tail[1], tail[4]), (start, id));
        }
        assert!(
            r.command(&exe, Path::new("Cameras.blend"), m.frames, true)
                .is_err()
        );
        m.shots[1].revision += 1;
        assert!(!r.matches(&m));
        m.shots[1].revision -= 1;
        m.shots[0].frames -= 1;
        assert!(!r.matches(&m));
        m.shots[0].frames += 1;
        m.revision += 1;
        assert!(!r.matches(&m));
    }

    #[test]
    #[ignore = "GX_CAST_DEMO requires a disposable Vallée project with two or more shots and Blender"]
    fn jump_to_second_shot_without_saving() {
        let (p, f) = performance::tests::project();
        let rig = Rig::open(&p, &f, View::default()).unwrap();
        let b = story::Board::open(&p, &rig, None).unwrap();
        assert!(b.doc.cut.shots.len() >= 2);
        let head = b.doc.cut.start(1);
        let origin = f.preset.filters.as_ref().unwrap().origin.unwrap();
        let r = Receipt::new(&b, &rig, origin);
        let bake = performance::Bake::snapshot(&b, origin);
        let path = transfer::export(p.clone(), f, rig, bake).unwrap();
        let r = r.seal(&path).unwrap();
        let output = r
            .command(p.tools.blender.as_deref().unwrap(), &path, head, true)
            .unwrap()
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(String::from_utf8_lossy(&output.stdout).contains(&format!(
            "GX_SHOT_OK {} {}",
            head + 1,
            b.doc.cut.shots[1].id
        )));
        assert_eq!(fingerprints(&path).unwrap(), r.hashes);
    }
}
