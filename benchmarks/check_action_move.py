"""Compare the original and transposed 58-frame Blender rehearsals in world space."""
import sys
from pathlib import Path

import bpy


def sample():
    scene = bpy.context.scene
    rigs = sorted((obj for obj in scene.objects if obj.type == "ARMATURE"), key=lambda obj: obj.name)
    cameras = sorted((m.frame, m.camera) for m in scene.timeline_markers if m.camera)
    assert scene.frame_start == 1 and scene.frame_end == 58
    assert len(rigs) == 2 and len(cameras) == 2
    poses = {}
    for frame in range(1, 59):
        scene.frame_set(frame)
        at, cam = cameras[int(frame >= cameras[1][0])]
        state = {"camera": cam.matrix_world.copy()}
        for obj in rigs:
            for bone in obj.pose.bones:
                state[obj.name, bone.name] = obj.matrix_world @ bone.matrix
        poses[cam["gx_shot"], frame - at] = (state, cam.data.lens)
    return poses, [at for at, _ in cameras]


def verify(second_path):
    reference, cuts = sample()
    assert cuts == [1, 33]
    bpy.ops.wm.open_mainfile(filepath=str(second_path.resolve(strict=True)), load_ui=False, use_scripts=False)
    moved, cuts = sample()
    assert cuts == [1, 27] and reference.keys() == moved.keys()
    worst = 0.
    total = 0
    for frame, (pose, lens) in reference.items():
        new, new_lens = moved[frame]
        assert pose.keys() == new.keys() and abs(lens - new_lens) < .0001
        for key, matrix in pose.items():
            error = max(abs(value) for row in matrix - new[key] for value in row)
            assert error < .0001, (frame, key, error)
            worst = max(worst, error)
            total += 1
    print("GX_ACTION_MOVE", len(reference), total, worst, flush=True)


if __name__ == "__main__":
    verify(Path(sys.argv[sys.argv.index("--") + 1]))
