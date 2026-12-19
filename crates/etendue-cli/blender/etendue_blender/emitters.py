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
    if shape["type"] == "indirect_annular":
        return indirect_annular(entry), convert.mesh_emitter_matrix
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
    only, which faces the light's +Z (``shapes.annulus``, in ``shapes.ANNULUS_BANDS`` bands, so that
    light sampling picks its triangles well). Its back face is black and does not
    emit; neither face reflects. Camera and reflection rays see it, so a glossy target mirrors it.

    Cycles takes an Emission shader's strength as radiance, so the EXR reads W/(m²·sr), as the
    laser compositor reads it (etendue-synth ``laser_render``).

    With ``shape["edge_taper"]`` the emission is the radiance times the raised-cosine profile of
    ``shapes.edge_taper`` at the point's radius in the ring's own frame (:func:`_taper`);
    ``entry["radiance"]`` is then that of the untapered part. Each band then has its own material:
    its strength is the radiance times the band's mean of the profile (``shapes.band_means``) and
    its colour the profile over that mean. Cycles' light tree weighs an emitter by its material's
    estimate, which takes a linked input as 1: with the profile in one material every band had the
    same weight, and the dim ramps drew as many light samples as the bright middle (noise 1.7 %
    against 1.0 % on the station's frames at 256 samples, P29)."""
    shape = entry["shape"]
    inner, outer = float(shape["inner_radius_m"]), float(shape["outer_radius_m"])
    verts, faces = shapes.annulus(inner, outer, bands=shapes.ANNULUS_BANDS)
    mesh = bpy.data.meshes.new(entry["id"])
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    taper = shape.get("edge_taper")
    widths = (float(taper["inner_width_m"]), float(taper["outer_width_m"])) if taper else (0.0, 0.0)
    if widths[0] <= 0.0 and widths[1] <= 0.0:
        mesh.materials.append(_ring_material(entry["id"], entry, float(entry["radiance"])))
    else:
        means = shapes.band_means(inner, outer, widths, shapes.ANNULUS_BANDS)
        for j, mean in enumerate(means):
            m = _ring_material(f"{entry['id']}_{j}", entry, float(entry["radiance"]) * mean)
            profile = _taper(m.node_tree, inner, outer, widths)
            scale = m.node_tree.nodes.new("ShaderNodeMath")
            scale.operation = "DIVIDE"
            m.node_tree.links.new(profile, scale.inputs[0])
            scale.inputs[1].default_value = max(mean, 1e-12)
            colour = m.node_tree.nodes.new("ShaderNodeVectorMath")
            colour.operation = "SCALE"
            colour.inputs[0].default_value = tuple(map(float, entry["color"]))
            m.node_tree.links.new(scale.outputs[0], colour.inputs["Scale"])
            m.node_tree.links.new(colour.outputs[0], m.node_tree.nodes["Emission"].inputs["Color"])
            mesh.materials.append(m)
        per_band = len(faces) // shapes.ANNULUS_BANDS
        for i, polygon in enumerate(mesh.polygons):
            polygon.material_index = i // per_band
    obj = bpy.data.objects.new(entry["id"], mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def _ring_material(name, entry, strength):
    """A ring's material: emission of ``strength`` and the entry's colour from the front face, a
    black, non-emitting back face, light samples drawn on the front only."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.clear()
    links = m.node_tree.links
    geo = nodes.new("ShaderNodeNewGeometry")
    front = nodes.new("ShaderNodeEmission")
    front.name = "Emission"
    front.inputs["Color"].default_value = (*map(float, entry["color"]), 1.0)
    front.inputs["Strength"].default_value = strength
    back = nodes.new("ShaderNodeBsdfDiffuse")
    back.inputs["Color"].default_value = (0.0, 0.0, 0.0, 1.0)
    mix = nodes.new("ShaderNodeMixShader")
    links.new(geo.outputs["Backfacing"], mix.inputs["Fac"])
    links.new(front.outputs[0], mix.inputs[1])
    links.new(back.outputs[0], mix.inputs[2])
    out = nodes.new("ShaderNodeOutputMaterial")
    links.new(mix.outputs[0], out.inputs["Surface"])
    m.cycles.emission_sampling = "FRONT"
    return m


def _taper(tree, inner, outer, widths):
    """The output socket of ``t(r)``, the profile of ``shapes.edge_taper``, ``r`` the shading
    point's distance from the object's Z axis: for each ramp of width ``w > 0``,
    ``1/2 − cos(π · clamp(d / w, 0, 1)) / 2`` with ``d`` the distance from its edge (at least one
    width is positive)."""
    nodes, links = tree.nodes, tree.links

    def math_node(operation, a, b=None, clamp=False):
        node = nodes.new("ShaderNodeMath")
        node.operation = operation
        node.use_clamp = clamp
        for socket, value in zip(node.inputs, (a, b)):
            if value is None:
                continue
            if isinstance(value, (int, float)):
                socket.default_value = float(value)
            else:
                links.new(value, socket)
        return node.outputs[0]

    coord = nodes.new("ShaderNodeTexCoord")
    xyz = nodes.new("ShaderNodeSeparateXYZ")
    links.new(coord.outputs["Object"], xyz.inputs[0])
    x, y = xyz.outputs["X"], xyz.outputs["Y"]
    r = math_node("SQRT", math_node("ADD", math_node("MULTIPLY", x, x), math_node("MULTIPLY", y, y)))
    out = None
    for width, d in (
        (widths[0], lambda: math_node("SUBTRACT", r, inner)),
        (widths[1], lambda: math_node("SUBTRACT", outer, r)),
    ):
        if width <= 0.0:
            continue
        u = math_node("DIVIDE", d(), width, clamp=True)
        cos = math_node("COSINE", math_node("MULTIPLY", u, 3.141592653589793))
        ramp = math_node("SUBTRACT", 0.5, math_node("MULTIPLY", cos, 0.5))
        out = ramp if out is None else math_node("MULTIPLY", out, ramp)
    return out


def indirect_annular(entry):
    """Indirect annular calibration station (``LightShape::IndirectAnnular``): PTFE reflector bowl
    plus outer side wall, matte-black inner baffle, and N recessed LED emitter sectors aimed
    outward/downward onto the PTFE bowl. Parented to an empty root posed at the light frame."""
    shape = entry["shape"]
    weights = shape.get("sector_weights")
    n_sectors = len(weights) if weights else 16
    if not weights:
        weights = [1.0] * n_sectors
    weight_sum = sum(float(w) for w in weights)
    if weight_sum <= 0.0:
        raise ValueError(f"light {entry['id']!r}: sector_weights sum must be > 0")

    refl, baffle, sectors = shapes.indirect_annular_bowl(
        float(shape["inner_radius_m"]),
        float(shape["outer_radius_m"]),
        float(shape["bowl_rise_m"]),
        float(shape["side_wall_height_m"]),
        float(shape["baffle_height_m"]),
        n_sectors=n_sectors,
    )

    root = bpy.data.objects.new(entry["id"], None)
    bpy.context.scene.collection.objects.link(root)

    # 1. Diffuse PTFE bowl + side wall
    refl_mesh = bpy.data.meshes.new(entry["id"] + "/reflector")
    refl_mesh.from_pydata(refl[0], [], refl[1])
    refl_mesh.update()
    refl_mat = bpy.data.materials.new(entry["id"] + "/ptfe")
    refl_mat.use_nodes = True
    r_nodes = refl_mat.node_tree.nodes
    r_nodes.clear()
    r_diff = r_nodes.new("ShaderNodeBsdfDiffuse")
    albedo = float(shape["reflector_albedo"])
    r_diff.inputs["Color"].default_value = (albedo, albedo, albedo, 1.0)
    r_diff.inputs["Roughness"].default_value = 0.0
    r_out = r_nodes.new("ShaderNodeOutputMaterial")
    refl_mat.node_tree.links.new(r_diff.outputs[0], r_out.inputs["Surface"])
    refl_mesh.materials.append(refl_mat)
    refl_obj = bpy.data.objects.new(entry["id"] + "/reflector", refl_mesh)
    refl_obj.parent = root
    bpy.context.scene.collection.objects.link(refl_obj)

    # 2. Matte-black inner baffle
    if baffle[1]:
        baf_mesh = bpy.data.meshes.new(entry["id"] + "/baffle")
        baf_mesh.from_pydata(baffle[0], [], baffle[1])
        baf_mesh.update()
        baf_mat = bpy.data.materials.new(entry["id"] + "/baffle")
        baf_mat.use_nodes = True
        b_nodes = baf_mat.node_tree.nodes
        b_nodes.clear()
        b_diff = b_nodes.new("ShaderNodeBsdfDiffuse")
        b_diff.inputs["Color"].default_value = (0.02, 0.02, 0.02, 1.0)
        b_diff.inputs["Roughness"].default_value = 0.0
        b_out = b_nodes.new("ShaderNodeOutputMaterial")
        baf_mat.node_tree.links.new(b_diff.outputs[0], b_out.inputs["Surface"])
        baf_mesh.materials.append(baf_mat)
        baf_obj = bpy.data.objects.new(entry["id"] + "/baffle", baf_mesh)
        baf_obj.parent = root
        bpy.context.scene.collection.objects.link(baf_obj)

    # 3. Recessed LED emitter sectors (front-emitting only)
    base_radiance = float(entry["radiance"])
    for idx, (s_verts, s_faces) in enumerate(sectors):
        scale = float(weights[idx]) * n_sectors / weight_sum
        s_mesh = bpy.data.meshes.new(f"{entry['id']}/led_{idx}")
        s_mesh.from_pydata(s_verts, [], s_faces)
        s_mesh.update()
        s_mat = bpy.data.materials.new(f"{entry['id']}/led_{idx}")
        s_mat.use_nodes = True
        nodes = s_mat.node_tree.nodes
        nodes.clear()
        links = s_mat.node_tree.links
        geo = nodes.new("ShaderNodeNewGeometry")
        front = nodes.new("ShaderNodeEmission")
        front.inputs["Color"].default_value = (*map(float, entry["color"]), 1.0)
        front.inputs["Strength"].default_value = base_radiance * scale
        back = nodes.new("ShaderNodeBsdfDiffuse")
        back.inputs["Color"].default_value = (0.02, 0.02, 0.02, 1.0)
        mix = nodes.new("ShaderNodeMixShader")
        links.new(geo.outputs["Backfacing"], mix.inputs["Fac"])
        links.new(front.outputs[0], mix.inputs[1])
        links.new(back.outputs[0], mix.inputs[2])
        out = nodes.new("ShaderNodeOutputMaterial")
        links.new(mix.outputs[0], out.inputs["Surface"])
        s_mat.cycles.emission_sampling = "FRONT" if scale > 0.0 else "NONE"
        s_mesh.materials.append(s_mat)
        s_obj = bpy.data.objects.new(f"{entry['id']}/led_{idx}", s_mesh)
        s_obj.parent = root
        bpy.context.scene.collection.objects.link(s_obj)

    return root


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
