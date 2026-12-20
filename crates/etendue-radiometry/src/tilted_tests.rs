use super::super::annulus::annulus_irradiance;
use super::super::annulus_taper::{taper_profile, tapered_annulus_irradiance};
use super::*;

/// Eight-point Gauss–Legendre nodes and weights on `[-1, 1]` (positive half).
const GL8: [(f64, f64); 4] = super::super::annulus_taper::GL8;

/// The unit normal tilted `tilt_deg` from `−z` towards the azimuth `azimuth_deg`.
fn tilted(tilt_deg: f64, azimuth_deg: f64) -> Vector3<f64> {
    let (t, a) = (tilt_deg.to_radians(), azimuth_deg.to_radians());
    Vector3::new(t.sin() * a.cos(), t.sin() * a.sin(), -t.cos())
}

/// The brute-force reference: `E = ∫ L t(r) cos θ_e max(0, cos θ_r) / d² dA` over the ring, by
/// Gauss–Legendre in radius (24 panels on each piece of the profile, so its kinks fall on panel
/// edges, as does the radius where the element's horizon starts to cut the circles) and the
/// midpoint rule on 4096 azimuths, the receiver's cosine clipped at zero.
fn brute_force(l: f64, a: f64, b: f64, taper: [f64; 2], p: &Point3<f64>, n: &Vector3<f64>) -> f64 {
    let m = n.x.hypot(n.y);
    let kink = if m > 0.0 {
        (n.x * p.x + n.y * p.y + n.z * p.z).abs() / m
    } else {
        0.0
    };
    let mut pieces = vec![a, a + taper[0], b - taper[1], b];
    if kink > a && kink < b {
        pieces.push(kink);
    }
    pieces.sort_by(f64::total_cmp);
    let nphi = 4096;
    let dphi = 2.0 * PI / f64::from(nphi);
    let (cphi, sphi): (Vec<f64>, Vec<f64>) = (0..nphi)
        .map(|j| {
            let phi = (f64::from(j) + 0.5) * dphi;
            (phi.cos(), phi.sin())
        })
        .unzip();
    let mut e = 0.0;
    for w in pieces.windows(2) {
        let (r0, r1) = (w[0], w[1]);
        if r1 <= r0 {
            continue;
        }
        let panels = 24;
        let panel = (r1 - r0) / f64::from(panels);
        for k in 0..panels {
            let mid = r0 + (f64::from(k) + 0.5) * panel;
            for (x, wt) in GL8 {
                for sgn in [-1.0, 1.0] {
                    let r = mid + sgn * x * 0.5 * panel;
                    let t = taper_profile(a, b, taper, r);
                    if t <= 0.0 {
                        continue;
                    }
                    let mut ring = 0.0;
                    for j in 0..nphi as usize {
                        let d = Vector3::new(r * cphi[j] - p.x, r * sphi[j] - p.y, -p.z);
                        let d2 = d.norm_squared();
                        let cos_r = n.dot(&d);
                        if cos_r > 0.0 {
                            ring += p.z * cos_r / (d2 * d2);
                        }
                    }
                    e += wt * 0.5 * panel * t * r * ring * dphi;
                }
            }
        }
    }
    l * e
}

#[test]
fn a_level_element_is_the_parallel_closed_form_bit_for_bit() {
    let down = -Vector3::z();
    for h in [0.05, 0.175, 0.3] {
        for (x, y) in [(0.0_f64, 0.0_f64), (0.131, 0.0), (-0.2, 0.3), (0.0, -0.5)] {
            let p = Point3::new(x, y, h);
            let rho = (x * x + y * y).sqrt();
            assert_eq!(
                disc_irradiance_at(3.0, 0.35, &p, &down).to_bits(),
                disc_irradiance(3.0, 0.35, h, rho).to_bits()
            );
            assert_eq!(
                annulus_irradiance_at(3.0, 0.125, 0.35, &p, &down).to_bits(),
                annulus_irradiance(3.0, 0.125, 0.35, h, rho).to_bits()
            );
            assert_eq!(
                tapered_annulus_irradiance_at(3.0, 0.09, 0.35, [0.1, 0.1], &p, &down).to_bits(),
                tapered_annulus_irradiance(3.0, 0.09, 0.35, [0.1, 0.1], h, rho).to_bits()
            );
        }
    }
}

