//! A camera's image blur previewed without rendering (P29 step 3a): the blur over the image of a
//! target's plane, the kernel at one pixel, and the line of best focus, for the studio to draw
//! while the blur settings and the poses change.
//!
//! The math is `etendue-synth`'s `blur::BlurCamera` (which takes the footprint from
//! `etendue-optics`): the camera projects with its calibrated model and blurs with its optics, and
//! the plane is the one the render blurs a flat target's paper on (exact, its pupil filled as a
//! Lambertian surface fills it). This module only resolves the settings and marshals.

use std::collections::BTreeMap;

use etendue_scene::{OpticsSpec, SceneSpec};
use etendue_synth::blur::{BlurCamera, BlurSurface, kernel_outline};
use etendue_synth::job::flat_half_size_m;
use etendue_synth::photometry::CameraBlur;
use nalgebra::{Isometry3, Point2};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use crate::{Error, EtendueScene, Result, Session, iso3_from_wire, js_error, json_text, parse};

/// Values before the nodes in [`Session::blur_field`]'s array: `nx, ny, width, height,
/// gaussian_sigma_px`.
pub const BLUR_FIELD_HEADER: usize = 5;

/// Values per node in [`Session::blur_field`]'s array: `sxx, sxy, syy, dx, dy, flags`.
pub const BLUR_FIELD_STRIDE: usize = 6;

/// The most nodes [`Session::blur_field`] takes (512 × 512).
pub const MAX_BLUR_FIELD_NODES: usize = 512 * 512;

/// A node's flag: the pixel sees the plane in front of the camera and the defocus model takes
/// the point; its values are set.
pub const BLUR_ON_PLANE: f64 = 1.0;

/// A node's flag: as [`BLUR_ON_PLANE`], and the point lies on the target's paper.
pub const BLUR_ON_TARGET: f64 = 3.0;

/// Points of the kernel's outline ([`BlurKernel`]).
pub const KERNEL_OUTLINE_POINTS: u32 = 64;

/// Points of the focus line ([`Session::blur_focus_line`]).
pub const FOCUS_LINE_POINTS: usize = 33;

/// The optics of each camera of `scene` that has them, by id: what the session keeps of them,
/// since its resolved scene drops them.
pub(crate) fn camera_optics(scene: &SceneSpec) -> BTreeMap<String, OpticsSpec> {
    scene
        .cameras
        .iter()
        .filter_map(|c| Some((c.id.clone(), c.optics.clone()?)))
        .collect()
}

/// What a blur preview takes beyond the scene: the photometric document's entry for the camera
/// in its `blur` map, its wavelength, and its `optics` entry for a camera whose scene gives none.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlurPreview {
    /// The wavelength the scene is lit at (the photometric document's `wavelength_nm`), nm.
    pub wavelength_nm: f64,
    /// The camera's blur (the photometric document's `blur.<camera>`).
    pub blur: CameraBlur,
    /// The camera's optics when its scene gives none (the photometric document's
    /// `optics.<camera>`).
    #[serde(default)]
    pub optics: Option<OpticsSpec>,
}

/// One camera looking at one target, as the session's blur previews take them: a camera id and
/// its projection frame in the world (as baked), a target id and its frame in the world.
pub type BlurView<'a> = ((&'a str, Isometry3<f64>), (&'a str, Isometry3<f64>));

/// The blur at one pixel. See [`Session::blur_kernel`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BlurKernel {
    /// The pixel asked for.
    pub pixel: [f64; 2],
    /// The σ of the blur's Gaussian part (diffraction and the floor, without the pixel), px.
    pub gaussian_sigma_px: f64,
    /// The defocus PSF, if the pixel sees the plane.
    pub psf: Option<KernelPsf>,
}

