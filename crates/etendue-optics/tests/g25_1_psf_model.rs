//! Gate G25.1: the defocus footprint and the plane of best focus against a brute-force pupil ray
//! trace through an ideal thick lens.
//!
//! ```bash
//! cargo test -p etendue-optics --test g25_1_psf_model -- --nocapture
//! ```
//!
//! The trace knows the lens only as an ideal thick lens: its principal planes H and H′ (conjugate
//! at unit magnification), its focal length (a ray at height y on H′ turns by −y/f), its entrance
//! pupil (a disc of diameter f/N at `e` from H), and the sensor plane. It does not use the
//! model's image points, exit pupil or pupil magnification, nor its conjugates or sensor: it
//! finds the image distance `v0` by bisection on the lens equation, and builds the sensor from
//! the tilt with its own rotation (both are checked against the model's). Each object point sends
//! rays through a quadrature of the entrance pupil (Gauss–Legendre in r², 16 nodes, by 64
//! angles), each weighted from first principles by the flux it carries: uniform; an isotropic
//! point source (the solid angle of its pupil element, `cos θ_p / r²` from the ray's own
//! direction and length); a Lambertian surface element (that times `cos θ_s` of the ray against
//! the surface's normal). Their hits on the sensor give the footprint's centroid and covariance.
//! Backward, two rays through a sensor point give its conjugate object point, which must lie on
//! the model's plane of best focus.
//!
//! Gates (fixed by the owner before measuring): second-moment σ within 1 % RMS and 3 % max;
//! centroid within 0.002 px; plane of best focus within 1e-9 (m, and rad for its normal); for
//! every weighting. The relative σ statistics are over points whose traced σ is at least 0.1 px;
//! below that the absolute error is reported. The circle of confusion before P25a (the disc at the
//! sensor's axial position under the image, ported below) is measured alongside.

