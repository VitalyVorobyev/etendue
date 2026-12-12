//! Gate G25.1: the defocus footprint and the plane of best focus against a brute-force pupil ray
//! trace through an ideal thick lens.
//!
//! ```bash
//! cargo test -p etendue-core --test g25_1_psf_model -- --nocapture
//! ```
//!
//! The trace knows the lens only as an ideal thick lens: its principal planes H and H′ (conjugate
//! at unit magnification), its focal length (a ray at height y on H′ turns by −y/f), its entrance
//! pupil (a disc of diameter f/N at `e` from H), and the sensor plane. It does not use the
//! model's image points, exit pupil or pupil magnification. Each object point sends rays through
//! a quadrature of the uniformly filled entrance pupil (Gauss–Legendre in r², 16 nodes, by 64
//! angles); their hits on the sensor give the footprint's centroid and covariance. Backward, two
//! rays through a sensor point give its conjugate object point, which must lie on the model's
//! plane of best focus.
//!
//! Gates (fixed by the owner before measuring): second-moment σ within 1 % RMS and 3 % max;
//! centroid within 0.002 px; plane of best focus within 1e-9 (m, and rad for its normal). The
//! relative σ statistics are over points whose traced σ is at least 0.1 px; below that the
//! absolute error is reported. The circle of confusion before P25a (the disc at the sensor's axial
//! position under the image, ported below) is measured alongside.

use etendue_core::optics::{CameraOptics, Focusing, Lens};
use nalgebra::{Matrix2, Point3, Vector2, Vector3};

const PITCH: f64 = 3.45e-6;
const CENTRE: [f64; 2] = [720.0, 540.0];
const DEG: f64 = std::f64::consts::PI / 180.0;

/// Gauss–Legendre nodes and weights on [0, 1] (weights sum to 1).
fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut dp = 0.0;
            for _ in 0..100 {
                let (mut p0, mut p1) = (1.0, x);
                for k in 2..=n {
                    let k = k as f64;
                    (p0, p1) = (p1, ((2.0 * k - 1.0) * x * p1 - (k - 1.0) * p0) / k);
                }
                dp = n as f64 * (x * p1 - p0) / (x * x - 1.0);
                let step = p1 / dp;
                x -= step;
                if step.abs() < 1e-16 {
                    break;
                }
            }
            let w = 2.0 / ((1.0 - x * x) * dp * dp);
            ((1.0 - x) / 2.0, w / 2.0)
        })
        .collect()
}

/// The lens as the trace sees it: principal planes, focal length, entrance pupil, sensor.
struct Bench {
    f: f64,
    z_h: f64,
    z_hp: f64,
    z_e: f64,
    pupil_radius: f64,
    n: Vector3<f64>,
    x_axis: Vector3<f64>,
    y_axis: Vector3<f64>,
}

impl Bench {
    fn new(cam: &CameraOptics) -> Self {
        let lens = cam.lens();
        let z_hp = cam.image_distance_m();
        let z_h = z_hp + lens.principal_gap_m;
        let s = cam.sensor_plane();
        Self {
            f: lens.focal_length_m,
            z_h,
            z_hp,
            z_e: z_h + lens.entrance_pupil_m,
            pupil_radius: lens.focal_length_m / lens.f_number / 2.0,
            n: s.normal,
            x_axis: s.x_axis,
            y_axis: s.y_axis,
        }
    }

    fn pixel(&self, q: &Vector3<f64>) -> Vector2<f64> {
        Vector2::new(
            CENTRE[0] - q.dot(&self.x_axis) / PITCH,
            CENTRE[1] - q.dot(&self.y_axis) / PITCH,
        )
    }