/// G-C1: the closed form against the brute-force quadrature, to 1e-4, over tilts 0–60° in
/// several directions and the station's range (rings of 90–350 mm with 100 mm ramps and a
/// hard 125–350 mm one, heights 50–300 mm, offsets to 400 mm), cut by the horizon or not.
#[test]
fn the_tilted_irradiance_matches_a_quadrature() {
    let rings = [
        (0.09, 0.35, [0.1, 0.1]),
        (0.125, 0.35, [0.0, 0.0]),
        (0.0, 0.25, [0.0, 0.08]),
    ];
    let cases = [
        // (height, x, y, tilt, azimuth of the tilt)
        (0.15, 0.0, 0.0, 20.0, 0.0),
        (0.15, 0.0, 0.0, 45.0, 90.0),
        (0.15, 0.0, 0.0, 60.0, 30.0),
        (0.05, 0.1, 0.0, 30.0, 0.0),
        (0.05, 0.1, 0.0, 60.0, 180.0),
        (0.1, 0.2, 0.1, 10.0, 45.0),
        (0.1, 0.2, 0.1, 45.0, 225.0),
        (0.175, -0.3, 0.2, 30.0, 120.0),
        (0.3, 0.0, 0.25, 60.0, 270.0),
        (0.3, 0.4, 0.0, 45.0, 0.0),
        (0.075, 0.25, -0.25, 20.0, 300.0),
        (0.2, 0.05, 0.05, 0.0, 0.0),
    ];
    let mut worst: f64 = 0.0;
    for (a, b, taper) in rings {
        for (h, x, y, tilt, azimuth) in cases {
            let (p, n) = (Point3::new(x, y, h), tilted(tilt, azimuth));
            let closed = tapered_annulus_irradiance_at(2.0, a, b, taper, &p, &n);
            let reference = brute_force(2.0, a, b, taper, &p, &n);
            let err = (closed / reference - 1.0).abs();
            worst = worst.max(err);
            assert!(
                err < 1e-4,
                "{a}–{b} {taper:?}, p {p:?}, {tilt}° towards {azimuth}°: {closed} vs {reference}"
            );
        }
    }
    eprintln!("worst relative error against the quadrature: {worst:e}");
}

#[test]
fn on_the_axis_the_tilt_is_a_cosine_until_the_horizon_cuts_the_ring() {
    // The station's soft table, 150 mm above it (ADR 0013: the parallel form is +6.4 % at 20°,
    // +15 % at 30°, +33 % at 45°). The horizon reaches the outer edge at atan(h/b) = 23.2°; the
    // ramp dims what it cuts, so at 30° the cosine still holds to the percent.
    let (a, b, taper, h) = (0.09, 0.35, [0.1, 0.1], 0.15);
    let p = Point3::new(0.0, 0.0, h);
    let level = tapered_annulus_irradiance(1.0, a, b, taper, h, 0.0);
    for (tilt, excess) in [(20.0_f64, 0.064), (30.0, 0.155), (45.0, 0.33)] {
        let e = tapered_annulus_irradiance_at(1.0, a, b, taper, &p, &tilted(tilt, 0.0));
        let over = level / e - 1.0;
        assert!((over - excess).abs() < 5e-3, "{tilt}°: +{over}");
        if tilt < 23.0 {
            // No cut: exactly the cosine.
            assert!((e / (level * tilt.to_radians().cos()) - 1.0).abs() < 1e-13);
        }
    }
}

#[test]
fn behind_the_element_and_edge_on() {
    let p = Point3::new(0.1, 0.0, 0.15);
    // Facing away (up): nothing.
    assert_eq!(disc_irradiance_at(1.0, 0.35, &p, &Vector3::z()), 0.0);
    // Below the ring's plane: nothing.
    let under = Point3::new(0.1, 0.0, -0.1);
    assert_eq!(disc_irradiance_at(1.0, 0.35, &under, &-Vector3::z()), 0.0);
    // An element standing on edge (normal horizontal) sees the part of the disc in front of it.
    for n in [Vector3::x(), -Vector3::x(), Vector3::y()] {
        let closed = disc_irradiance_at(1.0, 0.35, &p, &n);
        let reference = brute_force(1.0, 0.0, 0.35, [0.0, 0.0], &p, &n);
        assert!(
            (closed / reference - 1.0).abs() < 1e-4,
            "{n:?}: {closed} vs {reference}"
        );
    }
}

#[test]
fn continuous_where_the_horizon_starts_to_cut() {
    // On the axis at h, the horizon first touches the disc of radius R at the tilt
    // tan t = h / R, where the closed form switches branch; either side agrees.
    let (r, h) = (0.35_f64, 0.15_f64);
    let t0 = (h / r).atan().to_degrees();
    let p = Point3::new(0.0, 0.0, h);
    let full = disc_irradiance_at(1.0, r, &p, &tilted(t0 - 1e-9, 0.0));
    let cut = disc_irradiance_at(1.0, r, &p, &tilted(t0 + 1e-9, 0.0));
    assert!((full / cut - 1.0).abs() < 1e-9, "{full} vs {cut}");
}
