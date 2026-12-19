"""Materials of the Blender backend (ADR 0005): the robot's, and the targets' ink and paper.

Only ``bpy``; conventions live in ``convert.py``.
"""

import math

import bpy

#: The view-layer property that picks what a camera ray does at a clear cover
#: (:func:`camera_split`), read by an Attribute node of type View Layer (absent: 0).
CAMERA_BRANCH = "etendue_camera_branch"
#: Its values: the Glass BSDF draws reflection or refraction at random (no split); the mirror
#: only, weighted by Fresnel's reflectance; the refraction only, weighted by its transmittance.
BRANCH_SAMPLED, BRANCH_MIRROR, BRANCH_REFRACTED = 0.0, 1.0, 2.0
#: The view layer that renders the mirror branch, beside the scene's own (the refraction).
VEIL_LAYER = "EtendueVeil"


def material(name, rgb, roughness=0.5):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
    bsdf.inputs["Roughness"].default_value = roughness
    return m


def principled(name, reflectance, specular=None):
    """A target state's material from the job's surface (v5): a Principled BSDF that is a grey
    Lambertian of ``reflectance`` under an optional dielectric interface, and nothing else.

    - Base Color = the diffuse reflectance (grey); Diffuse Roughness 0 (Lambert); Metallic,
      Subsurface, Transmission, Coat, Sheen, Emission and Thin Film all 0.
    - ``specular`` absent: Specular IOR Level 0, which removes the specular layer: a pure
      Lambertian surface whose albedo is the base colour.
    - ``specular`` given: IOR = its ``ior``, Specular IOR Level 0.5 (the Fresnel reflectance of
      that IOR, unscaled), Roughness = its ``roughness`` (Blender squares it into GGX α),
      multiple-scattering GGX. The diffuse base then receives what the interface transmits: its
      reflectance is the base colour times the interface's transmitted albedo (one minus its
      directional reflectance), so the surface reflects less diffusely than the base colour says
      (0.96 × base at normal incidence for n = 1.5).
    """
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    bsdf.distribution = "MULTI_GGX"
    rho = float(reflectance)
    values = {
        "Base Color": (rho, rho, rho, 1.0),
        "Diffuse Roughness": 0.0,
        "Metallic": 0.0,
        "Subsurface Weight": 0.0,
        "Transmission Weight": 0.0,
        "Coat Weight": 0.0,
        "Sheen Weight": 0.0,
        "Emission Strength": 0.0,
        "Thin Film Thickness": 0.0,
        "Specular Tint": (1.0, 1.0, 1.0, 1.0),
        "Anisotropic": 0.0,
    }
    if specular is None:
        values["Specular IOR Level"] = 0.0
    else:
        values["Specular IOR Level"] = 0.5
        values["IOR"] = float(specular["ior"])
        values["Roughness"] = float(specular["roughness"])
    for key, value in values.items():
        bsdf.inputs[key].default_value = value
    return m


def straight_specular(specular, cover_ior):
    """The specular layer of a pattern under a cover as next-event estimation must see it
    (``render.cover_light`` ``"next_event"``, :func:`cover_light_nodes`).

    The light reaches the pattern along straight lines there: a direction ω at angle θ outside
    stands for the refracted one, ω′ at θ′ (``sin θ = n sin θ′``). A Lambertian pattern does not
    care; a specular lobe ``f(ω′)`` must be met as ``g(ω) = f(ω′(ω))``. Near the normal refraction
    widens angles ``n`` times, so ``g`` is the lobe ``n`` times wider (GGX α, Blender's roughness
    squared, times ``n``) with the same peak, ``n²`` the energy: Fresnel's normal reflectance
    ``F₀`` times ``n²``, kept by changing the layer's IOR. Exact at normal view and approximate
    when the camera looks obliquely (the lobe stays centred on the refracted view's mirror). Under
    G24.3's table the black level read 1.9 % low without it (G29.1)."""
    n = float(cover_ior)
    ior = float(specular["ior"])
    f0 = ((ior - 1.0) / (ior + 1.0)) ** 2
    root = min(math.sqrt(f0) * n, 0.999)
    out = dict(specular)
    out["ior"] = (1.0 + root) / (1.0 - root) if ior >= 1.0 else (1.0 - root) / (1.0 + root)
    out["roughness"] = float(specular["roughness"]) * math.sqrt(n)
    return out