/// The defocus PSF at a pixel. See [`Session::blur_kernel`].
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct KernelPsf {
    /// The point the pixel sees on the plane, in the world (m).
    pub point_world_m: [f64; 3],
    /// Whether the point lies on the target's paper.
    pub on_target: bool,
    /// The defocus footprint's covariance `[xx, xy, yy]`, px².
    pub covariance_px2: [f64; 3],
    /// Its centroid minus the pixel, px.
    pub centroid_px: [f64; 2],
    /// The part of the centroid's offset that the pupil's uneven fill gives, px.
    pub fill_px: [f64; 2],
    /// `√(tr Σ / 2 + σ_g²)`: the σ of the whole PSF the render applies (defocus and the Gaussian
    /// part, without the pixel), px.
    pub sigma_px: f64,
    /// The rim of the kernel's footprint, [`KERNEL_OUTLINE_POINTS`] points around it, as offsets
    /// from the pixel, px.
    pub outline_px: Vec<[f64; 2]>,
}

/// A blur camera on its plane, and its Gaussian σ.
struct Setup {
    camera: BlurCamera,
    surface: BlurSurface,
    gaussian_sigma_px: f64,
}

impl Session {
    fn blur_setup(&self, view: BlurView<'_>, preview: &BlurPreview) -> Result<Setup> {
        let ((camera_id, world_se3_camera), (target_id, world_se3_target)) = view;
        let spec = &self.scene.cameras[self.camera_index(camera_id)?];
        let input = |e: etendue_synth::Error| Error::Input(e.to_string());
        let own = self.optics.get(camera_id).or(preview.optics.as_ref());
        let optics_spec = preview.blur.optics_for(camera_id, own).map_err(input)?;
        let wavelength = preview.wavelength_nm;
        if !(wavelength.is_finite() && wavelength > 0.0) {
            return Err(Error::Input(format!(
                "the wavelength must be positive, got {wavelength} nm"
            )));
        }
        let k = &spec.params.intrinsics;
        let optics = etendue_core::from_scene::camera_optics(optics_spec, [k.cx, k.cy])
            .map_err(|e| Error::Input(format!("camera `{camera_id}`'s blur optics: {e}")))?;
        let [w, h] = spec.resolution;
        let camera = BlurCamera::new(optics, &spec.params, w, h)
            .map_err(|e| Error::Input(format!("camera `{camera_id}`'s blur: {e}")))?;
        let half_size_m = flat_half_size_m(self.target(target_id)?, None)
            .map_err(input)?
            .ok_or_else(|| Error::Input(format!("target `{target_id}` is not flat")))?;
        let surface = BlurSurface {
            camera_se3_surface: world_se3_camera.inverse() * world_se3_target,
            half_size_m,
        };
        let gaussian_sigma_px =
            camera.gaussian_sigma_px(wavelength * 1e-9, preview.blur.floor_sigma_px);
        Ok(Setup {
            camera,
            surface,
            gaussian_sigma_px,
        })
    }

