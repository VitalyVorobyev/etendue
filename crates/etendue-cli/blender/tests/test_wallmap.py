import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from etendue_blender import shapes as s  # noqa: E402
from etendue_blender import wallmap as w  # noqa: E402


def close(a, b, tol=1e-12):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


class WallMapTest(unittest.TestCase):
    def test_divisions_cover_the_edge_in_whole_multiples(self):
        self.assertEqual(w.divisions(1.0, 16), 16)
        self.assertEqual(w.divisions(1.0, 64, 8), 64)
        self.assertEqual(w.divisions(0.3, 64, 8), 24)  # 19.2 texels, rounded up to 3 tiles of 8
        self.assertEqual(w.divisions(0.01, 16), 1)
        self.assertEqual(w.divisions(1.2, 8), 10)
        for bad in [(0.0, 16, 1), (1.0, 0, 1), (1.0, 16, 0)]:
            with self.assertRaises(ValueError):
                w.divisions(*bad)

    def test_a_metre_face_has_8_tiles_and_64_fine_texels_a_side(self):
        g = w.face_grid((1.0, 0.5))
        self.assertEqual(g["tiles"], (8, 4))
        self.assertEqual(g["fine"], (64, 32))
        self.assertEqual(g["coarse"], (64, 32))
        self.assertEqual(w.face_grid((1.0, 0.5), coarse_per_m=16)["coarse"], (16, 8))
        for n, t in zip(g["fine"], g["tiles"]):
            self.assertEqual(n % t, 0)

    def test_the_tiles_pave_each_wall_facing_inwards(self):
        size = (1.0, 0.8, 0.6)
        verts, quads, kept = s.enclosure(size, [True] * 6)
        centre = (0.0, 0.0, 0.3)
        for quad in quads:
            _, eu, ev, lu, lv = w.face_frame(verts, quad)
            self.assertAlmostEqual(sum(a * b for a, b in zip(eu, ev)), 0.0, delta=1e-15)
            tiles = (3, 2)
            tv, tf, tuv, index = w.tiled_quad(verts, quad, tiles)
            self.assertEqual(len(tf), 6)
            self.assertAlmostEqual(s.area(tv, tf), lu * lv, delta=1e-12)
            want = s.normal(verts, quad)
            for f, uv, (i, j) in zip(tf, tuv, index):
                n = s.normal(tv, f)
                cross = [n[1] * want[2] - n[2] * want[1], n[2] * want[0] - n[0] * want[2], n[0] * want[1] - n[1] * want[0]]
                self.assertTrue(close(cross, [0.0, 0.0, 0.0], 1e-12))
                self.assertGreater(sum(a * b for a, b in zip(n, want)), 0.0)
                # Every corner sits where its (u, v) says, and the (u, v) are the tile's.
                p0 = verts[quad[0]]
                for corner, (u, v) in zip(f, uv):
                    p = [a + u * b + v * c for a, b, c in zip(p0, eu, ev)]
                    self.assertTrue(close(tv[corner], p))
                self.assertTrue(close(uv[0], (i / 3, j / 2)))
                self.assertTrue(close(uv[2], ((i + 1) / 3, (j + 1) / 2)))
                # The tile faces the inside of the cell.
                mid = [sum(tv[c][k] for c in f) / 4 for k in range(3)]
                inward = [c - m for c, m in zip(centre, mid)]
                self.assertGreater(sum(a * b for a, b in zip(n, inward)), 0.0)

    def test_the_bake_triangle_holds_the_face_in_its_first_quadrant(self):
        size = (1.0, 0.8, 0.6)
        verts, quads, kept = s.enclosure(size, [True] * 6)
        offset = 1e-5
        for quad in quads:
            p0, eu, ev, lu, lv = w.face_frame(verts, quad)
            tri, uv = w.bake_triangle(verts, quad, offset)
            self.assertEqual(uv, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)])
            n = s.normal(verts, quad)
            norm = sum(c * c for c in n) ** 0.5
            unit_n = [c / norm for c in n]
            # Facing as the face, offset along its inward normal.
            m = s.normal(tri, [0, 1, 2])
            self.assertGreater(sum(a * b for a, b in zip(m, n)), 0.0)
            for corner in tri:
                d = sum((c - p) * u for c, p, u in zip(corner, p0, unit_n))
                self.assertAlmostEqual(d, offset, delta=1e-15)
            # The point of (u, v) on the triangle is the face's point of (2u, 2v): the face's four
            # corners are at (0, 0), (1/2, 0), (1/2, 1/2), (0, 1/2), inside or on the triangle.
            for k, (a, b) in zip(quad, [(0, 0), (0.5, 0), (0.5, 0.5), (0, 0.5)]):
                p = [t0 + a * (t1 - t0) + b * (t2 - t0) for t0, t1, t2 in zip(*tri)]
                want = [c + offset * u for c, u in zip(verts[k], unit_n)]
                self.assertTrue(close(p, want, 1e-12))
                self.assertLessEqual(a + b, 1.0)

    def test_tile_means_average_their_own_texels(self):
        nu, nv = 4, 6
        values = [float(10 * j + i) for j in range(nv) for i in range(nu)]
        means = w.tile_means(values, (nu, nv), (2, 3))
        # Tile (i, j) holds columns 2i, 2i + 1 and rows 2j, 2j + 1.
        for j in range(3):
            for i in range(2):
                cells = [10 * b + a for b in (2 * j, 2 * j + 1) for a in (2 * i, 2 * i + 1)]
                self.assertAlmostEqual(means[j * 2 + i], sum(cells) / 4)
        self.assertAlmostEqual(sum(means) / len(means), sum(values) / len(values))
        with self.assertRaises(ValueError):
            w.tile_means(values[1:], (nu, nv), (2, 3))

    def test_tiles_that_do_not_align_take_the_texels_whose_centres_they_hold(self):
        # 16 coarse texels under 8 tiles: two each; 4 texels under 8 tiles: the one beneath.
        values = [float(a) for a in range(16)]
        self.assertEqual(w.tile_means(values, (16, 1), (8, 1)), [0.5 + 2 * k for k in range(8)])
        self.assertEqual(w.tile_means([0.0, 1.0, 2.0, 3.0], (4, 1), (8, 1)), [0, 0, 1, 1, 2, 2, 3, 3])
        # 3 texels under 2 tiles: centres at 1/6, 1/2, 5/6; the middle one goes to the second.
        self.assertEqual(w.tile_means([3.0, 6.0, 9.0], (3, 1), (2, 1)), [3.0, 7.5])


if __name__ == "__main__":
    unittest.main()
