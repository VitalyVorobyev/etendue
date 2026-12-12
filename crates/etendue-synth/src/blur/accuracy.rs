//! Discretisation error of the operator against an analytic edge (experiment).

use super::{BlurOperator, PsfField};
use crate::images::LinearImage;

/// CDF of the uniform disc's marginal (radius r) at t.
fn disc_cdf(t: f64, r: f64) -> f64 {
    if r == 0.0 {
        return if t >= 0.0 { 1.0 } else { 0.0 };
    }
    if t <= -r {
        return 0.0;
    }
    if t >= r {
        return 1.0;
    }
    0.5 + (t * (r * r - t * t).sqrt() + r * r * (t / r).asin()) / (std::f64::consts::PI * r * r)
}

fn gl(n: usize) -> Vec<(f64, f64)> {
    super::kernel::gauss_legendre(n)
}

/// P(t): CDF of disc ⊛ Gaussian.
fn psf_cdf(t: f64, r: f64, sg: f64, nodes: &[(f64, f64)]) -> f64 {
    if sg == 0.0 {
        return disc_cdf(t, r);
    }
    // ∫ C(t − g) N(g) dg over g ∈ [−7σ, 7σ], composite GL on 14 cells.
    let mut acc = 0.0;
    let cells = 28;
    let (lo, hi) = (-7.0 * sg, 7.0 * sg);
    let h = (hi - lo) / cells as f64;
    for c in 0..cells {
        for &(s, w) in nodes {
            let g = lo + (c as f64 + s) * h;
            let n = (-0.5 * g * g / (sg * sg)).exp() / (sg * (std::f64::consts::TAU).sqrt());
            acc += w * h * n * disc_cdf(t - g, r);
        }
    }
    acc
}

/// Exact pixel value at pixel centre q for an edge at xe (0 below, 1 above).
fn exact(q: f64, xe: f64, r: f64, sg: f64, nodes: &[(f64, f64)]) -> f64 {
    let cells = 16;
    let mut acc = 0.0;
    for c in 0..cells {
        for &(s, w) in nodes {
            let x = q - 0.5 + (c as f64 + s) / cells as f64;
            acc += w / cells as f64 * psf_cdf(x - xe, r, sg, nodes);
        }
    }
    acc
}

#[test]
#[ignore = "P25b experiment"]
fn edge_discretisation_error() {
    let nodes = gl(16);
    let (w, h) = (48u32, 3u32);
    for &sg in &[0.0, 0.28] {
        for &sd in &[0.5, 1.0, 2.0, 4.0] {
            let r = 2.0 * sd;
            let (mut worst, mut worst_cross) = (0.0f64, 0.0f64);
            let mut crosses = Vec::new();
            for k in 0..20 {
                let xe = 23.0 + k as f64 / 20.0;
                let mut img = LinearImage::black(w, h);
                for y in 0..h {
                    for x in 0..w {
                        let v = ((x as f64 + 0.5 - xe).clamp(0.0, 1.0)) as f32;
                        let i = 3 * (y * w + x) as usize;
                        img.rgb[i..i + 3].copy_from_slice(&[v, v, v]);
                    }
                }
                let mut field = PsfField::sharp(w, h);
                for y in 0..h {
                    for x in 0..w {
                        field
                            .set(x, y, [sd * sd, 0.0, sd * sd], [0.0, 0.0])
                            .unwrap();
                    }
                }
                let out = BlurOperator::new(sg).apply(&img, &field).unwrap();
                let row: Vec<f64> = (0..w)
                    .map(|x| out.rgb[3 * (w + x) as usize] as f64)
                    .collect();
                let ex: Vec<f64> = (0..w).map(|x| exact(x as f64, xe, r, sg, &nodes)).collect();
                for x in 8..40 {
                    worst = worst.max((row[x] - ex[x]).abs());
                }
                let cross = |p: &[f64]| {
                    let i = (8..40).find(|&i| p[i] < 0.5 && p[i + 1] >= 0.5).unwrap();
                    i as f64 + (0.5 - p[i]) / (p[i + 1] - p[i])
                };
                let d = cross(&row) - cross(&ex);
                crosses.push(d);
                worst_cross = worst_cross.max(d.abs());
            }
            eprintln!(
                "σg {sg} σd {sd}: max |Δ| {:.5} (contrast), 50%-crossing max {:.5} px",
                worst, worst_cross
            );
        }
    }
}

