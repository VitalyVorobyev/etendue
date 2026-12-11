"""Emitters of the Blender backend (ADR 0005): the scene's lights, and the emissive probe spheres
of the convention gates (P4-2).

Only ``bpy``; conventions live in ``convert.py``, the meshes in ``shapes.py``.
"""

import bpy

import convert
import shapes


def light(entry):
    """The light of a job entry, and the function that turns its frame's pose into its
    ``matrix_world`` (``convert``): ``None`` for a point light, whose orientation does not matter."""
    shape = entry["shape"]
    if shape["type"] == "annulus":
        return annulus(entry), convert.mesh_emitter_matrix
    kinds = {"point": "POINT", "spot": "SPOT", "area": "AREA"}
    if shape["type"] not in kinds:
        raise ValueError(f"light {entry['id']!r}: a {shape['type']!r} light is not rendered")
    kind = kinds[shape["type"]]
    data = bpy.data.lights.new(entry["id"], kind)
    data.energy = float(entry["power_w"])
    data.color = tuple(entry["color"])
    if kind == "POINT":
        data.shadow_soft_size = float(shape.get("radius_m", 0.0))
    elif kind == "SPOT":
        data.spot_size = float(shape["cone_angle"])
        data.spot_blend = float(shape.get("blend", 0.0))
        data.shadow_soft_size = 0.0
    else:
        data.shape = "RECTANGLE"
        data.size, data.size_y = map(float, shape["size_m"])
    obj = bpy.data.objects.new(entry["id"], data)
    bpy.context.scene.collection.objects.link(obj)
    return obj, (None if kind == "POINT" else convert.emitter_matrix)


def annulus(entry):
    """The light table (job v5): a flat ring in its light's ``z = 0`` plane, an ideal Lambertian
    emitter of radiance ``entry["radiance"]`` (W/(m²·sr), times its colour) from its front face
    only, which faces the light's +Z (``shapes.annulus``). Its back face is black and does not
    emit; neither face reflects. Camera and reflection rays see it, so a glossy target mirrors it.

    Cycles takes an Emission shader's strength as radiance, so the EXR reads W/(m²·sr), as the
    laser compositor reads it (etendue-synth ``laser_render``)."""
    shape = entry["shape"]
    verts, faces = shapes.annulus(float(shape["inner_radius_m"]), float(shape["outer_radius_m"]))
    mesh = bpy.data.meshes.new(entry["id"])
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    m = bpy.data.materials.new(entry["id"])
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.clear()
    links = m.node_tree.links
    geo = nodes.new("ShaderNodeNewGeometry")
    front = nodes.new("ShaderNodeEmission")
    front.inputs["Color"].default_value = (*map(float, entry["color"]), 1.0)
    front.inputs["Strength"].default_value = float(entry["radiance"])
    back = nodes.new("ShaderNodeBsdfDiffuse")
    back.inputs["Color"].default_value = (0.0, 0.0, 0.0, 1.0)
    mix = nodes.new("ShaderNodeMixShader")
    links.new(geo.outputs["Backfacing"], mix.inputs["Fac"])
    links.new(front.outputs[0], mix.inputs[1])
    links.new(back.outputs[0], mix.inputs[2])
    out = nodes.new("ShaderNodeOutputMaterial")
    links.new(mix.outputs[0], out.inputs["Surface"])
    # Light sampling (next-event estimation) draws points on the emitting side only.
    m.cycles.emission_sampling = "FRONT"
    mesh.materials.append(m)
    obj = bpy.data.objects.new(entry["id"], mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def sphere(entry):
    """A white emitter whose radiance falls smoothly to zero at the limb:
    ``emission · (N·V)²``. Its image is a smooth blob centred on the projection of
    the sphere's centre, so an intensity-weighted centroid locates it without the
    pixel-locking bias of a hard-edged disc."""
    bpy.ops.mesh.primitive_uv_sphere_add(
        segments=48, ring_count=24, radius=float(entry["radius"]), location=tuple(entry["center"])
    )
    obj = bpy.context.object
    obj.name = entry["id"]
    m = bpy.data.materials.new(entry["id"])
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.clear()
    links = m.node_tree.links
    geo = nodes.new("ShaderNodeNewGeometry")
    dot = nodes.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    links.new(geo.outputs["Normal"], dot.inputs[0])
    links.new(geo.outputs["Incoming"], dot.inputs[1])
    square = nodes.new("ShaderNodeMath")
    square.operation = "POWER"
    square.use_clamp = False
    links.new(dot.outputs["Value"], square.inputs[0])
    square.inputs[1].default_value = 2.0
    scale = nodes.new("ShaderNodeMath")
    scale.operation = "MULTIPLY"
    links.new(square.outputs[0], scale.inputs[0])
    scale.inputs[1].default_value = float(entry["emission"])
    em = nodes.new("ShaderNodeEmission")
    em.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    links.new(scale.outputs[0], em.inputs["Strength"])
    out = nodes.new("ShaderNodeOutputMaterial")
    links.new(em.outputs[0], out.inputs[0])
    obj.data.materials.append(m)
    bpy.ops.object.shade_smooth()
    return obj