    /// The pixel where the ray from `x` through the entrance pupil point `a` meets the sensor.
    fn hit(&self, x: &Point3<f64>, a: [f64; 2]) -> Vector2<f64> {
        // Object space: the line from x toward (a, z_E), to the front principal plane. Slopes
        // are per unit of travel toward −z.
        let t = (self.z_h - x.z) / (self.z_e - x.z);
        let yh = [x.x + t * (a[0] - x.x), x.y + t * (a[1] - x.y)];
        let so = [
            (a[0] - x.x) / (x.z - self.z_e),
            (a[1] - x.y) / (x.z - self.z_e),
        ];
        // The lens: the same height on H′, the slope turned by −y/f.
        let si = [so[0] - yh[0] / self.f, so[1] - yh[1] / self.f];
        // Image space: (yh + si (z_H′ − z), z) on the sensor plane n · Q = 0.
        let a0 = self.n.x * (yh[0] + si[0] * self.z_hp) + self.n.y * (yh[1] + si[1] * self.z_hp);
        let b = self.n.z - self.n.x * si[0] - self.n.y * si[1];
        let z = -a0 / b;
        let q = Vector3::new(
            yh[0] + si[0] * (self.z_hp - z),
            yh[1] + si[1] * (self.z_hp - z),
            z,
        );
        self.pixel(&q)
    }

    /// The footprint: centroid offset from the chief ray (px) and covariance (px²).
    fn footprint(
        &self,
        x: &Point3<f64>,
        radial: &[(f64, f64)],
        angles: usize,
    ) -> (Vector2<f64>, Matrix2<f64>) {
        let chief = self.hit(x, [0.0, 0.0]);
        let mut hits = Vec::with_capacity(radial.len() * angles);
        for &(t, w) in radial {
            let r = t.sqrt() * self.pupil_radius;
            for j in 0..angles {
                let th = std::f64::consts::TAU * (j as f64 + 0.5) / angles as f64;
                let h = self.hit(x, [r * th.cos(), r * th.sin()]) - chief;
                hits.push((h, w / angles as f64));
            }
        }
        let mean: Vector2<f64> = hits.iter().map(|(h, w)| h * *w).sum();
        let cov: Matrix2<f64> = hits
            .iter()
            .map(|(h, w)| (h - mean) * (h - mean).transpose() * *w)
            .sum();
        (mean, cov)
    }

    /// The object point conjugate to the sensor point `q`: two image-space rays through it, from
    /// two points of H′, traced back to object space, where they cross.
    fn conjugate(&self, q: &Vector3<f64>) -> Point3<f64> {
        let ray = |p: [f64; 2]| {
            let si = [
                (q.x - p[0]) / (self.z_hp - q.z),
                (q.y - p[1]) / (self.z_hp - q.z),
            ];
            let so = [si[0] + p[0] / self.f, si[1] + p[1] / self.f];
            (p, so)
        };
        let (p1, s1) = ray([2e-3, -1e-3]);
        let (p2, s2) = ray([-1e-3, 2e-3]);
        // y1 − s1 (z − z_H) = y2 − s2 (z − z_H), on the better-conditioned component.
        let k = if (s1[0] - s2[0]).abs() > (s1[1] - s2[1]).abs() {
            0
        } else {
            1
        };
        let dz = (p1[k] - p2[k]) / (s1[k] - s2[k]);
        Point3::new(p1[0] - s1[0] * dz, p1[1] - s1[1] * dz, self.z_h + dz)
    }
}

/// The circle of confusion before P25a: the disc at the sensor's axial position under the image.
fn coc_before_p25a_px(cam: &CameraOptics, p: &Point3<f64>) -> f64 {
    let image = cam.image_of(p).unwrap();
    let n = &cam.sensor_plane().normal;
    let sensor_z = -(n.x * image.x + n.y * image.y) / n.z;
    cam.exit_pupil_diameter_m() * (image.z - sensor_z).abs()
        / (cam.cardinal_points().exit_pupil - image.z)
        / PITCH
}

