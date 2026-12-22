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

Job version 5 adds photometric content: a target's surface optics (its own
materials, and a glass cover over the pattern), the annular light table, an
emissive mesh, and an enclosure's matte walls. A job with any of it, or whose ``render.photometric`` is set (an
absolute photometric render of any scene), renders with the settings of
``photometric_settings`` (caustics, no glossy blur, no clamping, deeper
bounces, every sample taken); a job without renders exactly as version 4 did.

Only ``bpy`` and the standard library; no camera-model math. Frame conventions
live in ``convert.py``, materials in ``materials.py``, lights in
``emitters.py``, the meshes it builds itself in ``shapes.py``.
"""

import json
import math
import os
import sys
import time

import bpy
from mathutils import Matrix

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import convert  # noqa: E402
import gather  # noqa: E402
import shapes  # noqa: E402
from emitters import light, sphere  # noqa: E402
import materials  # noqa: E402
from materials import glass, material, principled, straight_specular  # noqa: E402

SENSOR_WIDTH_MM = 36.0
JOB_VERSION = 5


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
        if job.get("enclosures") and final_gather(job):
            aov = layer.aovs.add()
            aov.name = gather.ALBEDO_AOV
            aov.type = "COLOR"
    # World: the job's ambient radiance (a uniform environment, white unless the job gives
    # ``ambient_color``), 0 for none.
    world = bpy.data.worlds.new("etendue")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    red, green, blue = r.get("ambient_color", (1.0, 1.0, 1.0))
    bg.inputs["Color"].default_value = (float(red), float(green), float(blue), 1.0)
    bg.inputs["Strength"].default_value = float(r.get("ambient", 0.0))
    sc.world = world
    if is_photometric(job):
        photometric_settings(sc.cycles, r.get("diffuse_bounces"))
    return sc


def is_photometric(job):
    """Whether the job is a photometric render (``render.photometric``), or has version-5
    content: a target with a surface, an emissive light, or an enclosure."""
    return (
        bool(job["render"].get("photometric"))
        or bool(job.get("enclosures"))
        or any(t.get("surface") for t in job.get("targets", []))
        or any(l.get("radiance") is not None for l in job.get("lights", []))
    )


def final_gather(job):
    """Whether the job's enclosures are lit by final gather (``render.enclosure_light``
    ``"final_gather"``, the default; ``gather.py``) rather than by brute-force path tracing
    (``"path_traced"``, the reference)."""
    mode = job["render"].get("enclosure_light", "final_gather")
    if mode not in ("final_gather", "path_traced"):
        raise ValueError(f"unknown enclosure light {mode!r}")
    return mode == "final_gather"


def photometric_settings(cycles, diffuse_bounces=None):
    """Light paths an absolute photometric render needs. A covered pattern is seen through glass
    and, with the job's ``cover_light`` ``"caustic"``, lit only through it: a diffuse bounce under
    a specular refraction is a caustic path, which Cycles traces only with refractive caustics on
    (with ``"next_event"``, ``materials.cover_light_nodes``, the light comes in through the top
    by next-event estimation instead and nothing counts it twice; the cover's internal
    reflection onto the pattern is a mirror after a diffuse bounce, a reflective caustic, 8 %
    of the paper's level under the table, and the light that comes in through the cover's sides
    a refractive one, up to 14 % at its edge at 24° of tilt). Both kinds stay on. Glossy blur and
    sample clamping bias such paths, so both are off. The bounce limits leave room for the
    light's internal reflections in the cover. Adaptive sampling (on by default) stops a pixel
    once its noise estimate falls below a threshold, so the samples asked for would be a maximum
    and the noise would stop falling with them: off, every pixel takes them all.

    Russian roulette (unbiased) ends a path with the probability ``1 − √throughput`` from the
    bounce after ``min_light_bounces``. On a covered pattern it ended the path from the ink
    (throughput 0.025) at the cover, before it reached the light, 84 % of the time, and the
    survivors carried six times the weight: four times the noise on black at 256 samples
    (G29.1). The first four bounces (camera, cover, pattern, cover) are therefore never cut.

    ``diffuse_bounces`` (the job's ``render.diffuse_bounces``, set for a scene with an enclosure)
    replaces the 8 diffuse bounces: in a cell of wall reflectance ρ a path cut after N diffuse
    bounces loses the share ρ^(N+1) of the walls' light (63 % at ρ = 0.95 and N = 8, measured:
    G28.2), so the job asks for the N that leaves 1e-4. The total limit follows it. Cycles ends
    long paths before the limit by Russian roulette (``min_light_bounces`` 0, its default), which
    is unbiased: the limit is the only truncation."""
    cycles.use_adaptive_sampling = False
    cycles.min_light_bounces = 4
    cycles.caustics_refractive = True
    cycles.caustics_reflective = True
    cycles.blur_glossy = 0.0
    cycles.sample_clamp_direct = 0.0
    cycles.sample_clamp_indirect = 0.0
    cycles.max_bounces = 32
    cycles.diffuse_bounces = 8
    cycles.glossy_bounces = 16
    cycles.transmission_bounces = 32
    cycles.transparent_max_bounces = 8
    if diffuse_bounces is not None:
        cycles.diffuse_bounces = min(int(diffuse_bounces), 1024)
        cycles.max_bounces = min(int(diffuse_bounces) + 32, 1024)


def enclosure(entry):
    """The walls of an enclosure (``job["enclosures"]``), in its frame: one inward-facing quad per
    face that is not open (``shapes.enclosure``), each a Lambertian surface of its reflectance
    (``materials.principled`` without a specular layer). The walls have no thickness and are
    equally matte seen from outside; they shade, and are lit by, everything."""
    rho = entry["reflectance"]
    verts, faces, kept = shapes.enclosure(entry["size_m"], [r is not None for r in rho])
    mesh = bpy.data.meshes.new(entry["id"])
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    for k in kept:
        mesh.materials.append(principled(f"{entry['id']}/{shapes.ENCLOSURE_FACES[k]}", rho[k]))
    for i, poly in enumerate(mesh.polygons):
        poly.material_index = i
    obj = bpy.data.objects.new(entry["id"], mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def import_mesh(entry, robot_material):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=entry["path"])
    new = [o for o in bpy.data.objects if o not in before]
    undo = mat(convert.GLTF_IMPORT_UNDO)
    root = bpy.data.objects.new(entry["id"], None)
    bpy.context.scene.collection.objects.link(root)
    # A mesh with a stated reflectance is a Lambertian surface of it.
    rho = entry.get("reflectance")
    mesh_material = robot_material if rho is None else principled(entry["id"], rho)
    for o in new:
        if o.type == "MESH":
            # Bake the importer's object transform, then undo its Y-up rotation.
            o.data.transform(undo @ o.matrix_world)
            o.matrix_world = Matrix.Identity(4)
            o.data.materials.clear()
            o.data.materials.append(mesh_material)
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


def cover(entry, light):
    """The glass cover of a target's surface (job v5), in the target's frame: a slab from the
    pattern (``z = 0``) to ``z = thickness_m`` over the target's extent, open below
    (``shapes.slab``), so the pattern closes it in optical contact. A ray in the glass meets the
    pattern's own material with no glass–air face in between: one air–glass interface, the top.
    (Under a ring grid's ink, on ``z = 0``, the paper lies 1 µm lower; the slit it leaves under
    the slab's sides is three cover thicknesses from any ink.) Its top face takes the finish's roughness; its sides are polished. It carries the target's
    object index: a camera ray that meets it sees the target."""
    c = entry["surface"]["cover"]
    verts, faces = shapes.slab(c["rect_m"], float(c["thickness_m"]))
    mesh = bpy.data.meshes.new(entry["id"] + "/cover")
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    mesh.materials.append(glass(entry["id"] + "/cover_top", c["ior"], c["roughness"], light))
    mesh.materials.append(glass(entry["id"] + "/cover_side", c["ior"], 0.0, light, side=True))
    for k, poly in enumerate(mesh.polygons):
        poly.material_index = 0 if k == 0 else 1
    obj = bpy.data.objects.new(entry["id"] + "/cover", mesh)
    obj.pass_index = int(entry.get("pass_index", 0))
    bpy.context.scene.collection.objects.link(obj)
    return obj


def target_materials(entry, light_mat, dark_mat, cover_light="next_event"):
    """The paper and ink of a target: from its surface when the job gives one (job v5), else the
    fixed board materials. Under a cover lit by next-event estimation, the specular layer is
    the one that light must meet (``materials.straight_specular``)."""
    surface = entry.get("surface")
    if not surface:
        return light_mat, dark_mat
    spec = surface.get("specular")
    if spec and surface.get("cover") and cover_light == "next_event":
        spec = straight_specular(spec, surface["cover"]["ior"])
    return (
        principled(entry["id"] + "/paper", surface["white_reflectance"], spec),
        principled(entry["id"] + "/ink", surface["black_reflectance"], spec),
    )


def hide_world_from_camera(world):
    """The world's Background strength times ``1 − camera ray × (layer is the veil's)``."""
    nt = world.node_tree
    bg = nt.nodes["Background"]
    strength = bg.inputs["Strength"].default_value

    def math(operation, a, b, c=None):
        node = nt.nodes.new("ShaderNodeMath")
        node.operation = operation
        for k, v in enumerate((a, b, c)):
            if v is None:
                continue
            if isinstance(v, float):
                node.inputs[k].default_value = v
            else:
                nt.links.new(v, node.inputs[k])
        return node.outputs[0]

    branch = nt.nodes.new("ShaderNodeAttribute")
    branch.attribute_type = "VIEW_LAYER"
    branch.attribute_name = materials.CAMERA_BRANCH
    path = nt.nodes.new("ShaderNodeLightPath")
    veil = math("COMPARE", branch.outputs["Fac"], materials.BRANCH_MIRROR, 0.25)
    hidden = math("MULTIPLY", veil, path.outputs["Is Camera Ray"])
    nt.links.new(math("MULTIPLY", math("SUBTRACT", 1.0, hidden), float(strength)), bg.inputs["Strength"])


def veil_layer(sc, covers):
    """The view layer of the covers' mirror branch (P29 step 1d, ``materials.camera_split``):
    the scene's own layer renders a camera ray at a polished cover as its refraction only,
    weighted by ``1 − F``; this one as its mirror only, weighted by ``F`` (a rough cover is the
    scene layer's whole and a holdout here), and the two Combined passes are
    summed when the EXR is read (etendue-synth ``read_exr_combined``). In this layer everything
    but the covers is a holdout and the world is black to camera rays, so a camera ray that
    meets anything else adds nothing (and still hides a cover behind it), while the mirrored ray
    sees the scene and the world as they are: Cycles applies a holdout to camera rays only, and
    the world's strength is switched off only for a camera ray in this layer (the layer's own
    sky filter would drop the world's light too). The layer writes Combined alone."""
    main = sc.view_layers[0]
    main[materials.CAMERA_BRANCH] = materials.BRANCH_REFRACTED
    rest = bpy.data.collections.new("etendue_veil_holdout")
    sc.collection.children.link(rest)
    for obj in list(sc.collection.objects):
        if obj not in covers:
            rest.objects.link(obj)
            sc.collection.objects.unlink(obj)
    veil = sc.view_layers.new(materials.VEIL_LAYER)
    veil[materials.CAMERA_BRANCH] = materials.BRANCH_MIRROR
    hide_world_from_camera(sc.world)
    veil.layer_collection.children[rest.name].holdout = True
    for flag in ("use_pass_z", "use_pass_object_index", "use_pass_normal", "use_pass_diffuse_color"):
        setattr(veil, flag, False)
    return veil


def light_groups(sc, lights):
    """Each light's part of the image as a pass of its own (job ``render.light_groups``): the
    ``i``-th light in the group ``light<i>``, the world in ``ambient``. The Combined pass stays their
    sum. Every view layer has the groups, so the covers' mirror branch is kept apart too."""
    names = [f"light{i}" for i in range(len(lights))] + ["ambient"]
    for layer in sc.view_layers:
        for name in names:
            layer.lightgroups.add(name=name)
    for name, obj in zip(names, lights):
        for part in (obj, *obj.children_recursive):
            part.lightgroup = name
    sc.world.lightgroup = "ambient"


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

    cover_light = job["render"].get("cover_light", "next_event")
    posed = []  # (object, frame, frame pose → matrix_world, or None for the pose itself)
    covers = []
    for m in job.get("meshes", []):
        posed.append((import_mesh(m, robot_mat), m["frame"], None))
    for t in job.get("targets", []):
        paper_ink = target_materials(t, light_mat, dark_mat, cover_light)
        posed.append((target(t, *paper_ink), t["frame"], None))
        if t.get("surface", {}).get("cover"):
            covers.append(cover(t, cover_light))
            posed.append((covers[-1], t["frame"], None))
    walls = []
    for e in job.get("enclosures", []):
        if final_gather(job):
            walls.append(gather.walls(e, albedo_aov=bool(job.get("laser_passes"))))
            posed.append((walls[-1], e["frame"], None))
        else:
            posed.append((enclosure(e), e["frame"], None))
    lights = []
    for l in job.get("lights", []):
        obj, to_matrix = light(l)
        lights.append(obj)
        posed.append((obj, l["frame"], to_matrix))
    for s in job.get("spheres", []):
        sphere(s)
    clip = tuple(job["render"].get("clip", (0.01, 50.0)))
    cams = {c["id"]: (camera(c, clip), c) for c in job["cameras"]}
    split = materials.splits_camera_rays(job.get("targets", []), cover_light)
    veil = veil_layer(sc, covers) if split else None

    if job["render"].get("light_groups"):
        light_groups(sc, lights)

    samples = sc.cycles.samples
    for shot in job["shots"]:
        poses = {name: convert.from_row_major(m) for name, m in shot["poses"].items()}
        for obj, frame, to_matrix in posed:
            pose = to_matrix(poses[frame]) if to_matrix else poses[frame]
            obj.matrix_world = mat(pose)
        if walls and any(out.get("kind") != "depth" for out in shot["outputs"]):
            started = time.monotonic()
            gather.gather(sc, walls, samples)
            print(f"etendue: gathered {shot['capture']} in {time.monotonic() - started:.2f} s", flush=True)
        for out in shot["outputs"]:
            obj, spec = cams[out["camera"]]
            offset = spec.get("frame_se3_self")
            offset = convert.from_row_major(offset) if offset is not None else None
            obj.matrix_world = mat(convert.camera_matrix(poses[spec["frame"]], offset))
            sc.camera = obj
            sc.render.resolution_x, sc.render.resolution_y = spec["width"], spec["height"]
            sc.render.filepath = os.path.join(out_dir, out["path"])
            sc.cycles.samples = 1 if out.get("kind") == "depth" else samples
            if veil is not None:
                veil.use = out.get("kind") != "depth"
            bpy.ops.render.render(write_still=True)
            print(f"etendue: rendered {out['path']}", flush=True)


if __name__ == "__main__":
    main()