mod against_reference {
    use super::super::reference::{Fill, Planar};
    use super::super::{BlurCamera, BlurOperator, BlurSurface};
    use crate::images::LinearImage;
    use etendue_core::optics::{Lens, PhysicalCamera};
    use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
    use vision_calibration_core::{
        CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    fn checker(p: [f64; 2]) -> f64 {
        let s = 0.004;
        let (i, j) = ((p[0] / s).floor() as i64, (p[1] / s).floor() as i64);
        let d = (p[0] - 0.001).hypot(p[1] + 0.002) < 0.003;
        if ((i + j) % 2 == 0) ^ d { 0.9 } else { 0.1 }
    }

    fn cmp(a: &[f64], b: &[f64], w: u32, h: u32) -> (f64, f64) {
        let (mut m, mut s, mut n) = (0.0f64, 0.0, 0.0);
        for y in 10..h - 10 {
            for x in 10..w - 10 {
                let k = (y * w + x) as usize;
                let d = a[k] - b[k];
                m = m.max(d.abs());
                s += d * d;
                n += 1.0;
            }
        }
        (m / 0.8 * 100.0, (s / n).sqrt() / 0.8 * 100.0)
    }

    fn case(tilt_deg: f64, target_z: f64, fill: Fill) {
        let (w, h) = (160u32, 120u32);
        let as_built = CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: 1.0,
                fy: 1.0,
                cx: 79.5,
                cy: 59.5,
            },
        );
        let cam = PhysicalCamera::new(
            Lens::new(0.012, 2.0),
            5e-6,
            0.5,
            [tilt_deg.to_radians(), 0.0],
            &as_built,
        )
        .unwrap();
        let optics = cam.optics().clone();
        let rot = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.35);
        let proj_se3_plane = Isometry3::from_parts(Translation3::new(0.0, 0.0, target_z), rot);
        let mech_se3_plane = optics.mech_se3_projection() * proj_se3_plane;
        let planar = Planar {
            optics: &optics,
            mech_se3_plane,
            radiance: &checker,
            fill,
        };
        let raster = planar.raster(w, h, 16, 3, 24).unwrap();
        let sharp = raster.sharp(16).unwrap();
        let reference = planar.image(&sharp, 4096, 0.0).unwrap();
        if std::env::var("P25_CONV").is_ok() {
            let r2 = planar.raster(w, h, 32, 3, 24).unwrap().sharp(32).unwrap();
            let r2 = planar.image(&r2, 16384, 0.0).unwrap();
            eprintln!(
                "  ref conv (16,3,4k) vs (32,3,16k): {:?}",
                cmp(&reference, &r2, w, h)
            );
        }
        let bc = BlurCamera::new(optics.clone(), cam.pinhole(), w, h).unwrap();
        let surface = BlurSurface {
            camera_se3_surface: proj_se3_plane,
            half_size_m: [10.0, 10.0],
        };
        let (field, _) = bc.field(&[surface], None).unwrap();
        let sig = field.sigma_px();
        let (smin, smax) = sig
            .iter()
            .fold((f64::MAX, 0.0f64), |a, s| (a.0.min(*s), a.1.max(*s)));
        for (scale, spacing) in [(1u32, 1.0), (2, 1.0), (4, 1.0)] {
            let input = raster.sharp(16 / scale).unwrap().pixels(scale);
            let mut img = LinearImage::black(w * scale, h * scale);
            for (k, v) in input.iter().enumerate() {
                img.rgb[3 * k..3 * k + 3].copy_from_slice(&[*v as f32; 3]);
            }
            let t = std::time::Instant::now();
            let op = BlurOperator::new(0.0).with_node_spacing_px(spacing);
            let out = op.apply_supersampled(&img, &field, scale).unwrap();
            let t_op = t.elapsed();
            let out: Vec<f64> = out.rgb.chunks(3).map(|c| f64::from(c[0])).collect();
            let (m, r) = cmp(&out, &reference, w, h);
            eprintln!(
                "tilt {tilt_deg} z {target_z} {fill:?}: σ {smin:.2}–{smax:.2} px, scale {scale} spacing {spacing}: max {m:.3} % RMS {r:.4} % ({t_op:?})"
            );
        }
    }

    #[test]
    #[ignore = "P25b experiment"]
    fn production_against_reference() {
        for (tilt, z) in [
            (0.0, 0.45),
            (0.0, 0.4),
            (0.0, 0.3),
            (15.0, 0.42),
            (15.0, 0.6),
            (5.0, 0.3),
        ] {
            case(tilt, z, Fill::Lambertian);
        }
    }
}