use etendue_optics::{CameraOptics, Lens, PupilWeighting};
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
        let f = lens.focal_length_m;
        let g = lens.principal_gap_m;
        // v0 (H′ to the datum) by bisection on 1/d + 1/v = 1/f with d + v = D − g, on the root
        // nearer the lens (v ≤ d).
        let t = cam.focus_distance_m() - g;
        let (mut lo, mut hi) = (f, t / 2.0);
        for _ in 0..200 {
            let mid = (lo + hi) / 2.0;
            if mid * (t - mid) < f * t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let z_hp = (lo + hi) / 2.0;
        let z_h = z_hp + g;
        // The sensor: OpenCV's Ry(τy)·Rx(τx) is the right-handed rotation by −τy about y after
        // −τx about x; its rows are the sensor's x axis, y axis and normal.
        let [tx, ty] = cam.physical_tilt();
        let rot = nalgebra::Rotation3::from_axis_angle(&Vector3::y_axis(), -ty)
            * nalgebra::Rotation3::from_axis_angle(&Vector3::x_axis(), -tx);
        let m = rot.matrix();
        Self {
            f,
            z_h,
            z_hp,
            z_e: z_h + lens.entrance_pupil_m,
            pupil_radius: f / lens.f_number / 2.0,
            n: m.row(2).transpose(),
            x_axis: m.row(0).transpose(),
            y_axis: m.row(1).transpose(),
        }
    }

    /// How far the bench's own `v0` and sensor are from the model's.
    fn against_model(&self, cam: &CameraOptics) -> f64 {
        let s = cam.sensor_plane();
        (self.z_hp - cam.image_distance_m())
            .abs()
            .max((self.n - s.normal).norm())
            .max((self.x_axis - s.x_axis).norm())
            .max((self.y_axis - s.y_axis).norm())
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

    /// The flux a ray from `x` through the entrance pupil point `a` carries, per unit pupil area,
    /// relative: from the ray's own direction and length.
    fn flux(&self, x: &Point3<f64>, a: [f64; 2], weighting: &Weighting) -> f64 {
        let ray = [a[0] - x.x, a[1] - x.y, self.z_e - x.z];
        let r = (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt();
        // The pupil element's solid angle from x: its area projected on the ray, over r².
        let solid_angle = ray[2].abs() / r / (r * r);
        match weighting {
            Weighting::Uniform => 1.0,
            Weighting::PointSource => solid_angle,
            Weighting::Lambertian(n) => {
                let cos_s = (n.x * ray[0] + n.y * ray[1] + n.z * ray[2]) / r;
                solid_angle * cos_s.max(0.0)
            }
        }
    }

    /// The rays of `x` through the pupil rule: each one's hit relative to the chief ray's (px),
    /// its entrance pupil point, and its quadrature weight (pupil area).
    fn rays(&self, x: &Point3<f64>, radial: &[(f64, f64)], angles: usize) -> Vec<Ray> {
        let chief = self.hit(x, [0.0, 0.0]);
        let mut rays = Vec::with_capacity(radial.len() * angles);
        for &(t, w) in radial {
            let r = t.sqrt() * self.pupil_radius;
            for j in 0..angles {
                let th = std::f64::consts::TAU * (j as f64 + 0.5) / angles as f64;
                let pupil = [r * th.cos(), r * th.sin()];
                let h = self.hit(x, pupil) - chief;
                let hit = [h.x, h.y];
                rays.push(Ray {
                    hit,
                    pupil,
                    area: w / angles as f64,
                });
            }
        }
        rays
    }

    /// The footprint of `rays` under `weighting`: centroid offset from the chief ray (px) and
    /// covariance (px²).
    fn footprint(
        &self,
        x: &Point3<f64>,
        rays: &[Ray],
        weighting: &Weighting,
    ) -> (Vector2<f64>, Matrix2<f64>) {
        // Scalars: this runs a million times per camera set.
        let (mut total, mut mx, mut my) = (0.0, 0.0, 0.0);
        let weights: Vec<f64> = rays
            .iter()
            .map(|ray| ray.area * self.flux(x, ray.pupil, weighting))
            .collect();
        for (ray, w) in rays.iter().zip(&weights) {
            total += w;
            mx += ray.hit[0] * w;
            my += ray.hit[1] * w;
        }
        let (mx, my) = (mx / total, my / total);
        let (mut cxx, mut cxy, mut cyy) = (0.0, 0.0, 0.0);
        for (ray, w) in rays.iter().zip(&weights) {
            let (dx, dy) = (ray.hit[0] - mx, ray.hit[1] - my);
            cxx += dx * dx * w;
            cxy += dx * dy * w;
            cyy += dy * dy * w;
        }
        (
            Vector2::new(mx, my),
            Matrix2::new(cxx, cxy, cxy, cyy) / total,
        )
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

/// A traced ray: its hit relative to the chief ray's (px), its entrance pupil point (m), and
/// its quadrature weight.
struct Ray {
    hit: [f64; 2],
    pupil: [f64; 2],
    area: f64,
}

/// The trace's pupil weighting, with the Lambertian surface's unit normal (toward the lens).
enum Weighting {
    Uniform,
    PointSource,
    Lambertian(Vector3<f64>),
}

/// The weighted cases: the trace's weighting, the model's, and a label.
fn weightings() -> Vec<(Weighting, PupilWeighting, &'static str)> {
    let facing = Vector3::new(0.0, 0.0, -1.0);
    let oblique = Vector3::new(-0.4, 0.25, -1.0).normalize();
    vec![
        (
            Weighting::PointSource,
            PupilWeighting::PointSource,
            "point source",
        ),
        (
            Weighting::Lambertian(facing),
            PupilWeighting::Lambertian { normal: facing },
            "Lambertian, facing the lens",
        ),
        (
            Weighting::Lambertian(oblique),
            PupilWeighting::Lambertian { normal: oblique },
            "Lambertian, oblique",
        ),
    ]
}

/// A weighted case's statistics.
#[derive(Default)]
struct Weighted {
    sigma: Stats,
    small_abs: Stats,
    centroid: Stats,
    /// The traced weighted centroid's shift from the traced uniform one, px and per σ.
    shift: Stats,
    shift_per_sigma: Stats,
    sigma_change: Stats,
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
                    let lens = Lens::new(f, n)
                        .with_principal_gap_m(g)
                        .with_pupil_magnification(mp);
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
    let cases = weightings();
    let mut weighted: Vec<Weighted> = cases.iter().map(|_| Weighted::default()).collect();
    let mut bench_off = 0.0_f64;
    for (label, cam) in cameras() {
        let bench = Bench::new(&cam);
        bench_off = bench_off.max(bench.against_model(&cam));
        let row = rows.entry(label).or_default();
        for p in points(&cam) {
            let rays = bench.rays(&p, &radial, angles);
            let (centroid, cov) = bench.footprint(&p, &rays, &Weighting::Uniform);
            let traced = (cov.trace() / 2.0).sqrt();
            let model = cam.defocus_footprint(&p, &PupilWeighting::Uniform).unwrap();
            for ((trace_w, model_w, _), stats) in cases.iter().zip(&mut weighted) {
                let (wc, wcov) = bench.footprint(&p, &rays, trace_w);
                let w_traced = (wcov.trace() / 2.0).sqrt();
                let w_model = cam.defocus_footprint(&p, model_w).unwrap();
                if w_traced >= 0.1 {
                    stats.sigma.add((w_model.sigma_px() - w_traced) / w_traced);
                    stats.shift_per_sigma.add((wc - centroid).norm() / traced);
                    stats.sigma_change.add((w_traced - traced) / traced);
                } else {
                    stats.small_abs.add(w_model.sigma_px() - w_traced);
                }
                stats.centroid.add((w_model.centroid_offset_px - wc).norm());
                stats.shift.add((wc - centroid).norm());
            }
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
    println!("the bench's own v0 and sensor against the model's: ≤ {bench_off:.1e}");
    println!(
        "| weighting | σ RMS | σ max | σ below 0.1 px (px) | centroid max (px) | traced shift from uniform max (px) | shift / σ max | σ change max |"
    );
    println!("|---|---|---|---|---|---|---|---|");
    for ((_, _, label), w) in cases.iter().zip(&weighted) {
        println!(
            "| {label} | {:.2e} | {:.2e} | {:.1e} | {:.1e} | {:.3} | {:.2e} | {:.2e} |",
            w.sigma.rms(),
            w.sigma.max,
            w.small_abs.max,
            w.centroid.max,
            w.shift.max,
            w.shift_per_sigma.max,
            w.sigma_change.max,
        );
    }
    assert!(
        bench_off <= 1e-12,
        "the bench's v0 or sensor is {bench_off} off the model's"
    );
    for ((_, _, label), w) in cases.iter().zip(&weighted) {
        assert!(w.sigma.rms() <= 0.01, "{label}: σ RMS {}", w.sigma.rms());
        assert!(w.sigma.max <= 0.03, "{label}: σ max {}", w.sigma.max);
        assert!(
            w.small_abs.max <= 1e-6,
            "{label}: σ below 0.1 px off by {}",
            w.small_abs.max
        );
        assert!(
            w.centroid.max <= 0.002,
            "{label}: centroid {} px",
            w.centroid.max
        );
    }
    assert!(all.rms() <= 0.01, "σ RMS {}", all.rms());
    assert!(all.max <= 0.03, "σ max {}", all.max);
    assert!(small <= 1e-6, "σ below 0.1 px off by {small} px");
    assert!(centroid <= 0.002, "centroid {centroid} px");
    assert!(focus <= 1e-9, "focus plane {focus}");
}
