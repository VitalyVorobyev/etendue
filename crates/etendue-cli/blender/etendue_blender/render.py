"""etendue's Blender backend (ADR 0005): a thin renderer.

    $ETENDUE_BLENDER -b --factory-startup --python-exit-code 1 \\
        --python render.py -- job.json out_dir

Reads a render job written by ``etendue render`` (etendue-synth ``job``), builds
the scene once, and for every shot poses every object and renders each
requested camera: the **canonical pinhole** of ADR 0004 (square pixels,
centred principal point, no distortion), with Cycles, as multilayer linear EXR
(Combined, Depth, IndexOB; with ``laser_passes`` also Normal and Diffuse Color,
which laser images are composited from). Outputs of kind ``depth`` are laser
views, rendered with one sample: only their Depth is read. Remapping onto the
calibrated camera, exposure, noise, quantisation and the laser stripes all
happen in Rust.

Only ``bpy`` and the standard library; no camera-model math. Frame conventions
live in ``convert.py``.
"""

import json
import math
import os
import sys

import bpy
from mathutils import Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import convert  # noqa: E402
from emitters import light, sphere  # noqa: E402
from materials import material  # noqa: E402

SENSOR_WIDTH_MM = 36.0
JOB_VERSION = 4


def mat(m):
    return Matrix(m)


def setup_render(job, out_dir):
    sc = bpy.context.scene
    r = job["render"]
    sc.render.engine = "CYCLES"
    device = r.get("device", "gpu")
    if device == "gpu":
        prefs = bpy.context.preferences.addons["cycles"].preferences
        for kind in ("METAL", "OPTIX", "CUDA", "HIP", "ONEAPI"):
            try:
                prefs.compute_device_type = kind
            except TypeError:
                continue
            prefs.get_devices()
            gpus = [d for d in prefs.devices if d.type != "CPU"]
            if gpus:
                for d in prefs.devices:
                    d.use = d.type != "CPU"
                sc.cycles.device = "GPU"
                break
        else:
            sc.cycles.device = "CPU"
    else:
        sc.cycles.device = "CPU"
    sc.cycles.samples = int(r["samples"])
    sc.cycles.seed = int(r["seed"])
    sc.cycles.use_denoising = False
    sc.cycles.use_animated_seed = False
    sc.render.film_transparent = False
    sc.render.resolution_percentage = 100
    sc.render.pixel_aspect_x = sc.render.pixel_aspect_y = 1.0
    # Linear radiance out: no view transform, no look, no exposure (ADR 0005).
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = 0.0
    sc.view_settings.gamma = 1.0
    s = sc.render.image_settings
    s.media_type = "MULTI_LAYER_IMAGE"
    s.file_format = "OPEN_EXR_MULTILAYER"
    s.color_depth = "32"
    s.exr_codec = "ZIP"
    layer = sc.view_layers[0]
    layer.use_pass_z = True
    layer.use_pass_object_index = True
    if job.get("laser_passes"):
        layer.use_pass_normal = True
        layer.use_pass_diffuse_color = True
    # World: the job's ambient radiance (uniform white environment), 0 for none.
    world = bpy.data.worlds.new("etendue")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    bg.inputs["Strength"].default_value = float(r.get("ambient", 0.0))
    sc.world = world
    return sc


def import_mesh(entry, robot_material):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=entry["path"])
    new = [o for o in bpy.data.objects if o not in before]
    undo = mat(convert.GLTF_IMPORT_UNDO)
    root = bpy.data.objects.new(entry["id"], None)
    bpy.context.scene.collection.objects.link(root)
    for o in new:
        if o.type == "MESH":
            # Bake the importer's object transform, then undo its Y-up rotation.
            o.data.transform(undo @ o.matrix_world)
            o.matrix_world = Matrix.Identity(4)
            o.data.materials.clear()
            o.data.materials.append(robot_material)
            o.pass_index = int(entry.get("pass_index", 0))
            o.parent = root
        else:
            bpy.data.objects.remove(o, do_unlink=True)
    return root


