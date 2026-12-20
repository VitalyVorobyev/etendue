"""The material a baked part is written with: a surface whose metalness nothing states is paint.

glTF's default metalness is 1. A material written without ``metallicFactor`` (a URDF
``<color>``), and a primitive without any material, load as bare metal, which has no diffuse
colour: the studio drew such robots black. A URDF colour describes paint, so the builder states
it: metalness 0 and a satin roughness. A part with no material at all becomes white paint.
A material the source mesh carries keeps whatever it states; only an unstated metalness (and
then an unstated roughness) is filled in.
"""

from __future__ import annotations

import numpy as np
import trimesh

PAINT_METALLIC = 0.0
PAINT_ROUGHNESS = 0.6
PAINT_ALBEDO = 0.8  # linear; white paint, not glTF's default of 1


def part_material(material, rgba: list[float] | None):
    """The part's material: the source's own (``material``), else the URDF colour ``rgba``, else
    white paint; with its metalness (and then its roughness) stated when the source states none."""
    if material is None:
        colour = rgba if rgba is not None else [PAINT_ALBEDO, PAINT_ALBEDO, PAINT_ALBEDO, 1.0]
        factor = np.clip(np.round(np.asarray(colour) * 255.0), 0, 255).astype(np.uint8)
        name = "urdf_material" if rgba is not None else "paint"
        return trimesh.visual.material.PBRMaterial(
            name=name, baseColorFactor=factor, metallicFactor=PAINT_METALLIC, roughnessFactor=PAINT_ROUGHNESS
        )
    if isinstance(material, trimesh.visual.material.PBRMaterial) and material.metallicFactor is None:
        material.metallicFactor = PAINT_METALLIC
        if material.roughnessFactor is None:
            material.roughnessFactor = PAINT_ROUGHNESS
    return material