mod reference_fill {
    use super::super::reference::{Fill, Planar};
    use etendue_core::optics::{Lens, PhysicalCamera, PupilWeighting};
    use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};
    use vision_calibration_core::{
        CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    fn centroid(img: &[f64], w: u32) -> [f64; 2] {
        let (mut s, mut sx, mut sy) = (0.0, 0.0, 0.0);
        for (k, v) in img.iter().enumerate() {
            let (x, y) = ((k % w as usize) as f64, (k / w as usize) as f64);
            s += v;
            sx += v * x;
            sy += v * y;
        }
        [sx / s, sy / s]
    }

    /// A small spot on a plane turned 20°, focused before and beyond it: the reference's
    /// Lambertian image moves its centroid from the uniform one's by the footprint's centroid
    /// shift, which flips with the side of focus. (Normalising each receiving pixel by its own
    /// pupil weight instead added a shift of the same sign on both sides.)
    #[test]
    fn the_references_lambertian_fill_moves_a_spot_as_the_footprint_does() {
        let (w, h) = (48u32, 40u32);
        let as_built = CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: 1.0,
                fy: 1.0,
                cx: 23.5,
                cy: 19.5,
            },
        );
        let rot = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.35);
        let proj_se3_plane = Isometry3::from_parts(Translation3::new(0.0, 0.0, 0.4), rot);
        let spot = |p: [f64; 2]| {
            if p[0].abs() < 5e-5 && p[1].abs() < 5e-5 {
                1.0
            } else {
                0.0
            }
        };
        for focus in [0.33, 0.55] {
            let cam =
                PhysicalCamera::new(Lens::new(0.012, 2.0), 5e-6, focus, [0.0, 0.0], &as_built)
                    .unwrap();
            let optics = cam.optics().clone();
            let planar = |fill| Planar {
                optics: &optics,
                mech_se3_plane: optics.mech_se3_projection() * proj_se3_plane,
                radiance: &spot,
                fill,
            };
            let sharp = planar(Fill::Uniform)
                .raster(w, h, 16, 3, 16)
                .unwrap()
                .sharp(16)
                .unwrap();
            let u = centroid(&planar(Fill::Uniform).image(&sharp, 4096, 0.0).unwrap(), w);
            let l = centroid(
                &planar(Fill::Lambertian).image(&sharp, 4096, 0.0).unwrap(),
                w,
            );
            let point = optics.mech_se3_projection() * (proj_se3_plane * Point3::origin());
            let shift = |weighting| {
                optics
                    .defocus_footprint(&point, &weighting)
                    .unwrap()
                    .centroid_offset_px
            };
            let want = shift(PupilWeighting::Lambertian {
                normal: -((optics.mech_se3_projection() * proj_se3_plane) * Vector3::z()),
            }) - shift(PupilWeighting::Uniform);
            let got = [l[0] - u[0], l[1] - u[1]];
            assert!(want.norm() > 1e-3, "focus {focus}: a shift of {want:?}");
            assert!(
                (got[0] - want.x).abs() < 2e-4 && (got[1] - want.y).abs() < 2e-4,
                "focus {focus}: {got:?} vs {want:?}"
            );
        }
    }
}