def target(entry, light_mat, dark_mat):
    """A target surface in its frame: the triangles of etendue-synth's target mesh (the
    pattern calib-targets prints, on a plane or the PuzzlePole's cylinder), ink or paper.
    The base cells tile the surface without overlap and disks sit just above it, so no two
    faces are coplanar over the same area."""
    import bmesh

    bm = bmesh.new()
    verts = [bm.verts.new(p) for p in entry["positions"]]
    for tri, dark in zip(entry["triangles"], entry["dark"]):
        face = bm.faces.new([verts[i] for i in tri])
        face.material_index = 1 if dark else 0
    # Neighbouring cells share whole edges (no T-junctions); welding their corners makes the
    # surface watertight, so no ray passes between two cells. Disks are lifted 10 µm, far
    # beyond the weld distance.
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-9)
    mesh = bpy.data.meshes.new(entry["id"])
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(light_mat)
    mesh.materials.append(dark_mat)
    obj = bpy.data.objects.new(entry["id"], mesh)
    obj.pass_index = int(entry.get("pass_index", 0))
    bpy.context.scene.collection.objects.link(obj)
    return obj


def camera(entry, clip):
    data = bpy.data.cameras.new(entry["id"])
    data.type = "PERSP"
    data.sensor_fit = "HORIZONTAL"
    data.sensor_width = SENSOR_WIDTH_MM
    data.lens = convert.lens_mm(entry["focal_px"], entry["width"], SENSOR_WIDTH_MM)
    data.shift_x = data.shift_y = 0.0
    data.clip_start, data.clip_end = clip
    data.dof.use_dof = False
    obj = bpy.data.objects.new(entry["id"], data)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :]
    job_path, out_dir = argv[0], argv[1]
    with open(job_path) as f:
        job = json.load(f)
    if job.get("version") != JOB_VERSION:
        raise SystemExit(f"unsupported job version {job.get('version')} (this script reads {JOB_VERSION})")

    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = setup_render(job, out_dir)
    robot_mat = material("robot", (0.35, 0.36, 0.38), 0.45)
    light_mat = material("board_light", (0.85, 0.85, 0.85), 0.6)
    dark_mat = material("board_dark", (0.03, 0.03, 0.03), 0.6)

    posed = []  # (object, frame, needs_emitter_flip)
    for m in job.get("meshes", []):
        posed.append((import_mesh(m, robot_mat), m["frame"], False))
    for t in job.get("targets", []):
        posed.append((target(t, light_mat, dark_mat), t["frame"], False))
    for l in job.get("lights", []):
        obj, flip = light(l)
        posed.append((obj, l["frame"], flip))
    for s in job.get("spheres", []):
        sphere(s)
    clip = tuple(job["render"].get("clip", (0.01, 50.0)))
    cams = {c["id"]: (camera(c, clip), c) for c in job["cameras"]}

    samples = sc.cycles.samples
    for shot in job["shots"]:
        poses = {name: convert.from_row_major(m) for name, m in shot["poses"].items()}
        for obj, frame, flip in posed:
            pose = convert.emitter_matrix(poses[frame]) if flip else poses[frame]
            obj.matrix_world = mat(pose)
        for out in shot["outputs"]:
            obj, spec = cams[out["camera"]]
            offset = spec.get("frame_se3_self")
            offset = convert.from_row_major(offset) if offset is not None else None
            obj.matrix_world = mat(convert.camera_matrix(poses[spec["frame"]], offset))
            sc.camera = obj
            sc.render.resolution_x, sc.render.resolution_y = spec["width"], spec["height"]
            sc.render.filepath = os.path.join(out_dir, out["path"])
            sc.cycles.samples = 1 if out.get("kind") == "depth" else samples
            bpy.ops.render.render(write_still=True)
            print(f"etendue: rendered {out['path']}", flush=True)


if __name__ == "__main__":
    main()
