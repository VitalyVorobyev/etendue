import math
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from etendue_blender import convert as c  # noqa: E402
from etendue_blender import shapes as s  # noqa: E402


def unit(v):
    n = math.sqrt(sum(x * x for x in v))
    return [x / n for x in v]


def close(a, b, tol=1e-12):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


class ShapesTest(unittest.TestCase):
    def test_the_ring_keeps_its_area_exactly(self):
        for inner, outer, n in [(0.125, 0.35, s.RING_SEGMENTS), (0.125, 0.35, 16), (0.0, 0.2, 32)]:
            for bands in (1, 3, s.ANNULUS_BANDS):
                verts, faces = s.annulus(inner, outer, n, bands)
                want = math.pi * (outer * outer - inner * inner)
                self.assertAlmostEqual(s.area(verts, faces) / want, 1.0, delta=1e-12)

    def test_the_bands_share_their_circles(self):
        # A band's outer polygon is the next band's inner one: no seam, no overlap, every quad
        # facing +Z, each band's area that of its own annulus.
        inner, outer, n, bands = 0.125, 0.35, 64, 5
        verts, faces = s.annulus(inner, outer, n, bands)
        self.assertEqual(len(verts), (bands + 1) * n)
        self.assertEqual(len(faces), bands * n)
        width = (outer - inner) / bands
        for j in range(bands):
            band = faces[j * n : (j + 1) * n]
            a, b = inner + j * width, inner + (j + 1) * width
            self.assertAlmostEqual(s.area(verts, band) / (math.pi * (b * b - a * a)), 1.0, delta=1e-12)
            for f in band:
                self.assertTrue(close(unit(s.normal(verts, f)), [0.0, 0.0, 1.0]))
        disc_verts, disc_faces = s.annulus(0.0, 0.2, 8, 3)
        self.assertEqual(len(disc_verts), 1 + 3 * 8)
        self.assertEqual(len(disc_faces), 3 * 8)
        for f in disc_faces:
            self.assertTrue(close(unit(s.normal(disc_verts, f)), [0.0, 0.0, 1.0]))
        with self.assertRaises(ValueError):
            s.annulus(0.1, 0.2, 8, 0)

    def test_the_ring_is_close_to_its_circles(self):
        # The vertices lie a factor area_scale out; the chords' midpoints as far in.
        k = s.area_scale(s.RING_SEGMENTS)
        sag = 1.0 - k * math.cos(math.pi / s.RING_SEGMENTS)
        self.assertLess(abs(k - 1.0), 6e-5)
        self.assertLess(abs(sag), 6e-5)

    def test_the_ring_faces_plus_z_and_so_emits_along_the_lights_z(self):
        verts, faces = s.annulus(0.125, 0.35)
        for f in faces:
            self.assertTrue(close(unit(s.normal(verts, f)), [0.0, 0.0, 1.0]))
        # Posed by a light frame turned to face down (Rx(π)), it emits down: no flip of its own.
        light = c.matmul([[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0.5], [0, 0, 0, 1]], c.rot_x(math.pi))
        m = c.mesh_emitter_matrix(light)
        z = [m[i][2] for i in range(3)]
        self.assertTrue(close(z, [0.0, 0.0, -1.0]))
        self.assertIsNot(m, light)

    def test_the_edge_taper_is_a_raised_cosine(self):
        a, b, w = 0.09, 0.35, (0.1, 0.1)
        for r, want in [(0.09, 0.0), (0.14, 0.5), (0.19, 1.0), (0.25, 1.0), (0.30, 0.5), (0.35, 0.0)]:
            self.assertAlmostEqual(s.edge_taper(a, b, w, r), want, delta=1e-12)
        self.assertAlmostEqual(s.edge_taper(a, b, w, 0.115), 0.5 - 0.5 * math.cos(math.pi / 4), delta=1e-12)
        self.assertEqual(s.edge_taper(a, b, w, 0.08), 0.0)
        self.assertEqual(s.edge_taper(a, b, w, 0.36), 0.0)
        # Hard edges: uniform up to the edge.
        self.assertEqual(s.edge_taper(a, b, (0.0, 0.0), 0.09), 1.0)
        self.assertEqual(s.edge_taper(a, b, (0.0, 0.1), 0.09), 1.0)
        # Its area integral is etendue-core's closed form (annulus_taper::tapered_annulus_area).
        n = 20000
        dr = (b - a) / n
        numeric = sum(2 * math.pi * (a + (i + 0.5) * dr) * s.edge_taper(a, b, w, a + (i + 0.5) * dr) * dr for i in range(n))
        k = 0.5 - 2.0 / math.pi**2
        closed = math.pi * (b * b - a * a) - math.pi * w[0] * (a + w[0] * k) - math.pi * w[1] * (b - w[1] * k)
        self.assertAlmostEqual(numeric / closed, 1.0, delta=1e-8)

    def test_the_band_means_are_the_profile_averaged_over_area(self):
        a, b, w = 0.09, 0.35, (0.1, 0.1)
        means = s.band_means(a, b, w, 16)
        self.assertEqual(len(means), 16)
        self.assertTrue(all(0.0 < m <= 1.0 for m in means))
        # Their area-weighted sum is the tapered ring's power over the untapered one's.
        width = (b - a) / 16
        total = sum(m * ((a + (j + 1) * width) ** 2 - (a + j * width) ** 2) for j, m in enumerate(means))
        n = 200000
        dr = (b - a) / n
        numeric = sum((a + (i + 0.5) * dr) * s.edge_taper(a, b, w, a + (i + 0.5) * dr) * dr for i in range(n))
        self.assertAlmostEqual(total / (2.0 * numeric), 1.0, delta=1e-6)
        self.assertEqual(s.band_means(a, b, (0.0, 0.0), 4), [1.0, 1.0, 1.0, 1.0])

    def test_a_disc_is_a_fan(self):
        verts, faces = s.annulus(0.0, 0.1, 8)
        self.assertEqual(len(verts), 9)
        self.assertEqual(len(faces), 8)
        with self.assertRaises(ValueError):
            s.annulus(0.2, 0.1)

    def test_the_slab_is_open_below_and_faces_out(self):
        rect, t = [-0.1, -0.05, 0.1, 0.05], 0.0016
        verts, faces = s.slab(rect, t)
        normals = [unit(s.normal(verts, f)) for f in faces]
        expected = [[0, 0, 1], [0, -1, 0], [1, 0, 0], [0, 1, 0], [-1, 0, 0]]
        for n, e in zip(normals, expected):
            self.assertTrue(close(n, e), (n, e))
        # No face lies in the pattern's plane.
        for f in faces:
            self.assertFalse(all(verts[i][2] == 0.0 for i in f))
        self.assertAlmostEqual(s.area(verts, faces[:1]), 0.2 * 0.1, delta=1e-15)
        with self.assertRaises(ValueError):
            s.slab(rect, 0.0)

    def test_the_enclosure_stands_on_its_floor_and_faces_inwards(self):
        size = (1.0, 0.8, 1.2)
        verts, faces, kept = s.enclosure(size, [True] * 6)
        self.assertEqual(kept, list(range(6)))
        self.assertAlmostEqual(s.area(verts, faces), 2.0 * (0.8 + 0.96 + 1.2), delta=1e-12)
        centre = (0.0, 0.0, 0.6)
        inward = {
            "x_min": [1.0, 0.0, 0.0], "x_max": [-1.0, 0.0, 0.0], "y_min": [0.0, 1.0, 0.0],
            "y_max": [0.0, -1.0, 0.0], "floor": [0.0, 0.0, 1.0], "ceiling": [0.0, 0.0, -1.0],
        }  # fmt: skip
        for k, f in zip(kept, faces):
            n = unit(s.normal(verts, f))
            self.assertTrue(close(n, inward[s.ENCLOSURE_FACES[k]]))
            # The face lies half the size from the centre, on the side its normal points from.
            d = sum((centre[i] - verts[f[0]][i]) * n[i] for i in range(3))
            self.assertAlmostEqual(d, 0.5 * size[k // 2], delta=1e-12)
        self.assertEqual(min(v[2] for v in verts), 0.0)
        # An open face is not built.
        _, faces, kept = s.enclosure(size, [True, True, False, True, True, False])
        self.assertEqual(kept, [0, 1, 3, 4])
        self.assertEqual(len(faces), 4)
        with self.assertRaises(ValueError):
            s.enclosure((1.0, 0.0, 1.0), [True] * 6)

    def test_indirect_annular_bowl_normals_and_led_area(self):
        r_in, r_out, rise, wall, baffle = 0.157, 0.295, 0.075, 0.039, 0.071
        (r_verts, r_faces), (b_verts, b_faces), sectors = s.indirect_annular_bowl(
            r_in, r_out, rise, wall, baffle, n_sectors=16, segments=128
        )
        self.assertEqual(len(sectors), 16)
        self.assertGreater(len(b_faces), 0)
        # Reflector normals face inward (toward axis) and upward (bowl) or horizontal inward (side wall).
        for f in r_faces:
            cx = sum(r_verts[i][0] for i in f) / 4.0
            cy = sum(r_verts[i][1] for i in f) / 4.0
            nx, ny, nz = unit(s.normal(r_verts, f))
            radial = cx * nx + cy * ny
            self.assertLess(radial, 0.0)
            self.assertGreaterEqual(nz, -1e-12)
        # LED strip normals face outward (+R) and downward (-Z), so zero direct rays reach z > z_led.
        total_led_area = 0.0
        for s_verts, s_faces in sectors:
            total_led_area += s.area(s_verts, s_faces)
            for f in s_faces:
                cx = sum(s_verts[i][0] for i in f) / 4.0
                cy = sum(s_verts[i][1] for i in f) / 4.0
                nx, ny, nz = unit(s.normal(s_verts, f))
                self.assertGreater(cx * nx + cy * ny, 0.0)
                self.assertLess(nz, 0.0)
        r_led = r_in + s.INDIRECT_LED_BAND_OFFSET_M
        want_area = 2.0 * math.pi * r_led * s.INDIRECT_LED_BAND_HEIGHT_M
        self.assertAlmostEqual(total_led_area / want_area, 1.0, delta=1e-3)


if __name__ == "__main__":
    unittest.main()