    /// The blur of camera `view.0` over its image of target `view.1`'s plane, on an `nx × ny`
    /// grid of pixels.
    ///
    /// The array is [`BLUR_FIELD_HEADER`] values, `[nx, ny, width, height, gaussian_sigma_px]`,
    /// then [`BLUR_FIELD_STRIDE`] per node, row by row (`j` over `ny`, then `i` over `nx`):
    /// `[sxx, sxy, syy, dx, dy, flags]`. Node `(i, j)` is pixel
    /// `(i · (width − 1) / (nx − 1), j · (height − 1) / (ny − 1))` (the centre for a count of
    /// 1; pixel centres at integers). `sxx, sxy, syy` (px²) are the defocus footprint's
    /// covariance and `dx, dy` (px) its centroid's offset from the pixel, of the point the pixel's
    /// ray meets on the target's plane (unbounded), the pupil filled as a Lambertian surface fills
    /// it, exactly as the render blurs the target's paper. `flags` is [`BLUR_ON_TARGET`] where
    /// that point is on the target's paper, [`BLUR_ON_PLANE`] elsewhere on the plane, and 0 where
    /// the pixel does not see the plane in front of the camera or the point forms no image (the
    /// five values are then NaN). The whole PSF is the footprint convolved with an isotropic
    /// Gaussian of σ `gaussian_sigma_px` (diffraction and the floor); a detector also sees the
    /// pixel's `1/12` px².
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for an unknown camera or target, a target that is not flat, a grid with
    /// no node or more than [`MAX_BLUR_FIELD_NODES`], or settings that give no blur optics (see
    /// `CameraBlur::optics_for`) or invalid ones.
    pub fn blur_field(
        &self,
        view: BlurView<'_>,
        preview: &BlurPreview,
        [nx, ny]: [u32; 2],
    ) -> Result<Vec<f64>> {
        let nodes = nx as usize * ny as usize;
        if nodes == 0 || nodes > MAX_BLUR_FIELD_NODES {
            return Err(Error::Input(format!(
                "a blur field of {nx} × {ny} nodes: 1 to {MAX_BLUR_FIELD_NODES} nodes"
            )));
        }
        let setup = self.blur_setup(view, preview)?;
        let [w, h] = setup.camera.size();
        let at = |i: u32, n: u32, size: u32| {
            let last = f64::from(size.max(1) - 1);
            if n == 1 {
                0.5 * last
            } else {
                f64::from(i) * last / f64::from(n - 1)
            }
        };
        let mut out = Vec::with_capacity(BLUR_FIELD_HEADER + BLUR_FIELD_STRIDE * nodes);
        out.extend_from_slice(&[
            f64::from(nx),
            f64::from(ny),
            f64::from(w),
            f64::from(h),
            setup.gaussian_sigma_px,
        ]);
        for j in 0..ny {
            let y = at(j, ny, h);
            for i in 0..nx {
                let px = Point2::new(at(i, nx, w), y);
                match setup.camera.psf_on_surface(&px, &setup.surface) {
                    Some(psf) => {
                        let [a, b, d] = psf.covariance_px2;
                        let [cx, cy] = psf.centroid_px;
                        let flag = if psf.in_bounds {
                            BLUR_ON_TARGET
                        } else {
                            BLUR_ON_PLANE
                        };
                        out.extend_from_slice(&[a, b, d, cx, cy, flag]);
                    }
                    None => out.extend_from_slice(&[
                        f64::NAN,
                        f64::NAN,
                        f64::NAN,
                        f64::NAN,
                        f64::NAN,
                        0.0,
                    ]),
                }
            }
        }
        Ok(out)
    }

    /// The blur at pixel `pixel` of camera `view.0`, on target `view.1`'s plane, as
    /// [`Session::blur_field`] gives it at a node, with the footprint's fill offset, the whole
    /// PSF's σ and the outline of the kernel the render draws (the projective disc the moments
    /// give: `etendue_synth::blur::kernel_outline`).
    ///
    /// # Errors
    ///
    /// As [`Session::blur_field`].
    pub fn blur_kernel(
        &self,
        view: BlurView<'_>,
        preview: &BlurPreview,
        pixel: [f64; 2],
    ) -> Result<BlurKernel> {
        let world_se3_camera = view.0.1;
        let setup = self.blur_setup(view, preview)?;
        let g = setup.gaussian_sigma_px;
        let psf = setup
            .camera
            .psf_on_surface(&Point2::new(pixel[0], pixel[1]), &setup.surface)
            .map(|p| {
                let c = p.covariance_px2;
                let world = world_se3_camera * p.point;
                KernelPsf {
                    point_world_m: [world.x, world.y, world.z],
                    on_target: p.in_bounds,
                    covariance_px2: c,
                    centroid_px: p.centroid_px,
                    fill_px: p.fill_px,
                    sigma_px: (0.5 * (c[0] + c[2]) + g * g).sqrt(),
                    outline_px: kernel_outline(c, p.centroid_px, p.fill_px, KERNEL_OUTLINE_POINTS),
                }
            });
        Ok(BlurKernel {
            pixel,
            gaussian_sigma_px: g,
            psf,
        })
    }

