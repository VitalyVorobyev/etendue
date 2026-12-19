import math
import os
import sys
import types
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
# materials builds Blender materials; its pure functions need no Blender.
sys.modules.setdefault("bpy", types.ModuleType("bpy"))

from etendue_blender import materials as m  # noqa: E402


def f0(ior):
    return ((ior - 1.0) / (ior + 1.0)) ** 2


class StraightSpecularTest(unittest.TestCase):
    def test_the_lobe_is_n_times_wider_with_the_same_peak(self):
        spec = {"ior": 1.0466666666666666, "roughness": 0.3179638149772484}
        out = m.straight_specular(spec, 1.5)
        # GGX α (roughness²) n times wider; F₀ n² times larger, so the peak D·F₀ ∝ F₀/α² stays.
        self.assertAlmostEqual(out["roughness"] ** 2 / spec["roughness"] ** 2, 1.5, delta=1e-12)
        self.assertAlmostEqual(f0(out["ior"]) / f0(spec["ior"]), 1.5**2, delta=1e-12)
        self.assertGreater(out["ior"], 1.0)
        self.assertEqual(spec["ior"], 1.0466666666666666)  # the input is not changed

    def test_an_ior_below_one_stays_below(self):
        out = m.straight_specular({"ior": 0.95, "roughness": 0.2}, 1.52)
        self.assertLess(out["ior"], 1.0)
        self.assertAlmostEqual(f0(out["ior"]) / f0(0.95), 1.52**2, delta=1e-12)

    def test_a_matched_index_has_no_layer(self):
        out = m.straight_specular({"ior": 1.0, "roughness": 0.3}, 1.5)
        self.assertEqual(out["ior"], 1.0)


class SplitsCameraRaysTest(unittest.TestCase):
    @staticmethod
    def covered(roughness):
        return {"surface": {"cover": {"roughness": roughness, "ior": 1.52}}}

    def test_polished_covers_lit_by_next_event_are_split(self):
        targets = [self.covered(0.0), {"surface": None}, {}]
        self.assertTrue(m.splits_camera_rays(targets, "next_event"))

    def test_a_rough_cover_beside_a_polished_one_takes_part(self):
        self.assertTrue(m.splits_camera_rays([self.covered(0.0), self.covered(0.3)], "next_event"))

    def test_rough_covers_alone_or_the_caustic_reference_are_not_split(self):
        self.assertFalse(m.splits_camera_rays([self.covered(0.3)], "next_event"))
        self.assertFalse(m.splits_camera_rays([self.covered(0.0)], "caustic"))
        self.assertFalse(m.splits_camera_rays([{"surface": {"white_reflectance": 0.8}}], "next_event"))


if __name__ == "__main__":
    unittest.main()
