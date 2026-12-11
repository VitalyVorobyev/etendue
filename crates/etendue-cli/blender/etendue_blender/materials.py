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