    /// Where camera `view.0`'s plane of best focus crosses target `view.1`'s plane (unbounded),
    /// as the camera images it: [`FOCUS_LINE_POINTS`] pixels `[u0, v0, u1, v1, …]` from one edge
    /// of the image to the other (a distorting model's curve is followed); empty when the line
    /// does not cross the image in front of the camera. The defocus vanishes along it.
    ///
    /// # Errors
    ///
    /// As [`Session::blur_field`].
    pub fn blur_focus_line(&self, view: BlurView<'_>, preview: &BlurPreview) -> Result<Vec<f64>> {
        let setup = self.blur_setup(view, preview)?;
        Ok(setup
            .camera
            .focus_line(&setup.surface, FOCUS_LINE_POINTS)
            .iter()
            .flat_map(|p| [p.x, p.y])
            .collect())
    }
}

/// The view and settings of a JS call.
fn js_view<'a>(
    camera_id: &'a str,
    world_se3_camera: &[f64],
    target_id: &'a str,
    world_se3_target: &[f64],
    settings_json: &str,
) -> Result<(BlurView<'a>, BlurPreview)> {
    Ok((
        (
            (camera_id, iso3_from_wire(world_se3_camera)?),
            (target_id, iso3_from_wire(world_se3_target)?),
        ),
        parse("blur settings", settings_json)?,
    ))
}

#[wasm_bindgen]
impl EtendueScene {
    /// The blur of a camera over its image of a target's plane on an `nx × ny` grid, as a
    /// `Float64Array` (layout in [`Session::blur_field`]); poses are `[qx, qy, qz, qw, tx, ty,
    /// tz]` (the camera's projection frame, as baked), `settings_json` a [`BlurPreview`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind`.
    #[wasm_bindgen(js_name = blurField)]
    #[allow(clippy::too_many_arguments)]
    pub fn blur_field(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
        settings_json: &str,
        nx: u32,
        ny: u32,
    ) -> std::result::Result<Vec<f64>, JsValue> {
        let run = || {
            let (view, preview) = js_view(
                camera_id,
                world_se3_camera,
                target_id,
                world_se3_target,
                settings_json,
            )?;
            self.inner.blur_field(view, &preview, [nx, ny])
        };
        run().map_err(|e| js_error(&e))
    }

    /// The blur at pixel `(u, v)` of a camera on a target's plane, as JSON text (a
    /// [`BlurKernel`]); arguments as [`EtendueScene::blur_field`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind`.
    #[wasm_bindgen(js_name = blurKernel)]
    #[allow(clippy::too_many_arguments)]
    pub fn blur_kernel(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
        settings_json: &str,
        u: f64,
        v: f64,
    ) -> std::result::Result<String, JsValue> {
        let run = || {
            let (view, preview) = js_view(
                camera_id,
                world_se3_camera,
                target_id,
                world_se3_target,
                settings_json,
            )?;
            self.inner.blur_kernel(view, &preview, [u, v])
        };
        json_text(&run().map_err(|e| js_error(&e))?)
    }

