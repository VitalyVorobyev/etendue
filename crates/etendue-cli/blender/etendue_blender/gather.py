"""An enclosure's light by final gather (P29 step 1b, gate G29.2; the job's
``render.enclosure_light`` ``"final_gather"``, the default).

A matte cell lit by strips inside it lights a target through many diffuse bounces (87 at
ρ = 0.9), which a path tracer samples badly: at 256 samples the cell's own noise was 20 times the
sensor's (g28_white_cell.md). Under final gather every rendered pose takes two bakes and a frame:

1. **Coarse map** (stage ``"path"``): the walls are Lambertian, as in a brute-force render, and
   Cycles bakes the radiance each wall point sends back (the Diffuse pass, direct, indirect and
   colour: a Lambertian wall's radiance is one value per point), every bounce traced, with
   everything that stands in the cell present.
2. **Fine map** (stage ``"gather"``): one more bounce. The walls emit the coarse map and reflect
   nothing; the strips' direct light and whatever the robot, the parts and the target return are
   traced; the walls' light comes from the coarse map, whose noise the gather averages over the
   hemisphere.
3. **Frame** (stage ``"frame"``): the walls' inner faces emit the fine map and reflect nothing;
   everything else keeps its material. Light from wall to wall is in the map; from a wall to the
   robot and on to the target, from the strips to the target, and the cover's mirror image of a
   wall are traced in the frame (docs/measurements/g29_2_final_gather.md lists every path).

The outer faces of the walls stay Lambertian in every stage. Each face is cut into tiles
(``wallmap``) with a material of its own, whose emission strength is its tile's mean, for the
light tree. A laser frame reads the walls' albedo from the ``EtendueAlbedo`` AOV, as they have no
diffuse closure (etendue-synth ``images::read_exr_passes``).

**The bake surface.** Cycles bakes a texel from samples spread over it, but keeps them on the
triangle that holds the texel's centre: a texel that a triangle's edge crosses is the mean of
the part on one side, off its centre by up to a sixth of a texel (measured; on the tiles'
diagonals it biased the walls by ±0.8 % against each other in G28.2's empty cell at ρ = 0.56).
The maps are therefore baked on a separate surface, one triangle per face twice the face's size,
whose edges cross no texel of the face (:func:`wallmap.bake_triangle`), 10 µm in front of the
wall and seen by no ray but the bake's own.

Only ``bpy``, numpy (Blender's) and the standard library.
"""

import bpy
import numpy as np

import shapes
import wallmap
from materials import principled

STAGES = ("path", "gather", "frame")
ALBEDO_AOV = "EtendueAlbedo"
UV_MAP = "gather"
# How far in front of its wall the bake surface lies, metres.
BAKE_OFFSET_M = 1e-5

_STATE = {}


def walls(entry, albedo_aov=False):
    """The walls of an enclosure for final gather: each face that is not open cut into tiles,
    each tile a material that every stage switches (:func:`set_stage`), and the surface the maps
    are baked on. Returns the walls' object (posed with the enclosure's frame); the bake surface
    is its child."""
    rho = entry["reflectance"]
    verts, quads, kept = shapes.enclosure(entry["size_m"], [r is not None for r in rho])
    all_verts, all_faces, all_uvs, tile_of = [], [], [], []
    bake_verts, bake_faces, bake_uvs = [], [], []
    faces = []
    for quad, k in zip(quads, kept):
        _, _, _, lu, lv = wallmap.face_frame(verts, quad)
        grid = wallmap.face_grid((lu, lv))
        tv, tf, tuv, tindex = wallmap.tiled_quad(verts, quad, grid["tiles"])
        base = len(all_verts)
        all_verts += tv
        name = f"{entry['id']}/{shapes.ENCLOSURE_FACES[k]}"
        face = {"name": name, "grid": grid, "materials": []}
        for key in ("coarse", "fine"):
            face[key] = _image(f"{name}/{key}", grid[key])
            face[key + "/bake"] = _image(f"{name}/{key}/bake", [2 * n for n in grid[key]])
        for f, uv, (i, j) in zip(tf, tuv, tindex):
            all_faces.append([base + v for v in f])
            all_uvs.append(uv)
            tile_of.append((len(faces), j * grid["tiles"][0] + i))
        for t in range(grid["tiles"][0] * grid["tiles"][1]):
            face["materials"].append(_tile_material(f"{name}/{t}", rho[k], face, albedo_aov))
        face["bake"] = _bake_material(f"{name}/bake", rho[k], face)
        triangle, uv = wallmap.bake_triangle(verts, quad, BAKE_OFFSET_M)
        bake_faces.append([len(bake_verts), len(bake_verts) + 1, len(bake_verts) + 2])
        bake_verts += triangle
        bake_uvs.append(uv)
        faces.append(face)
    obj = _object(entry["id"], all_verts, all_faces, all_uvs, [face["materials"] for face in faces], tile_of)
    bake = _object(
        entry["id"] + "/bake",
        bake_verts,
        bake_faces,
        bake_uvs,
        [[face["bake"]] for face in faces],
        [(f, 0) for f in range(len(faces))],
    )
    bake.parent = obj
    _STATE[obj.name] = {"faces": faces, "bake": bake}
    set_stage([obj], "path")
    return obj


