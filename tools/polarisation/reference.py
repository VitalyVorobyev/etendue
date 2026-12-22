"""Mitsuba 3's answer for a print under a clear cover between polarising films: the check of
etendue's films (docs/measurements/polarising_films.md).

    uv run --with mitsuba==3.9.1 --with numpy python tools/polarisation/reference.py

Reads ``scene.json`` beside it, traces it with polarised light for each pair of films in ``CASES``
and writes ``reference.json``: per case, the mean radiance in blocks of the image, and its standard
error. The films are ideal (no absorption along the axis, full extinction): Mitsuba has no other.
"""

import json
import math
from pathlib import Path

import mitsuba as mi
import numpy as np

mi.set_variant("metal_ad_mono_polarized")
T = mi.ScalarTransform4f

HERE = Path(__file__).parent
#: Axis of the film on the light and on the camera, degrees; none without a film.
CASES = [(None, None), (30, None), (None, 0), (None, 90), (30, 30), (30, 120), (0, 90), (75, 40)]
BLOCK = 10
SPP, PASSES = 512, 8


def matrix(pose):
    x, y, z, w = pose["rotation"]
    m = np.eye(4)
    m[:3, :3] = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    m[:3, 3] = pose["translation"]
    return m


def rectangle(pose, size, z, turn=0.0):
    """A rectangle of ``size`` in the plane ``z`` of a frame, facing +z, its x axis turned."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    local = np.array([[c, -s, 0, 0], [s, c, 0, 0], [0, 0, 1, z], [0, 0, 0, 1]])
    m = pose @ local @ np.diag([size[0] / 2, size[1] / 2, 1, 1])
    return {"type": "rectangle", "to_world": T(m)}


def film(pose, size, z, deg):
    # The optic axis is the rectangle's x; it is large enough that turning it covers the light.
    return {**rectangle(pose, size, z, deg), "bsdf": {"type": "polarizer"}}


def scene(doc, light_film, camera_film):
    light, camera, target = doc["lights"][0], doc["cameras"][0], doc["targets"][0]
    surface, cover = target["surface"], target["surface"]["cover"]
    panel, eye, board = (matrix(e["parent_se3_self"]) for e in (light, camera, target))
    w, h = light["shape"]["size_m"]
    size = [target["geometry"]["width"], target["geometry"]["height"]]
    k, (width, height) = camera["params"]["intrinsics"], camera["resolution"]
    parts = {
        "type": "scene",
        "integrator": {"type": "path", "max_depth": 24, "rr_depth": 24},
        "panel": {
            **rectangle(panel, [w, h], 0.0),
            "emitter": {"type": "area", "radiance": {"type": "uniform", "value": light["power_w"] / (math.pi * w * h)}},
        },
        "print": {
            **rectangle(board, size, 0.0),
            "bsdf": {"type": "diffuse", "reflectance": {"type": "uniform", "value": surface["white_reflectance"]}},
        },
        "cover": {
            **rectangle(board, size, cover["thickness_m"]),
            "bsdf": {"type": "dielectric", "int_ior": cover["refractive_index"], "ext_ior": 1.0},
        },
        # Mitsuba's camera looks along +z with x to the left and y up.
        "camera": {
            "type": "perspective",
            "fov_axis": "x",
            "fov": math.degrees(2 * math.atan(width / 2 / k["fx"])),
            "near_clip": 1e-4,
            "to_world": T(eye @ np.diag([-1.0, -1.0, 1.0, 1.0])),
            "film": {"type": "hdrfilm", "width": width, "height": height, "rfilter": {"type": "box"}},
        },
    }
    # The cover's four sides, facing out, as Blender's slab has them.
    t = cover["thickness_m"]
    for k in range(4):
        a = math.pi / 2 * k
        out, along = (size[0], size[1]) if k % 2 == 0 else (size[1], size[0])
        c, s = round(math.cos(a)), round(math.sin(a))
        # x along the side, y up, z out.
        side = np.array(
            [[-s, 0, c, c * out / 2], [c, 0, s, s * out / 2], [0, 1, 0, t / 2], [0, 0, 0, 1]], dtype=float
        )
        parts[f"side{k}"] = {**rectangle(board @ side, [along, t], 0.0), "bsdf": parts["cover"]["bsdf"]}
    if light_film is not None:
        big = 2 * math.hypot(w, h)
        # Farther than the distance a ray skips when it leaves a surface.
        parts["light_film"] = film(panel, [big, big], 5e-3, light_film)
    if camera_film is not None:
        parts["camera_film"] = film(eye, [0.02, 0.02], 1e-3, camera_film)
    return mi.load_dict(parts)


def blocks(image):
    h, w = image.shape
    return image.reshape(h // BLOCK, BLOCK, w // BLOCK, BLOCK).mean((1, 3))


def main():
    doc = json.loads((HERE / "scene.json").read_text())
    out = {"mitsuba": mi.__version__, "block": BLOCK, "cases": []}
    for light_film, camera_film in CASES:
        s = scene(doc, light_film, camera_film)
        runs = []
        for seed in range(PASSES):
            # The first plane is the radiance.
            image = np.array(mi.render(s, spp=SPP, seed=seed))
            runs.append(blocks(image[..., 0]))
        runs = np.array(runs)
        mean, error = runs.mean(0), runs.std(0, ddof=1) / math.sqrt(PASSES)
        print(light_film, camera_film, mean.max(), mean.mean(), flush=True)
        out["cases"].append(
            {
                "light_film": light_film,
                "camera_film": camera_film,
                "mean": np.round(mean, 6).tolist(),
                "error": np.round(error, 7).tolist(),
            }
        )
    (HERE / "reference.json").write_text(json.dumps(out))


if __name__ == "__main__":
    main()