    /// Where a camera's plane of best focus crosses a target's plane, as pixels `[u0, v0, …]`
    /// (empty: it does not cross the image); arguments as [`EtendueScene::blur_field`].
    ///
    /// # Errors
    ///
    /// Throws an `Error` with `kind`.
    #[wasm_bindgen(js_name = blurFocusLine)]
    pub fn blur_focus_line(
        &self,
        camera_id: &str,
        world_se3_camera: &[f64],
        target_id: &str,
        world_se3_target: &[f64],
        settings_json: &str,
    ) -> std::result::Result<Vec<f64>, JsValue> {
        let run = || {
            let (view, preview) = js_view(
                camera_id,
                world_se3_camera,
                target_id,
                world_se3_target,
                settings_json,
            )?;
            self.inner.blur_focus_line(view, &preview)
        };
        run().map_err(|e| js_error(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::robots_json;
    use nalgebra::{Translation3, UnitQuaternion, Vector3};

    const SCENE: &str = include_str!("../../../examples/eye_in_hand_ur5e/scene.json");

    /// 11 mm at f/2 focused 0.3 m from the image plane, 4.8 µm pixels.
    fn optics() -> serde_json::Value {
        serde_json::json!({
            "sensor": {"pixel_pitch_m": 4.8e-6},
            "lens": {"focal_length_m": 0.011, "f_number": 2.0},
            "focus_distance_m": 0.3
        })
    }

    /// The photometric document's settings for a camera without optics in its scene.
    fn preview() -> BlurPreview {
        serde_json::from_value(serde_json::json!({
            "wavelength_nm": 550.0,
            "blur": {"floor_sigma_px": 0.2},
            "optics": optics()
        }))
        .unwrap()
    }

    /// The camera at the origin looking up (+Z); the board 0.3 m above it facing down, turned
    /// `angle` about x and moved 0.15 m along x, so that the image's left side sees its plane
    /// beyond it.
    fn view(angle: f64) -> BlurView<'static> {
        let target = Isometry3::from_parts(
            Translation3::new(0.15, 0.0, 0.3),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI + angle),
        );
        (("cam_left", Isometry3::identity()), ("board", target))
    }

    fn session() -> Session {
        Session::load(SCENE, &robots_json("ur5e")).unwrap()
    }

    #[test]
    fn the_field_is_the_synth_cameras() {
        let s = session();
        let field = s.blur_field(view(0.3), &preview(), [9, 7]).unwrap();
        assert_eq!(field.len(), BLUR_FIELD_HEADER + BLUR_FIELD_STRIDE * 63);
        assert_eq!(field[..4], [9.0, 7.0, 1280.0, 1024.0]);
        let g = field[4];
        assert!(g > 0.2 && g < 0.3, "σ_g {g}");
        // The same camera built directly, node by node, to the bit.
        let spec = &s.scene().cameras[0];
        let opt: OpticsSpec = serde_json::from_value(optics()).unwrap();
        let k = &spec.params.intrinsics;
        let cam = BlurCamera::new(
            etendue_core::from_scene::camera_optics(&opt, [k.cx, k.cy]).unwrap(),
            &spec.params,
            1280,
            1024,
        )
        .unwrap();
        let ((_, wc), (_, wt)) = view(0.3);
        let surface = BlurSurface {
            camera_se3_surface: wc.inverse() * wt,
            half_size_m: flat_half_size_m(&s.scene().targets[0], None)
                .unwrap()
                .unwrap(),
        };
        let (mut on_target, mut on_plane) = (0, 0);
        for j in 0..7 {
            for i in 0..9 {
                let px = Point2::new(f64::from(i) * 1279.0 / 8.0, f64::from(j) * 1023.0 / 6.0);
                let node = &field[BLUR_FIELD_HEADER + BLUR_FIELD_STRIDE * (j * 9 + i) as usize..]
                    [..BLUR_FIELD_STRIDE];
                let psf = cam.psf_on_surface(&px, &surface).unwrap();
                let want = [
                    psf.covariance_px2[0],
                    psf.covariance_px2[1],
                    psf.covariance_px2[2],
                    psf.centroid_px[0],
                    psf.centroid_px[1],
                ];
                assert_eq!(node[..5], want);
                if psf.in_bounds {
                    assert_eq!(node[5], BLUR_ON_TARGET);
                    on_target += 1;
                } else {
                    assert_eq!(node[5], BLUR_ON_PLANE);
                    on_plane += 1;
                }
            }
        }
        assert!(on_target > 0 && on_plane > 0, "{on_target} {on_plane}");
        // One node: the image's centre, left of the board.
        let one = s.blur_field(view(0.0), &preview(), [1, 1]).unwrap();
        assert_eq!(one[BLUR_FIELD_HEADER + 5], BLUR_ON_PLANE);
        // Facing away, behind the camera: nothing seen.
        let behind = (
            (view(0.0).0),
            ("board", Isometry3::translation(0.0, 0.0, -0.3)),
        );
        let none = s.blur_field(behind, &preview(), [2, 2]).unwrap();
        for node in none[BLUR_FIELD_HEADER..].as_chunks::<BLUR_FIELD_STRIDE>().0 {
            assert!(node[..5].iter().all(|v| v.is_nan()) && node[5] == 0.0);
        }
    }

    #[test]
    fn the_kernel_vanishes_on_the_focus_line() {
        let s = session();
        let line = s.blur_focus_line(view(0.3), &preview()).unwrap();
        assert_eq!(line.len(), 2 * FOCUS_LINE_POINTS);
        for uv in line.as_chunks::<2>().0 {
            let k = s
                .blur_kernel(view(0.3), &preview(), [uv[0], uv[1]])
                .unwrap();
            let psf = k.psf.unwrap();
            assert!(
                (psf.sigma_px - k.gaussian_sigma_px).abs() < 1e-6,
                "{uv:?}: {psf:?}"
            );
        }
        // Off the line, the kernel is a disc around the pixel, its outline as wide as its σ says.
        let k = s
            .blur_kernel(view(0.3), &preview(), [640.0, 1000.0])
            .unwrap();
        let psf = k.psf.unwrap();
        assert_eq!(psf.outline_px.len(), KERNEL_OUTLINE_POINTS as usize);
        let defocus = (0.5 * (psf.covariance_px2[0] + psf.covariance_px2[2])).sqrt();
        assert!(defocus > 0.5, "σ {defocus}");
        let reach = psf
            .outline_px
            .iter()
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max);
        assert!(
            reach > 1.5 * defocus && reach < 3.0 * defocus,
            "{reach} vs {defocus}"
        );
        // The board parallel to the focus plane: no line.
        assert!(s.blur_focus_line(view(0.0), &preview()).unwrap().is_empty());
        // A pixel that does not see the plane.
        let behind = (
            (view(0.0).0),
            ("board", Isometry3::translation(0.0, 0.0, -0.3)),
        );
        assert!(
            s.blur_kernel(behind, &preview(), [640.0, 512.0])
                .unwrap()
                .psf
                .is_none()
        );
    }