def _object(name, verts, faces, uvs, materials, slot_of):
    """A mesh object of ``faces``, each with its corners' ``uvs`` and the material
    ``materials[a][b]`` for its ``slot_of = (a, b)``."""
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    layer = mesh.uv_layers.new(name=UV_MAP)
    slots = {}
    for a, group in enumerate(materials):
        for b, m in enumerate(group):
            slots[(a, b)] = len(mesh.materials)
            mesh.materials.append(m)
    for poly, uv, slot in zip(mesh.polygons, uvs, slot_of):
        poly.material_index = slots[slot]
        for corner, loop in zip(uv, poly.loop_indices):
            layer.data[loop].uv = corner
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def _image(name, size):
    img = bpy.data.images.new(name, int(size[0]), int(size[1]), alpha=False, float_buffer=True)
    img.colorspace_settings.name = "Non-Color"
    return img


def _bake_material(name, rho, face):
    """The bake surface of a face: the wall's Lambertian surface, with an image node for each
    map's bake (:func:`set_stage` makes one active)."""
    m = principled(name, rho)
    for key in ("coarse", "fine"):
        tex = m.node_tree.nodes.new("ShaderNodeTexImage")
        tex.name = key
        tex.image = face[key + "/bake"]
    return m


def _tile_material(name, rho, face, albedo_aov):
    """One tile's material, with every stage's shader in it (:func:`set_stage` links one)."""
    m = principled(name, rho)
    tree = m.node_tree
    nodes, links = tree.nodes, tree.links
    lambert = nodes["Principled BSDF"]
    out = nodes["Material Output"]
    uv = nodes.new("ShaderNodeUVMap")
    uv.uv_map = UV_MAP
    for key in ("coarse", "fine"):
        tex = nodes.new("ShaderNodeTexImage")
        tex.image = face[key]
        tex.interpolation = "Linear"
        tex.extension = "EXTEND"
        links.new(uv.outputs[0], tex.inputs["Vector"])
        # The colour is the map over the tile's mean, the strength that mean (_set_emission).
        scale = nodes.new("ShaderNodeVectorMath")
        scale.name = key + "/scale"
        scale.operation = "SCALE"
        links.new(tex.outputs["Color"], scale.inputs[0])
        emission = nodes.new("ShaderNodeEmission")
        emission.name = key + "/emission"
        links.new(scale.outputs[0], emission.inputs["Color"])
    # The outer face stays Lambertian.
    side = nodes.new("ShaderNodeMixShader")
    side.name = "side"
    behind = nodes.new("ShaderNodeNewGeometry").outputs["Backfacing"]
    links.new(behind, side.inputs[0])
    links.new(lambert.outputs[0], side.inputs[2])
    links.new(side.outputs[0], out.inputs["Surface"])
    if albedo_aov:
        # ρ on the inner face, where the frame's wall has no diffuse closure; 0 behind it, whose
        # Lambertian closure is in the Diffuse Color pass.
        aov = nodes.new("ShaderNodeOutputAOV")
        aov.aov_name = ALBEDO_AOV
        front = nodes.new("ShaderNodeMath")
        front.operation = "MULTIPLY"
        front.inputs[0].default_value = float(rho)
        invert = nodes.new("ShaderNodeMath")
        invert.operation = "SUBTRACT"
        invert.inputs[0].default_value = 1.0
        links.new(behind, invert.inputs[1])
        links.new(invert.outputs[0], front.inputs[1])
        links.new(front.outputs[0], aov.inputs["Value"])
        links.new(front.outputs[0], aov.inputs["Color"])
    m.cycles.emission_sampling = "FRONT"
    return m


