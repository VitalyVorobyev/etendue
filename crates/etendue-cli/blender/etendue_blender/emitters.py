"""Emitters of the Blender backend (ADR 0005): the scene's lights, and the emissive probe spheres
of the convention gates (P4-2).

Only ``bpy``; conventions live in ``convert.py``.
"""

import bpy


def light(entry):
    shape = entry["shape"]
    kinds = {"point": "POINT", "spot": "SPOT", "area": "AREA"}
    if shape["type"] not in kinds:
        # An annulus (the light table) is scene vocabulary the renderer does not draw yet.
        raise ValueError(f"light {entry['id']!r}: a {shape['type']!r} light is not rendered yet")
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
    return obj, kind != "POINT"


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