def splits_camera_rays(targets, cover_light):
    """Whether a render splits camera rays at its covers (:func:`camera_split`, ``render.py``'s
    veil layer): with ``cover_light`` ``"next_event"`` and a polished cover among the job's
    ``targets`` (a rough top has no such split: the scene's layer samples it whole)."""
    covers = [t["surface"]["cover"] for t in targets if (t.get("surface") or {}).get("cover")]
    return cover_light == "next_event" and any(float(c["roughness"]) == 0.0 for c in covers)


def camera_split(tree, glass_bsdf, ior, polished=True):
    """What a camera ray does at a face of the cover, by its view layer's :data:`CAMERA_BRANCH`
    (P29 step 1d): the Glass BSDF (:data:`BRANCH_SAMPLED`, the property absent), a mirror of
    Fresnel's reflectance ``F`` (:data:`BRANCH_MIRROR`), or the refraction weighted by ``1 − F``
    (:data:`BRANCH_REFRACTED`). A rough face (not ``polished``) is not split: the refracted
    branch is its whole Glass BSDF and the mirror branch a holdout, which adds nothing and hides
    what lies behind. Returns the output socket of the shader.

    The Glass BSDF of a polished face reflects with the probability ``F`` and refracts with
    ``1 − F``, each at unit weight: the expected radiance is ``F·L_mirror + (1 − F)·L_refracted``.
    The two branches rendered apart and summed give the same, with neither branch's variance
    from the draw: on a covered pattern under a cell's walls the mirror image (the veil) is
    40–50 % of the black level, and the draw was about 90 % of its render noise (G29.2). ``F``
    is the Fresnel node's, the unpolarised dielectric reflectance the Glass BSDF uses, at the
    shading normal; a ray meets the face from outside (the node takes ``1/n`` behind it)."""
    nodes, links = tree.nodes, tree.links
    branch = nodes.new("ShaderNodeAttribute")
    branch.attribute_type = "VIEW_LAYER"
    branch.attribute_name = CAMERA_BRANCH
    fresnel = nodes.new("ShaderNodeFresnel")
    fresnel.inputs["IOR"].default_value = float(ior)
    mirror = nodes.new("ShaderNodeBsdfGlossy")
    mirror.distribution = "GGX"
    mirror.inputs["Roughness"].default_value = 0.0
    links.new(fresnel.outputs[0], mirror.inputs["Color"])
    transmitted = nodes.new("ShaderNodeMath")
    transmitted.operation = "SUBTRACT"
    transmitted.inputs[0].default_value = 1.0
    links.new(fresnel.outputs[0], transmitted.inputs[1])
    refraction = nodes.new("ShaderNodeBsdfRefraction")
    refraction.distribution = "GGX"
    refraction.inputs["Roughness"].default_value = 0.0
    refraction.inputs["IOR"].default_value = float(ior)
    links.new(transmitted.outputs[0], refraction.inputs["Color"])

    def picks(value):
        node = nodes.new("ShaderNodeMath")
        node.operation = "COMPARE"
        links.new(branch.outputs["Fac"], node.inputs[0])
        node.inputs[1].default_value = value
        node.inputs[2].default_value = 0.25
        return node.outputs[0]

    if not polished:
        refraction, mirror = None, nodes.new("ShaderNodeHoldout")
    refracted = nodes.new("ShaderNodeMixShader")
    links.new(picks(BRANCH_REFRACTED), refracted.inputs["Factor"])
    links.new(glass_bsdf, refracted.inputs[1])
    links.new(glass_bsdf if refraction is None else refraction.outputs[0], refracted.inputs[2])
    mirrored = nodes.new("ShaderNodeMixShader")
    links.new(picks(BRANCH_MIRROR), mirrored.inputs["Factor"])
    links.new(refracted.outputs[0], mirrored.inputs[1])
    links.new(mirror.outputs[0], mirrored.inputs[2])
    return mirrored.outputs[0]