/// The plane of best focus before P25a: three sensor points' conjugates, by finite differences.
fn focus_before_p25a(cam: &CameraOptics) -> (Point3<f64>, Vector3<f64>) {
    let step = 1e-3;
    let s = cam.sensor_plane();
    let p0 = cam.object_of(&Point3::origin()).unwrap();
    let px = cam.object_of(&Point3::from(step * s.x_axis)).unwrap();
    let py = cam.object_of(&Point3::from(step * s.y_axis)).unwrap();
    let normal = (px - p0).cross(&(py - p0)).normalize();
    (p0, if normal.z < 0.0 { -normal } else { normal })
}

#[derive(Default)]
struct Stats {
    sum2: f64,
    count: usize,
    max: f64,
}

impl Stats {
    fn add(&mut self, x: f64) {
        self.sum2 += x * x;
        self.count += 1;
        self.max = self.max.max(x.abs());
    }
    fn rms(&self) -> f64 {
        (self.sum2 / self.count.max(1) as f64).sqrt()
    }
}

#[derive(Default)]
struct Row {
    sigma: Stats,
    sigma_before: Stats,
    small_abs: Stats,
    centroid: Stats,
    centroid_before: Stats,
    shape: Stats,
    focus: Stats,
    focus_before: Stats,
}

/// The cameras: (f, g, focus from the datum) by f-number, pupil magnification and tilt.
fn cameras() -> Vec<(String, CameraOptics)> {
    let tilts: [[f64; 2]; 9] = [
        [0.0, 0.0],
        [5.0, 0.0],
        [5.0, 0.29],
        [15.0, 0.0],
        [0.0, 15.0],
        [-15.0, 0.0],
        [10.0, -10.0],
        [15.0, 0.46],
        [15.0, 15.0],
    ];
    let mut out = Vec::new();
    for (f, g, focus) in [(0.008, 0.0, 0.15), (0.025, 0.006, 0.4)] {
        for n in [2.0, 4.0, 8.0, 16.0] {
            for mp in [0.5, 1.0, 2.3] {
                for tilt in tilts {
                    let lens = Lens {
                        focal_length_m: f,
                        f_number: n,
                        principal_gap_m: g,
                        entrance_pupil_m: f * (1.0 - 1.0 / mp),
                        focusing: Focusing::default(),
                    };
                    let cam = CameraOptics::new(lens, PITCH, focus, tilt.map(|t| t * DEG), CENTRE)
                        .expect("valid optics");
                    let size = if tilt[0].abs().max(tilt[1].abs()) <= 5.0 {
                        "≤ 5°"
                    } else {
                        "10–15°"
                    };
                    let kind = match tilt {
                        [0.0, 0.0] => "none".to_string(),
                        [_, 0.0] | [0.0, _] => format!("{size}, one axis"),
                        _ => format!("{size}, both axes"),
                    };
                    out.push((format!("m_p {mp}, tilt {kind}"), cam));
                }
            }
        }
    }
    out
}

/// Object points over a ±0.35 rad field, from half to twice the focus distance from the pupil.
fn points(cam: &CameraOptics) -> Vec<Point3<f64>> {
    let z_e = cam.cardinal_points().entrance_pupil;
    let depth = cam.focus_distance_m() - z_e;
    let mut out = Vec::new();
    for k in [0.5, 0.7, 0.85, 0.95, 1.05, 1.2, 1.5, 2.0] {
        for (ax, ay) in [
            (0.0_f64, 0.0_f64),
            (-0.35, -0.35),
            (0.35, -0.2),
            (-0.2, 0.35),
            (0.35, 0.35),
        ] {
            let z = k * depth;
            out.push(Point3::new(z * ax.tan(), z * ay.tan(), z_e + z));
        }
    }
    out
}

