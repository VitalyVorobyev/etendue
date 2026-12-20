"""Source meshes of a robot description, read exactly as the file has them (float64, no processing).

Split out of ``build.py``: the COLLADA unit, pycollada's float64 parse and the raw scene
loader that both the baker and the G1.3 gate read the source through.
"""

from __future__ import annotations

import contextlib
import types
from pathlib import Path

import numpy as np
import trimesh
from lxml import etree


def collada_unit_meter(path: Path) -> float:
    """``<asset><unit meter>`` of a COLLADA file (1.0 if absent), read with lxml."""
    tree = etree.parse(str(path))
    unit = tree.find("{*}asset/{*}unit")
    return float(unit.get("meter", "1")) if unit is not None else 1.0


def source_unit_meter(path: Path) -> float:
    return collada_unit_meter(path) if path.suffix.lower() == ".dae" else 1.0


@contextlib.contextmanager
def collada_float64():
    """Make pycollada parse ``<float_array>`` data and node transforms as float64.

    pycollada hard-codes ``numpy.float32`` in ``collada.source`` and
    ``collada.scene``; that would quantise the source mesh before we ever
    transform it (and hide the quantisation from the G1.3 comparison). Both
    modules only use the name for parse/identity dtypes, so pointing their
    ``numpy`` at a shim whose ``float32`` is ``float64`` gives exact decimal
    parsing without touching anything else.
    """
    import collada.scene
    import collada.source

    shim = types.ModuleType("numpy_float64_for_pycollada")
    shim.__dict__.update(np.__dict__)
    shim.float32 = np.float64
    saved = (collada.source.numpy, collada.scene.numpy)
    collada.source.numpy = collada.scene.numpy = shim
    try:
        yield
    finally:
        collada.source.numpy, collada.scene.numpy = saved


def load_source_scene(path: Path) -> trimesh.Scene:
    """Load a source mesh as a Scene with NO trimesh processing.

    ``trimesh.load(..., process=False)`` does not reach the sub-meshes of the
    COLLADA loader (its scene geometries are built with ``process=True``,
    i.e. a rounding-based vertex merge at 1e-8). Build the scene from
    ``load_collada``'s raw output instead so every face corner is exactly
    the file's value.
    """
    if path.suffix.lower() != ".dae":
        mesh = trimesh.load_mesh(str(path), process=False)
        scene = trimesh.Scene()
        scene.add_geometry(mesh, geom_name=path.name, node_name=path.name)
        return scene
    from trimesh.exchange.dae import load_collada

    with collada_float64(), path.open("rb") as fh:
        loaded = load_collada(fh, resolver=trimesh.resolvers.FilePathResolver(str(path)))
    scene = trimesh.Scene()
    for name, kwargs in loaded["geometry"].items():
        scene.geometry[name] = trimesh.Trimesh(**kwargs, process=False, validate=False)
    for edge in loaded["graph"]:
        scene.graph.update(**edge)
    return scene


def source_geometries(path: Path) -> list[tuple[str, np.ndarray, trimesh.Trimesh]]:
    """(node name, node transform, geometry) for every geometry node, sorted by node."""
    scene = load_source_scene(path)
    items = []
    for node in scene.graph.nodes_geometry:
        transform, geom_name = scene.graph[node]
        items.append((str(node), np.asarray(transform, dtype=np.float64), scene.geometry[geom_name]))
    return sorted(items, key=lambda item: item[0])
