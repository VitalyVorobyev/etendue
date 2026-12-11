"""Materials of the Blender backend (ADR 0005): the robot's, and the targets' ink and paper.

Only ``bpy``; conventions live in ``convert.py``.
"""

import bpy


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


def glass(name, ior, roughness):
    """A clear dielectric (a cover): Glass BSDF, white, of ``ior`` and Principled-style
    ``roughness`` (squared into GGX α), multiple-scattering GGX; Fresnel reflection and
    refraction at every face, inside or out, by its facing."""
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
    m.node_tree.links.new(g.outputs[0], out.inputs["Surface"])
    return m
