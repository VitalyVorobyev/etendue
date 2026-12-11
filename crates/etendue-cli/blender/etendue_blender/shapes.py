"""Meshes the Blender backend builds itself (job version 5): the light table's ring and a
target's cover slab.

Pure Python (no ``bpy``), unit-tested outside Blender. Vertices are ``(x, y, z)`` tuples in the
object's own frame, metres; faces are vertex-index lists, wound counter-clockwise seen from the
side their normal points to (Blender's front face).
"""

import math

# Segments around the light table's ring: its chords then stray at most 1 − cos(π/N) = 7.5e-5 of
# the radius from the circle (26 µm at 350 mm).
RING_SEGMENTS = 256


def area_scale(segments):
    """Radius factor that gives a regular ``segments``-gon the area of its circumscribed circle:
    ``√(2π / (N sin(2π/N)))``. The polygon's area ``(N/2) R² sin(2π/N)`` is then ``π r²``."""
    return math.sqrt(2.0 * math.pi / (segments * math.sin(2.0 * math.pi / segments)))


def annulus(inner, outer, segments=RING_SEGMENTS):
    """A flat ring between radii ``inner < outer`` in the ``z = 0`` plane, facing +Z: quads between
    two ``segments``-gons (a fan when ``inner`` is 0). Both radii are scaled by
    :func:`area_scale`, so its area is ``π(outer² − inner²)`` exactly, whatever ``segments``."""
    if not (0.0 <= inner < outer):
        raise ValueError(f"an annulus needs 0 <= inner < outer, got {inner}, {outer}")
    k = area_scale(segments)
    ring = []
    for r in (inner * k, outer * k):
        for i in range(segments):
            a = 2.0 * math.pi * i / segments
            ring.append((r * math.cos(a), r * math.sin(a), 0.0))
    n = segments
    if inner == 0.0:
        verts = [(0.0, 0.0, 0.0)] + ring[n:]
        faces = [[0, 1 + i, 1 + (i + 1) % n] for i in range(n)]
        return verts, faces
    faces = [[i, n + i, n + (i + 1) % n, (i + 1) % n] for i in range(n)]
    return ring, faces


def slab(rect, thickness):
    """A plane-parallel slab over ``rect = [x0, y0, x1, y1]`` from ``z = 0`` to ``z = thickness``,
    open at the bottom: its top (``z = thickness``, facing +Z) and its four sides (facing out). A
    pattern at ``z = 0`` closes it, in optical contact: rays inside reach the pattern with no
    glass–air face between them."""
    x0, y0, x1, y1 = map(float, rect)
    t = float(thickness)
    if not (x0 < x1 and y0 < y1 and t > 0.0):
        raise ValueError(f"a slab needs a non-empty rect and a positive thickness, got {rect}, {thickness}")
    verts = [
        (x0, y0, 0.0), (x1, y0, 0.0), (x1, y1, 0.0), (x0, y1, 0.0),
        (x0, y0, t), (x1, y0, t), (x1, y1, t), (x0, y1, t),
    ]
    faces = [
        [4, 5, 6, 7],  # top
        [0, 1, 5, 4],  # −Y
        [1, 2, 6, 5],  # +X
        [2, 3, 7, 6],  # +Y
        [3, 0, 4, 7],  # −X
    ]
    return verts, faces


def normal(verts, face):
    """The (unnormalised) normal of a planar face from its winding: Newell's method."""
    n = [0.0, 0.0, 0.0]
    for i, a in enumerate(face):
        p, q = verts[a], verts[face[(i + 1) % len(face)]]
        n[0] += (p[1] - q[1]) * (p[2] + q[2])
        n[1] += (p[2] - q[2]) * (p[0] + q[0])
        n[2] += (p[0] - q[0]) * (p[1] + q[1])
    return n


def area(verts, faces):
    """Total area of planar faces."""
    return sum(0.5 * math.sqrt(sum(c * c for c in normal(verts, f))) for f in faces)