def set_stage(objs, stage):
    """Links each tile's inner face for ``stage`` (:data:`STAGES`): Lambertian (``"path"``),
    the coarse map's emitter (``"gather"``) or the fine map's (``"frame"``). The bake surface is
    seen by the bake alone, and not in the frame; its active image is the map a bake writes."""
    if stage not in STAGES:
        raise ValueError(f"unknown gather stage {stage!r}")
    for obj in objs:
        state = _STATE[obj.name]
        for face in state["faces"]:
            for m in face["materials"]:
                nodes = m.node_tree.nodes
                front = {
                    "path": nodes["Principled BSDF"].outputs[0],
                    "gather": nodes["coarse/emission"].outputs[0],
                    "frame": nodes["fine/emission"].outputs[0],
                }[stage]
                m.node_tree.links.new(front, nodes["side"].inputs[1])
            nodes = face["bake"].node_tree.nodes
            active = nodes["fine" if stage == "gather" else "coarse"]
            for n in nodes:
                n.select = n == active
            nodes.active = active
        bake = state["bake"]
        bake.visible_camera = stage != "frame"
        for flag in ("visible_diffuse", "visible_glossy", "visible_transmission", "visible_volume_scatter", "visible_shadow"):
            setattr(bake, flag, False)


def _take_maps(objs, key):
    """Each face's ``key`` map (``"coarse"`` or ``"fine"``) from its bake (the image's first
    quadrant, :func:`wallmap.bake_triangle`), and each tile's emitter set from it: the strength
    its tile's mean of the map, the colour the map over that mean; a tile that emits nothing has
    strength 0."""
    for obj in objs:
        for face in _STATE[obj.name]["faces"]:
            baked, image = face[key + "/bake"], face[key]
            bu, bv = baked.size
            nu, nv = image.size
            pixels = np.empty(4 * bu * bv, dtype=np.float32)
            baked.pixels.foreach_get(pixels)
            block = pixels.reshape(bv, bu, 4)[:nv, :nu].copy()
            block[:, :, 3] = 1.0
            image.pixels.foreach_set(block.ravel())
            grey = block[:, :, :3].mean(axis=2).ravel().tolist()
            means = wallmap.tile_means(grey, (nu, nv), face["grid"]["tiles"])
            for m, mean in zip(face["materials"], means):
                nodes = m.node_tree.nodes
                positive = mean > 0.0
                nodes[key + "/emission"].inputs["Strength"].default_value = mean if positive else 0.0
                nodes[key + "/scale"].inputs["Scale"].default_value = 1.0 / mean if positive else 0.0


def _bake(sc, objs, samples):
    sc.cycles.samples = int(samples)
    for o in bpy.context.view_layer.objects:
        o.select_set(False)
    bakes = [_STATE[o.name]["bake"] for o in objs]
    for o in bakes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = bakes[0]
    bpy.ops.object.bake(
        type="DIFFUSE",
        pass_filter={"DIRECT", "INDIRECT", "COLOR"},
        margin=0,
        use_clear=True,
        use_selected_to_active=False,
        target="IMAGE_TEXTURES",
    )


def gather(sc, objs, frame_samples):
    """The walls' maps for the scene as it is posed: the coarse map by brute force, the fine map
    by one gather from it, then the walls set for the frame. Bakes at
    ``wallmap.COARSE_SAMPLES`` and ``wallmap.FINE_SAMPLES`` times ``frame_samples``; the scene's
    samples are restored."""
    samples = sc.cycles.samples
    set_stage(objs, "path")
    _bake(sc, objs, wallmap.COARSE_SAMPLES * frame_samples)
    _take_maps(objs, "coarse")
    set_stage(objs, "gather")
    _bake(sc, objs, wallmap.FINE_SAMPLES * frame_samples)
    _take_maps(objs, "fine")
    set_stage(objs, "frame")
    sc.cycles.samples = samples
