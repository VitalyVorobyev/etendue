"""Gate G25.4's Blender scene: a flat print in front of a pinhole camera, rendered by Cycles sharp
and with its thin-lens depth of field.

    blender -b --factory-startup --python-exit-code 1 --python dof.py -- args.json

``args.json`` holds the print (``texture``, a 16-bit grey PNG of linear radiance, and its
``extent_m``), its ``distance_m`` in front of the camera (fronto-parallel, centred on the axis),
the render's ``width`` and ``height``, Cycles' ``samples`` and ``seed``, and the ``renders``: each
an EXR ``path``, the camera's ``lens_mm`` on a 36 mm wide sensor (its principal point at the image
centre) and ``dof``, null (sharp) or ``{"focus_m", "fstop"}``. Cycles' thin lens samples
a uniform disc of diameter ``lens / fstop`` at the camera's origin (the entrance pupil, ``m_p = 1``)
and focuses on the plane ``focus_m`` in front of it. The print is emissive, so each pixel is the
radiance its rays reach; nothing is lit.
"""

import json
import sys

import bpy


def main():
    argv = sys.argv[sys.argv.index("--") + 1 :]
    with open(argv[0]) as f:
        args = json.load(f)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = int(args["samples"])
    sc.cycles.seed = int(args["seed"])
    sc.cycles.use_denoising = False
    sc.cycles.use_adaptive_sampling = False
    sc.cycles.use_animated_seed = False
    sc.cycles.max_bounces = 0
    sc.render.film_transparent = False
    sc.render.resolution_x = int(args["width"])
    sc.render.resolution_y = int(args["height"])
    sc.render.resolution_percentage = 100
    sc.render.pixel_aspect_x = sc.render.pixel_aspect_y = 1.0
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.view_settings.exposure = 0.0
    sc.view_settings.gamma = 1.0
    s = sc.render.image_settings
    s.media_type = "MULTI_LAYER_IMAGE"
    s.file_format = "OPEN_EXR_MULTILAYER"
    s.color_depth = "32"
    s.exr_codec = "ZIP"
    world = bpy.data.worlds.new("g25_4")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.0
    sc.world = world

    # The print: a unit plane scaled to its extent, facing +Z, `distance_m` down the camera's -Z.
    w, h = args["extent_m"]
    bpy.ops.mesh.primitive_plane_add(size=1.0, location=(0.0, 0.0, -float(args["distance_m"])))
    plane = bpy.context.active_object
    plane.scale = (w, h, 1.0)
    image = bpy.data.images.load(args["texture"])
    image.colorspace_settings.name = "Non-Color"
    m = bpy.data.materials.new("print")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    nodes.clear()
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = image
    tex.interpolation = "Linear"
    tex.extension = "EXTEND"
    emit = nodes.new("ShaderNodeEmission")
    emit.inputs["Strength"].default_value = 1.0
    out = nodes.new("ShaderNodeOutputMaterial")
    links.new(tex.outputs["Color"], emit.inputs["Color"])
    links.new(emit.outputs["Emission"], out.inputs["Surface"])
    plane.data.materials.append(m)

    data = bpy.data.cameras.new("camera")
    data.type = "PERSP"
    data.sensor_fit = "HORIZONTAL"
    data.sensor_width = 36.0
    data.shift_x = data.shift_y = 0.0
    data.clip_start, data.clip_end = 0.01, 10.0
    cam = bpy.data.objects.new("camera", data)
    sc.collection.objects.link(cam)
    sc.camera = cam

    for r in args["renders"]:
        data.lens = float(r["lens_mm"])
        dof = r.get("dof")
        data.dof.use_dof = dof is not None
        if dof is not None:
            data.dof.focus_distance = float(dof["focus_m"])
            data.dof.aperture_fstop = float(dof["fstop"])
            data.dof.aperture_blades = 0
            data.dof.aperture_ratio = 1.0
        sc.render.filepath = r["path"]
        bpy.ops.render.render(write_still=True)
        print(f"g25_4: rendered {r['path']}", flush=True)


if __name__ == "__main__":
    main()
