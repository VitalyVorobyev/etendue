"""Meshes the Blender backend builds itself (job version 5): the light table's ring, a
target's cover slab and an enclosure's walls.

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


# Concentric bands the light table's ring is cut into (P29, G29.1). Cycles' light tree picks the
# triangle a light sample is drawn from by an estimate of its contribution, which is poor for a
# triangle that spans the whole ring radially: with 16 bands the noise of a target lit by the
# 125–350 mm table at 175 mm fell from 1.7 % to 0.5 % per pixel at 256 samples, bare.
ANNULUS_BANDS = 16


def annulus(inner, outer, segments=RING_SEGMENTS, bands=1):
    """A flat ring between radii ``inner < outer`` in the ``z = 0`` plane, facing +Z: ``bands``
    concentric bands of equal width, each of quads between two ``segments``-gons (the innermost a
    fan when ``inner`` is 0), sharing their vertices. Every radius is scaled by
    :func:`area_scale`, so the area is ``π(outer² − inner²)`` exactly, whatever ``segments`` and
    ``bands``."""
    if not (0.0 <= inner < outer):
        raise ValueError(f"an annulus needs 0 <= inner < outer, got {inner}, {outer}")
    if bands < 1:
        raise ValueError(f"an annulus needs at least one band, got {bands}")
    k = area_scale(segments)
    n = segments
    radii = [inner + (outer - inner) * j / bands for j in range(bands + 1)]
    verts = []
    for r in radii:
        for i in range(n):
            a = 2.0 * math.pi * i / n
            verts.append((r * k * math.cos(a), r * k * math.sin(a), 0.0))
    faces = []
    first = 0
    if inner == 0.0:
        # The centre replaces the innermost polygon, which has collapsed onto it.
        verts = [(0.0, 0.0, 0.0)] + verts[n:]
        faces = [[0, 1 + i, 1 + (i + 1) % n] for i in range(n)]
        first = 1
    for j in range(1 if inner == 0.0 else 0, bands):
        lo = first + (j - (1 if inner == 0.0 else 0)) * n
        faces += [[lo + i, lo + n + i, lo + n + (i + 1) % n, lo + (i + 1) % n] for i in range(n)]
    return verts, faces


def edge_taper(inner, outer, widths, r):
    """Relative radiance in ``[0, 1]`` at radius ``r`` of a ring between ``inner < outer`` whose
    radiance rises over ``widths = (w_in, w_out)`` from zero at each edge as a raised cosine,
    ``(1 − cos(π d / w)) / 2`` at the distance ``d ≤ w`` from the edge
    (``etendue_core::radiometry::annulus_taper::taper_profile``; ``emitters.annulus`` builds the
    same expression from shader nodes). ``0`` outside the ring."""
    if not (inner <= r <= outer):
        return 0.0

    def ramp(d, w):
        return 1.0 if w <= 0.0 or d >= w else 0.5 - 0.5 * math.cos(math.pi * d / w)

    return ramp(r - inner, widths[0]) * ramp(outer - r, widths[1])


def band_means(inner, outer, widths, bands, steps=256):
    """The area-weighted mean of :func:`edge_taper` over each of :func:`annulus`'s ``bands``
    (midpoint rule, ``steps`` radii per band). ``emitters.annulus`` gives each band a material
    whose light-sampling estimate is its mean, so that Cycles draws light samples where the ring
    emits (P29); the emission itself stays the exact profile."""
    width = (outer - inner) / bands
    means = []
    for j in range(bands):
        a = inner + j * width
        radii = [a + (i + 0.5) * width / steps for i in range(steps)]
        means.append(sum(r * edge_taper(inner, outer, widths, r) for r in radii) / sum(radii))
    return means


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


# An enclosure's faces, in the job's order.
ENCLOSURE_FACES = ("x_min", "x_max", "y_min", "y_max", "floor", "ceiling")


def enclosure(size, present):
    """The inner surfaces of an enclosure (``EnclosureSpec``) of interior ``size = (sx, sy, sz)``:
    a box over ``|x| ≤ sx/2``, ``|y| ≤ sy/2``, ``0 ≤ z ≤ sz`` (the origin at the centre of the
    floor), each face of ``present`` (six booleans in :data:`ENCLOSURE_FACES`' order) one quad
    facing **inwards**. Returns the vertices and, per quad, the face's place in that order."""
    sx, sy, sz = map(float, size)
    if not (sx > 0.0 and sy > 0.0 and sz > 0.0):
        raise ValueError(f"an enclosure needs a positive size, got {size}")
    hx, hy = 0.5 * sx, 0.5 * sy
    verts = [
        (-hx, -hy, 0.0), (hx, -hy, 0.0), (hx, hy, 0.0), (-hx, hy, 0.0),
        (-hx, -hy, sz), (hx, -hy, sz), (hx, hy, sz), (-hx, hy, sz),
    ]
    quads = [
        [0, 3, 7, 4],  # x_min, facing +X
        [1, 5, 6, 2],  # x_max, facing −X
        [0, 4, 5, 1],  # y_min, facing +Y
        [3, 2, 6, 7],  # y_max, facing −Y
        [0, 1, 2, 3],  # floor, facing +Z
        [4, 7, 6, 5],  # ceiling, facing −Z
    ]
    kept = [k for k in range(6) if present[k]]
    return verts, [quads[k] for k in kept], kept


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


INDIRECT_LED_BAND_OFFSET_M = 0.008
INDIRECT_LED_BAND_HEIGHT_M = 0.012


def indirect_annular_bowl(
    inner,
    outer,
    rise,
    wall,
    baffle,
    n_sectors=16,
    segments=128,
    bowl_rings=8,
):
    """Geometry of an indirect annular illumination station (``LightShape::IndirectAnnular``):

    1. ``reflector``: concave PTFE parabolic bowl from ``inner`` (``z = 0``) to ``outer``
       (``z = rise``), plus an optional vertical outer side wall up to ``z = rise + wall``,
       wound counter-clockwise facing inward/upward toward the target volume.
    2. ``baffle``: cylindrical matte-black inner baffle collar at ``inner`` from ``z = 0`` to
       ``z = baffle`` (with a narrow top flange), blocking direct sightlines to the cameras.
    3. ``sectors``: ``n_sectors`` recessed LED emitter strips behind the baffle collar, facing
       radially outward and downward (``+R, -Z``) onto the PTFE bowl so zero direct LED rays
       reach either the cameras or the target. Total LED emitting area matches
       ``etendue_core::radiometry::annulus::indirect_annular_led_area``.
    """
    if not (0.0 < inner < outer):
        raise ValueError(f"indirect_annular needs 0 < inner < outer, got {inner}, {outer}")
    if rise < 0.0 or wall < 0.0 or baffle < 0.0:
        raise ValueError("indirect_annular heights must be >= 0")
    if n_sectors < 1:
        raise ValueError("n_sectors must be >= 1")

    segs_per_sector = max(1, (segments + n_sectors - 1) // n_sectors)
    n = n_sectors * segs_per_sector

    # 1. PTFE bowl + side wall profile (r, z) in increasing order from inner rim up the side wall.
    profile = []
    for k in range(bowl_rings + 1):
        u = k / bowl_rings
        r = inner + (outer - inner) * u
        z = rise * (u * u)
        profile.append((r, z))
    if wall > 0.0:
        profile.append((outer, rise + wall))

    refl_verts = []
    for r, z in profile:
        for i in range(n):
            a = 2.0 * math.pi * i / n
            refl_verts.append((r * math.cos(a), r * math.sin(a), z))
    refl_faces = []
    for ring in range(len(profile) - 1):
        b0 = ring * n
        b1 = (ring + 1) * n
        for i in range(n):
            ni = (i + 1) % n
            refl_faces.append([b0 + i, b1 + i, b1 + ni, b0 + ni])

    # 2. Inner matte-black baffle cylinder + narrow outward shadow lip.
    baffle_verts = []
    baffle_faces = []
    if baffle > 0.0:
        lip_r = min(inner + 0.018, 0.5 * (inner + outer))
        b_profile = [(inner, 0.0), (inner, baffle), (lip_r, baffle)]
        for r, z in b_profile:
            for i in range(n):
                a = 2.0 * math.pi * i / n
                baffle_verts.append((r * math.cos(a), r * math.sin(a), z))
        for ring in range(len(b_profile) - 1):
            b0 = ring * n
            b1 = (ring + 1) * n
            for i in range(n):
                ni = (i + 1) % n
                baffle_faces.append([b0 + i, b0 + ni, b1 + ni, b1 + i])

    # 3. Recessed LED emitter ring angled outward and downward (+R, -Z) at 45 deg:
    # outer-upper edge (r_mid + dr, z_center + dz) -> inner-lower edge (r_mid - dr, z_center - dz),
    # wound (u0, l0, l1, u1) so the front normal points (+R, -Z) onto the PTFE bowl.
    r_mid = min(inner + INDIRECT_LED_BAND_OFFSET_M, 0.5 * (inner + outer))
    slant = INDIRECT_LED_BAND_HEIGHT_M
    half_proj = slant / math.sqrt(2.0) * 0.5
    # Ensure both edges stay inside [inner + 0.002, outer - 0.002] and z > 0.001.
    dr = min(half_proj, max(0.001, (r_mid - inner) * 0.6))
    dz = math.sqrt(max(0.0, slant * slant - (2.0 * dr) ** 2)) * 0.5
    z_center = max(dz + 0.002, min(max(baffle * 0.55, dz + 0.004), 0.030))
    r_up, z_up = r_mid + dr, z_center + dz
    r_lo, z_lo = r_mid - dr, z_center - dz
    # Area-compensate cylinder chord vs circle so total LED area equals 2*pi*r_mid*slant.
    chord_scale = (2.0 * math.pi / n) / (2.0 * math.sin(math.pi / n))
    sectors = []
    for sec in range(n_sectors):
        s_verts = []
        s_faces = []
        i0 = sec * segs_per_sector
        for j in range(segs_per_sector + 1):
            a = 2.0 * math.pi * (i0 + j) / n
            ca, sa = math.cos(a), math.sin(a)
            s_verts.append((r_up * chord_scale * ca, r_up * chord_scale * sa, z_up))
            s_verts.append((r_lo * chord_scale * ca, r_lo * chord_scale * sa, z_lo))
        for j in range(segs_per_sector):
            u0 = 2 * j
            l0 = 2 * j + 1
            u1 = 2 * (j + 1)
            l1 = 2 * (j + 1) + 1
            s_faces.append([u0, l0, l1, u1])
        sectors.append((s_verts, s_faces))

    return (refl_verts, refl_faces), (baffle_verts, baffle_faces), sectors