    #[test]
    fn a_scenes_optics_and_refusals() {
        // cam_left with optics in its scene (its params derived): the settings need none.
        let mut doc: serde_json::Value = serde_json::from_str(SCENE).unwrap();
        let derived = crate::derive_optics(
            &optics().to_string(),
            &doc["cameras"][0]["params"].to_string(),
        )
        .unwrap();
        doc["cameras"][0]["params"] = serde_json::to_value(&derived.params).unwrap();
        doc["cameras"][0]["optics"] = optics();
        let s = Session::load(&doc.to_string(), &robots_json("ur5e")).unwrap();
        let mut own = preview();
        own.optics = None;
        assert!(s.blur_field(view(0.3), &own, [4, 3]).is_ok());
        // Blur optics of another pitch than the scene's are refused.
        let mut other = own.clone();
        let mut o: OpticsSpec = serde_json::from_value(optics()).unwrap();
        o.sensor.pixel_pitch_m = 3.45e-6;
        other.blur.optics = Some(o);
        assert!(matches!(
            s.blur_field(view(0.3), &other, [4, 3]),
            Err(Error::Input(_))
        ));
        // A camera with no optics anywhere, a bad grid, an unknown target or camera, a bad floor.
        let plain = session();
        assert!(matches!(
            plain.blur_field(view(0.3), &own, [4, 3]),
            Err(Error::Input(_))
        ));
        assert!(plain.blur_field(view(0.3), &preview(), [0, 3]).is_err());
        assert!(
            plain
                .blur_field(view(0.3), &preview(), [1024, 1024])
                .is_err()
        );
        let ((c, wc), (_, wt)) = view(0.3);
        assert!(
            plain
                .blur_field(((c, wc), ("nope", wt)), &preview(), [4, 3])
                .is_err()
        );
        assert!(
            plain
                .blur_field((("nope", wc), ("board", wt)), &preview(), [4, 3])
                .is_err()
        );
        let mut floor = preview();
        floor.blur.floor_sigma_px = -1.0;
        assert!(plain.blur_kernel(view(0.3), &floor, [1.0, 1.0]).is_err());
        assert!(
            parse::<BlurPreview>(
                "blur settings",
                r#"{"wavelength_nm": 550, "blur": {}, "x": 1}"#
            )
            .is_err()
        );
    }
}
