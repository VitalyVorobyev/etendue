use super::*;
use crate::remap::PixelCentre;
use etendue_core::radiometry::polarization::film_reflectance as reflectance;

const L: f64 = 7.0;

fn film(deg: f64) -> serde_json::Value {
    serde_json::json!({"axis_rad": deg.to_radians(), "transmittance": 0.8, "extinction": 1e4})
}

fn scene(light_film: Option<f64>, camera_film: Option<f64>) -> SceneSpec {
    let id = serde_json::json!({"rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0]});
    let mut s = serde_json::json!({
        "version": 1,
        "lights": [{
            "id": "panel", "parent": "world", "parent_se3_self": id,
            "power_w": L * core::f64::consts::PI * 4.0, "color": [1.0, 1.0, 1.0],
            "shape": {"type": "area", "size_m": [2.0, 2.0]}
        }],
        "cameras": [{
            "id": "cam", "parent": "world", "parent_se3_self": id, "resolution": [3, 3],
            "params": {
                "projection": {"type": "pinhole"}, "distortion": {"type": "none"},
                "sensor": {"type": "identity"},
                "intrinsics": {"type": "fx_fy_cx_cy", "fx": 300.0, "fy": 300.0, "cx": 1.0, "cy": 1.0, "skew": 0.0}
            }
        }],
        "targets": [{
            "id": "board", "parent": "world", "parent_se3_self": id,
            "geometry": {"type": "rectangle", "width": 0.2, "height": 0.2},
            "surface": {"white_reflectance": 0.8, "black_reflectance": 0.05,
                "cover": {"thickness_m": 0.001, "refractive_index": 1.5, "finish": {"type": "clear"}}}
        }]
    });
    if let Some(a) = light_film {
        s["lights"][0]["film"] = film(a);
    }
    if let Some(a) = camera_film {
        s["cameras"][0]["film"] = film(a);
    }
    serde_json::from_value(s).unwrap()
}

/// The middle pixel through the films: `[scattered 1, mirrored panel]` in, one number out.
fn middle(scene: &SceneSpec, tilt: f64, seen: f64, veil: f64) -> f64 {
    let canonical = CanonicalCamera::pinhole(300.0, [3, 3], PixelCentre::Integer);
    let pose = |f: &str| {
        Ok::<_, ()>(match f {
            // The panel shines along +z from just behind the camera; the target faces back.
            "panel" => Isometry3::translation(0.0, 0.0, -0.05),
            "board" => Isometry3::new(
                Vector3::new(0.0, 0.0, 0.3),
                Vector3::new(0.0, core::f64::consts::PI - tilt, 0.0),
            ),
            _ => Isometry3::identity(),
        })
    };
    let view = FilmedView::new(scene, &scene.cameras[0], &canonical, pose, |_| {
        Some([-0.1, -0.1, 0.1, 0.1])
    })
    .unwrap();
    let image = |v: f64| LinearImage {
        width: 3,
        height: 3,
        rgb: vec![v as f32; 27],
    };
    let out = view.apply(&[image(seen), image(veil)], &[0.299; 9]);
    f64::from(out.rgb[3 * 4])
}

#[test]
fn scattered_light_loses_the_films_mean() {
    // Straight on, the cover does not polarise.
    let got = middle(&scene(None, Some(20.0)), 0.0, 1.0, 0.0);
    assert!((got - 0.4 * 1.0001).abs() < 1e-5, "{got}");
    assert_eq!(middle(&scene(None, None), 0.2, 1.0, 0.0), 1.0);
    // Obliquely it passes more p light than s: a film along p passes more.
    let (s, p) = (
        middle(&scene(None, Some(90.0)), 0.9, 1.0, 0.0),
        middle(&scene(None, Some(0.0)), 0.9, 1.0, 0.0),
    );
    assert!(p > s && (p + s - 0.8 * 1.0001).abs() < 1e-5, "{p} {s}");
}

#[test]
fn a_mirrored_panel_follows_the_films() {
    let mean = 0.4 * 1.0001;
    // The render has the panel at its power after its film.
    let veil = |tilt: f64| L * mean * fresnel_reflectance(libm::cos(tilt), 1.5);
    for tilt in [0.0, 0.2] {
        let v = veil(tilt);
        // A mirror turns neither s nor p: parallel films pass 0.8², crossed ones next to nothing.
        let parallel = middle(&scene(Some(90.0), Some(90.0)), tilt, 0.0, v);
        let crossed = middle(&scene(Some(90.0), Some(0.0)), tilt, 0.0, v);
        assert!(crossed < 1e-3 * parallel, "{tilt}: {crossed} {parallel}");
        let n = Vector3::new(libm::sin(tilt), 0.0, -libm::cos(tilt));
        let ray = Vector3::z();
        let out = -(ray - n * (2.0 * ray.dot(&n)));
        let y = |_: &Vector3<f64>| Film {
            axis: Vector3::y(),
            along: 0.8,
            across: 0.8e-4,
        };
        let expected = L * reflectance(1.5, &out, &n, &y(&out), &y(&ray));
        assert!(
            (parallel / expected - 1.0).abs() < 1e-3,
            "{parallel} {expected}"
        );
    }
    // A mirror image of anything but the light is unpolarised.
    let mut dark = scene(Some(90.0), Some(0.0));
    dark.lights[0].power_w = 0.0;
    let got = middle(&dark, 0.0, 0.0, 1.0);
    assert!((got - mean).abs() < 1e-5, "{got}");
}

#[test]
fn a_mixed_mirror_is_refused() {
    let mut s = scene(Some(0.0), None);
    assert!(check(&s).is_ok());
    s.targets[0]
        .surface
        .as_mut()
        .unwrap()
        .cover
        .as_mut()
        .unwrap()
        .finish = CoverFinish::AntiGlare { lobe_fwhm_rad: 0.3 };
    assert!(check(&s).is_err());
    s.lights[0].film = None;
    assert!(check(&s).is_ok());
}
