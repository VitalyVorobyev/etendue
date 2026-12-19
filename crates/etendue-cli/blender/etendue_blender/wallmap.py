"""The radiance maps of an enclosure's walls under final gather (P29 step 1b, ``gather.py``).

Pure Python (no ``bpy``), unit-tested outside Blender. A wall face (one quad of
``shapes.enclosure``) carries two maps of the radiance it sends back into the cell, as images
over its own ``(u, v) ∈ [0, 1]²``: ``u`` along its first edge (vertex 0 → 1), ``v`` along its
last (vertex 0 → 3). Texel ``(i, j)`` covers ``u ∈ [i/nu, (i+1)/nu]``, ``v ∈ [j/nv, (j+1)/nv]``,
and an image's pixels are row-major from ``j = 0`` (Blender's order, bottom row first).

- The **coarse** map: the walls' radiance by brute-force path tracing (every bounce).
- The **fine** map: one more bounce, gathered from walls that emit the coarse map. Its noise is
  low, since a gather from emitting walls is sampled well, and the coarse map's noise is averaged
  over the many texels each gather sees.

Both maps have the same texels (15.6 mm). Larger coarse texels were cheaper but biased: a texel
across the lip of a cove or a fixture near a wall spreads light that stays behind the fixture
over the open wall, and the error is of the order of the texel (an empty cell within 0.4 % at
62.5 mm, a cell with cove fixtures off by −3.5 % on the ceiling and +1.7 % on a wall; 31 mm
−1.3 %, 15.6 mm −0.6 %: G29.2's record).

For light sampling the face is cut into **tiles**, each with its own material whose emission
strength is its tile's mean (``tile_means``): Cycles' light tree weighs an emitter by its
material's strength, and takes a strength read from an image as 1 (P29, G29.1).
"""

import math

# Texels per metre of the coarse map and the fine map (15.6 mm each), and tiles per metre.
COARSE_PER_M = 64
FINE_PER_M = 64
TILES_PER_M = 8

# Samples per texel of each map, per sample per pixel of the frame: at the studio's final 256,
# 1024 for each.
COARSE_SAMPLES = 4
FINE_SAMPLES = 4


def face_frame(verts, quad):
    """A rectangular face's origin (vertex 0), its ``u`` edge (0 → 1) and ``v`` edge (0 → 3) as
    vectors, and their lengths."""
    p0, p1, p3 = (verts[quad[k]] for k in (0, 1, 3))
    eu = [b - a for a, b in zip(p0, p1)]
    ev = [b - a for a, b in zip(p0, p3)]
    return p0, eu, ev, math.sqrt(sum(c * c for c in eu)), math.sqrt(sum(c * c for c in ev))


def divisions(length_m, per_m, multiple=1):
    """Divisions of an edge of ``length_m`` at about ``per_m`` per metre: at least one, and a
    multiple of ``multiple``."""
    if not (length_m > 0.0 and per_m > 0.0 and multiple >= 1):
        raise ValueError(f"divisions need a positive length, density and multiple, got {length_m}, {per_m}, {multiple}")
    blocks = max(1, math.ceil(length_m * per_m / multiple - 1e-9))
    return blocks * multiple


def face_grid(lengths, tiles_per_m=TILES_PER_M, fine_per_m=FINE_PER_M, coarse_per_m=COARSE_PER_M):
    """The tiles and both maps' texels along a face of edge ``lengths = (lu, lv)``: a dict of
    ``tiles``, ``fine`` and ``coarse``, each ``(nu, nv)``. The fine map's texels are whole
    multiples of the tiles, so that each texel lies in one tile."""
    tiles = tuple(divisions(length, tiles_per_m) for length in lengths)
    fine = tuple(divisions(length, fine_per_m, t) for length, t in zip(lengths, tiles))
    coarse = tuple(divisions(length, coarse_per_m) for length in lengths)
    return {"tiles": tiles, "fine": fine, "coarse": coarse}


def tiled_quad(verts, quad, tiles):
    """A rectangular face cut into ``tiles = (tu, tv)`` quads, wound as the face (facing its
    way). Returns the vertices, the quads, each quad's four ``(u, v)`` (per corner, in its
    winding) and its tile index ``(i, j)``."""
    p0, eu, ev, _, _ = face_frame(verts, quad)
    tu, tv = tiles
    out_verts = []
    for j in range(tv + 1):
        for i in range(tu + 1):
            u, v = i / tu, j / tv
            out_verts.append(tuple(a + u * b + v * c for a, b, c in zip(p0, eu, ev)))
    faces, uvs, index = [], [], []
    for j in range(tv):
        for i in range(tu):
            k = j * (tu + 1) + i
            faces.append([k, k + 1, k + tu + 2, k + tu + 1])
            uvs.append([(i / tu, j / tv), ((i + 1) / tu, j / tv), ((i + 1) / tu, (j + 1) / tv), (i / tu, (j + 1) / tv)])
            index.append((i, j))
    return out_verts, faces, uvs, index


def tile_means(values, size, tiles):
    """The mean of ``values`` (one per texel, row-major from ``j = 0``, ``size = (nu, nv)``) over
    each of ``tiles = (tu, tv)``: a list indexed ``j * tu + i``. A tile takes the texels whose
    centres it holds, or, smaller than a texel, the one under its own centre (the coarse map's
    texels need not align with the tiles; the fine map's do)."""
    nu, nv = size
    tu, tv = tiles
    if len(values) != nu * nv or nu < 1 or nv < 1 or tu < 1 or tv < 1:
        raise ValueError(f"{len(values)} values for {size} texels, or no tiles ({tiles})")

    def spans(n, t):
        # The texels of each tile along one edge: centre (a + 1/2)/n in [k/t, (k + 1)/t).
        out = [[] for _ in range(t)]
        for a in range(n):
            out[min(t - 1, int((a + 0.5) * t / n))].append(a)
        return [s or [min(n - 1, int((k + 0.5) * n / t))] for k, s in enumerate(out)]

    us, vs = spans(nu, tu), spans(nv, tv)
    means = []
    for j in range(tv):
        for i in range(tu):
            cells = [values[b * nu + a] for b in vs[j] for a in us[i]]
            means.append(sum(cells) / len(cells))
    return means


def bake_triangle(verts, quad, offset):
    """The surface a face's maps are baked on (``gather.py``): one triangle, ``offset`` in front
    of the face along its normal, with corners at the face's vertex 0, twice its ``u`` edge and
    twice its ``v`` edge, and ``(u, v)`` = ``(0, 0)``, ``(1, 0)``, ``(0, 1)``. The face is then
    the image's first quadrant, ``[0, 1/2]²``, and no edge of the triangle crosses one of its
    texels: Cycles keeps a texel's bake samples on the triangle that holds its centre. Returns
    the three vertices and their ``(u, v)``, wound as the face."""
    p0, eu, ev, _, _ = face_frame(verts, quad)
    n = [eu[1] * ev[2] - eu[2] * ev[1], eu[2] * ev[0] - eu[0] * ev[2], eu[0] * ev[1] - eu[1] * ev[0]]
    length = math.sqrt(sum(c * c for c in n))
    lift = [offset * c / length for c in n]
    corners = [
        tuple(a + d for a, d in zip(p0, lift)),
        tuple(a + 2.0 * b + d for a, b, d in zip(p0, eu, lift)),
        tuple(a + 2.0 * c + d for a, c, d in zip(p0, ev, lift)),
    ]
    return corners, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]