mod border {
    use super::super::reference::{Fill, Planar};
    use super::super::{BlurCamera, BlurOperator, BlurSurface};
    use crate::images::LinearImage;
    use etendue_core::optics::{Lens, PhysicalCamera};
    use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
    use vision_calibration_core::{
        CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    /// Stripes 2 mm wide across the print, so an edge crosses the frame's top border.
    fn stripes(p: [f64; 2]) -> f64 {
        if (p[1] / 0.002).floor().rem_euclid(2.0) == 0.0 {
            0.8
        } else {
            0.03
        }
    }

    /// A print whose stripes run off the top of the frame, blurred at σ ≈ 2 px: with the margin
    /// the frame's first rows are as close to the exact image as its middle is (0.02 % and 0.1 %
    /// of the contrast); with the edge replicated instead they are tens of per cent off.
    #[test]
    fn a_print_crossing_the_frame_edge_matches_the_reference_at_row_zero() {
        let (w, h, m, scale) = (64u32, 48u32, 16u32, 4u32);
        let as_built = CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: 1.0,
                fy: 1.0,
                cx: 31.5,
                cy: 23.5,
            },
        );
        let cam =
            PhysicalCamera::new(Lens::new(0.012, 2.0), 5e-6, 0.34, [0.0, 0.0], &as_built).unwrap();
        let optics = cam.optics().clone();
        let rot = UnitQuaternion::from_axis_angle(&Vector3::x_axis(), 0.2);
        let proj_se3_plane = Isometry3::from_parts(Translation3::new(0.0, 0.0, 0.4), rot);
        let planar = Planar {
            optics: &optics,
            mech_se3_plane: optics.mech_se3_projection() * proj_se3_plane,
            radiance: &stripes,
            fill: Fill::Lambertian,
        };
        let raster = planar.raster(w, h, 16, 3, m + 4).unwrap();
        let reference = planar.image(&raster.sharp(16).unwrap(), 4096, 0.3).unwrap();
        let surface = BlurSurface {
            camera_se3_surface: proj_se3_plane,
            half_size_m: [10.0, 10.0],
        };
        let image = |pixels: Vec<f64>, w: u32, h: u32| {
            let mut img = LinearImage::black(w * scale, h * scale);
            for (k, v) in pixels.iter().enumerate() {
                img.rgb[3 * k..3 * k + 3].copy_from_slice(&[*v as f32; 3]);
            }
            img
        };
        let op = BlurOperator::new(0.3);
        // With the margin.
        let wide = BlurCamera::with_margin(&optics, cam.pinhole(), w, h, m).unwrap();
        let (field, _) = wide.field(&[surface], None).unwrap();
        assert!(
            op.reach_px(&field) < f64::from(m),
            "{}",
            op.reach_px(&field)
        );
        let sharp = raster.sharp(16 / scale).unwrap();
        let framed = op
            .apply_with_margin(
                &image(sharp.pixels_with_margin(scale, m), w + 2 * m, h + 2 * m),
                &field,
                scale,
                m,
            )
            .unwrap();
        // Without: the frame's own field, the edge replicated.
        let (own, _) = BlurCamera::new(optics.clone(), cam.pinhole(), w, h)
            .unwrap()
            .field(&[surface], None)
            .unwrap();
        let replicated = op
            .apply_supersampled(&image(sharp.pixels(scale), w, h), &own, scale)
            .unwrap();
        let sigma = own.sigma_px();
        assert!((1.8..2.5).contains(&sigma[(h / 2 * w + w / 2) as usize]));
        let worst = |out: &LinearImage, rows: std::ops::Range<u32>| -> f64 {
            rows.flat_map(|y| (0..w).map(move |x| (y * w + x) as usize))
                .map(|k| (f64::from(out.rgb[3 * k]) - reference[k]).abs() / 0.77)
                .fold(0.0, f64::max)
        };
        let (top, middle) = (worst(&framed, 0..2), worst(&framed, 20..28));
        let top_replicated = worst(&replicated, 0..2);
        assert!(
            top < 0.005 && middle < 0.005 && top_replicated > 0.05,
            "row 0–1 {top}, rows 20–27 {middle}, row 0–1 replicated {top_replicated}"
        );
    }
}