#[test]
fn g25_1_the_psf_model_against_a_pupil_trace() {
    let radial = gauss_legendre(16);
    let angles = 64;
    let mut rows: std::collections::BTreeMap<String, Row> = Default::default();
    for (label, cam) in cameras() {
        let bench = Bench::new(&cam);
        let row = rows.entry(label).or_default();
        for p in points(&cam) {
            let (centroid, cov) = bench.footprint(&p, &radial, angles);
            let traced = (cov.trace() / 2.0).sqrt();
            let model = cam.defocus_footprint(&p).unwrap();
            if traced >= 0.1 {
                row.sigma.add((model.sigma_px() - traced) / traced);
                row.sigma_before
                    .add((coc_before_p25a_px(&cam, &p) / 4.0 - traced) / traced);
                row.shape
                    .add((model.covariance_px2 - cov).norm() / cov.trace());
            } else {
                row.small_abs.add(model.sigma_px() - traced);
            }
            row.centroid
                .add((model.centroid_offset_px - centroid).norm());
            row.centroid_before.add(centroid.norm());
        }
        // The plane of best focus: conjugates of sensor points across a 1440 × 1080 frame.
        let focus = cam.plane_of_best_focus();
        let (before_point, before_normal) = focus_before_p25a(&cam);
        let mut traced = Vec::new();
        for pixel in [
            [0.0, 0.0],
            [1440.0, 0.0],
            [0.0, 1080.0],
            [1440.0, 1080.0],
            [720.0, 540.0],
            [300.0, 700.0],
        ] {
            let q = cam.sensor_point(&nalgebra::Point2::from(pixel)).coords;
            let object = bench.conjugate(&q);
            row.focus.add(focus.signed_distance(&object));
            row.focus_before
                .add(before_normal.dot(&(object - before_point)));
            traced.push(object);
        }
        // The traced plane's normal (three corners) against the model's, as an angle.
        let normal = (traced[1] - traced[0])
            .cross(&(traced[2] - traced[0]))
            .normalize();
        let normal = if normal.z < 0.0 { -normal } else { normal };
        row.focus.add(normal.cross(&focus.normal).norm());
        row.focus_before.add(normal.cross(&before_normal).norm());
    }

    let (mut all, mut before) = (Stats::default(), Stats::default());
    let (mut centroid, mut focus, mut small) = (0.0_f64, 0.0_f64, 0.0_f64);
    println!(
        "| cameras | σ RMS | σ max | σ before RMS | σ before max | Σ shape max | centroid max (px) | before: |traced centroid| max | focus plane max | before |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (label, r) in &rows {
        println!(
            "| {label} | {:.2e} | {:.2e} | {:.2} % | {:.2} % | {:.1e} | {:.1e} | {:.4} | {:.1e} | {:.1e} |",
            r.sigma.rms(),
            r.sigma.max,
            100.0 * r.sigma_before.rms(),
            100.0 * r.sigma_before.max,
            r.shape.max,
            r.centroid.max,
            r.centroid_before.max,
            r.focus.max,
            r.focus_before.max,
        );
        all.sum2 += r.sigma.sum2;
        all.count += r.sigma.count;
        all.max = all.max.max(r.sigma.max);
        before.sum2 += r.sigma_before.sum2;
        before.count += r.sigma_before.count;
        before.max = before.max.max(r.sigma_before.max);
        centroid = centroid.max(r.centroid.max);
        focus = focus.max(r.focus.max);
        small = small.max(r.small_abs.max);
    }
    println!(
        "all: σ RMS {:.2e}, max {:.2e} over {} points (σ ≥ 0.1 px); below 0.1 px |Δσ| ≤ {small:.1e} px; \
         centroid ≤ {centroid:.1e} px; focus plane ≤ {focus:.1e}. Before P25a: σ RMS {:.2} %, max {:.2} %",
        all.rms(),
        all.max,
        all.count,
        100.0 * before.rms(),
        100.0 * before.max,
    );
    assert!(all.rms() <= 0.01, "σ RMS {}", all.rms());
    assert!(all.max <= 0.03, "σ max {}", all.max);
    assert!(small <= 1e-6, "σ below 0.1 px off by {small} px");
    assert!(centroid <= 0.002, "centroid {centroid} px");
    assert!(focus <= 1e-9, "focus plane {focus}");
}