def glass(name, ior, roughness, light="caustic", side=False):
    """A clear dielectric (a cover): Glass BSDF, white, of ``ior`` and Principled-style
    ``roughness`` (squared into GGX α), multiple-scattering GGX; Fresnel reflection and
    refraction at every face, inside or out, by its facing.

    ``light`` is how light reaches what lies under it (the job's ``render.cover_light``):

    - ``"caustic"``: only through the glass, as the Glass BSDF bends it. A pattern under the
      cover is then lit along caustic paths alone (a diffuse bounce under a specular
      refraction), which next-event estimation cannot sample: unbiased, and the reference.
    - ``"next_event"``: as ``"caustic"`` for camera rays and for whatever they meet before a
      bounce on the pattern (the refraction into the pattern, the cover's mirror image of the
      scene), but the light that reaches the pattern crosses the cover in a straight line,
      weighted by what the face transmits (:func:`cover_light_nodes`), so next-event estimation
      lights the pattern through it. ``side`` marks a slab's side faces, which add the light that
      enters through them."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.clear()
    g = nodes.new("ShaderNodeBsdfGlass")
    g.distribution = "MULTI_GGX"
    g.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
    g.inputs["IOR"].default_value = float(ior)
    g.inputs["Roughness"].default_value = float(roughness)
    out = nodes.new("ShaderNodeOutputMaterial")
    if light == "caustic":
        m.node_tree.links.new(g.outputs[0], out.inputs["Surface"])
    elif light == "next_event":
        surface = cover_light_nodes(m.node_tree, g.outputs[0], float(ior), float(roughness), side)
        m.node_tree.links.new(surface, out.inputs["Surface"])
    else:
        raise ValueError(f"unknown cover light {light!r}")
    return m


def cover_light_nodes(tree, glass_bsdf, ior, roughness, side=False):
    """The cover's surface when light reaches the pattern by next-event estimation (job's
    ``render.cover_light`` ``"next_event"``; the derivation is ``docs/measurements/
    g29_1_cover_shadow.md``). Returns the output socket of the shader to use.

    Cycles carries radiance across a refraction unscaled, so inside the glass it renders the
    *basic* radiance ``L/n²``, which crossing a face conserves times Fresnel's transmittance. A
    straight path through the face cannot carry the ``1/n²`` by which refraction compresses the
    light's solid angle on the way in; it is put in the weight instead. Three cases, by the ray:

    1. **Shadow rays** (next-event estimation): a Transparent BSDF of ``T(θ)/n²`` for a ray
       from inside the slab (the pattern's), ``T(θ)`` from outside (no such ray reaches the
       pattern: it would end on it). ``T = 1 − F(θ, n)``, Fresnel's unpolarised transmittance of
       the air–glass face at the ray's angle to the cover's normal (the slab's +Z, on its sides
       too) taken as the outside angle: the straight path stands for the refracted one that
       leaves the top face of an unbounded slab towards the light. Exact for a Lambertian
       pattern; a specular layer on it needs :func:`straight_specular`.
    2. **Rays from inside the slab straight from a bounce on the pattern** (diffuse or glossy
       depth at least 1, not singular, the face seen from behind): a mirror of Fresnel's
       internal reflectance ``F(θ, 1/n)`` (total internal reflection included), the top face's
       roughness (Glossy BSDF, GGX), so the light the face returns onto the pattern, and its
       halo by the ink, are rendered as before; plus a Transparent BSDF of ``T(θ)/n²`` for the
       light that comes in, the same straight pass as the shadow rays, so a ray that reaches a
       light this way meets next-event estimation's own weight and multiple importance sampling
       stays consistent. Refraction through the top is never sampled from here: that is the
       caustic path the shadow rays replace. On the sides (``side``) the Glass BSDF takes the
       mirror's place: the light that comes in through a side, which an unbounded slab does not
       have, comes by its refraction, a caustic path sampled by the bounce alone (without it
       the pattern read 7–12 % low over the last 7 mm at 24° of tilt under G24.3's table).
       A ray after a mirror reflection in the glass (singular: a side's total internal
       reflection, say) is not met so, as next-event estimation is from the pattern: its
       straight pass would carry the light at the outside angle where the refracted light
       travels within the critical angle, and light the pattern up to 9 mm from a side that
       real light reaches within 0.7 mm (+5 % at the edge). It meets the Glass BSDF (case 3).
    3. **Every other ray** (camera rays; the refraction into the slab and the cover's mirror
       image of lights, of the world and of the scene; rays from outside after a bounce): the
       Glass BSDF, as with ``"caustic"``. A camera ray at a polished face takes the branch its
       view layer names instead (:func:`camera_split`): the veil and the transmitted view are
       rendered as two layers and summed, not drawn at random.

    Over the hemisphere the weights of case 2 integrate to ``π`` (``∫(F_int + T/n²) cos θ dω``:
    the internal diffuse reflectance is ``1 − (1 − r_e)/n²``, ``r_e`` the external one), so the
    face neither gains nor loses light. Which of the two a ray takes is drawn by Cycles in
    proportion to the weights; that draw, where both are large (total internal reflection), is
    most of what is left of the render's noise on a covered pattern."""
    nodes, links = tree.nodes, tree.links

    def op(operation, a, b):
        node = nodes.new("ShaderNodeMath")
        node.operation = operation
        for k, v in enumerate((a, b)):
            if isinstance(v, float):
                node.inputs[k].default_value = v
            else:
                links.new(v, node.inputs[k])
        return node.outputs[0]

    path = nodes.new("ShaderNodeLightPath")
    behind = nodes.new("ShaderNodeNewGeometry").outputs["Backfacing"]
    # Fresnel's node takes 1/IOR on a back face; feeding it 1/n there makes its η n either way.
    outside = nodes.new("ShaderNodeFresnel")
    links.new(op("ADD", op("MULTIPLY", behind, 1.0 / ior - ior), ior), outside.inputs["IOR"])
    # The angle to the slab's normal, its +Z in the world: the top face's own on the top.
    normal = nodes.new("ShaderNodeVectorTransform")
    normal.vector_type = "NORMAL"
    normal.convert_from = "OBJECT"
    normal.convert_to = "WORLD"
    normal.inputs[0].default_value = (0.0, 0.0, 1.0)
    unit = nodes.new("ShaderNodeVectorMath")
    unit.operation = "NORMALIZE"
    links.new(normal.outputs[0], unit.inputs[0])
    links.new(unit.outputs[0], outside.inputs["Normal"])
    transmitted = op("SUBTRACT", 1.0, outside.outputs[0])
    # The 1/n² comes in only on the way into the slab (the ray seen from inside).
    weight = op("MULTIPLY", transmitted, op("ADD", op("MULTIPLY", behind, 1.0 / ior**2 - 1.0), 1.0))

    def transparent(colour):
        node = nodes.new("ShaderNodeBsdfTransparent")
        links.new(colour, node.inputs["Color"])
        return node.outputs[0]

    inside = nodes.new("ShaderNodeFresnel")
    inside.inputs["IOR"].default_value = ior
    mirror = nodes.new("ShaderNodeBsdfGlossy")
    mirror.distribution = "MULTI_GGX"
    mirror.inputs["Roughness"].default_value = roughness
    links.new(inside.outputs[0], mirror.inputs["Color"])
    back = nodes.new("ShaderNodeAddShader")
    links.new(glass_bsdf if side else mirror.outputs[0], back.inputs[0])
    links.new(transparent(weight), back.inputs[1])

    # Camera rays: a polished face's two branches, one per view layer; a rough face whole in the
    # scene's layer and nothing in the veil's (camera_split).
    camera = nodes.new("ShaderNodeMixShader")
    links.new(path.outputs["Is Camera Ray"], camera.inputs["Factor"])
    links.new(glass_bsdf, camera.inputs[1])
    links.new(camera_split(tree, glass_bsdf, ior, roughness == 0.0), camera.inputs[2])
    first = camera.outputs[0]

    bounced = op("MINIMUM", op("ADD", path.outputs["Diffuse Depth"], path.outputs["Glossy Depth"]), 1.0)
    # Straight from the pattern: not after a mirror reflection in the glass (case 2's last rule).
    direct = op("SUBTRACT", 1.0, path.outputs["Is Singular Ray"])
    pick_back = nodes.new("ShaderNodeMixShader")
    links.new(op("MULTIPLY", op("MULTIPLY", bounced, behind), direct), pick_back.inputs["Factor"])
    links.new(first, pick_back.inputs[1])
    links.new(back.outputs[0], pick_back.inputs[2])
    pick_shadow = nodes.new("ShaderNodeMixShader")
    links.new(path.outputs["Is Shadow Ray"], pick_shadow.inputs["Factor"])
    links.new(pick_back.outputs[0], pick_shadow.inputs[1])
    links.new(transparent(weight), pick_shadow.inputs[2])
    return pick_shadow.outputs[0]
