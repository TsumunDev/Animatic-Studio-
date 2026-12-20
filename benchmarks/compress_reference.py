"""Blender QA. Publish a compressed copy without altering the input or replacing any file."""
import bpy
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "studio"))
from pipeline import publish

dest = Path(sys.argv[sys.argv.index("--") + 1]).resolve()
if dest.exists() or dest.suffix != ".blend":
    raise ValueError("Nouvelle destination .blend obligatoire")
assert not bpy.data.libraries
with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
    path = Path(tmp) / "copy.blend"
    status = bpy.ops.wm.save_as_mainfile(filepath=str(path), copy=True, compress=True,
                                         relative_remap=False)
    assert 'FINISHED' in status
    publish(path, dest)
print("QA_COMPRESSED", dest.stat().st_size, len(bpy.data.meshes),
      sum(len(m.polygons) for m in bpy.data.meshes), len(bpy.data.images))
