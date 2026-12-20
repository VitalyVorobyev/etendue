use super::*;

/// The textbook form, through the refraction angle: `Rₛ = sin²(θᵢ − θₜ)/sin²(θᵢ + θₜ)`,
/// `Rₚ = tan²(θᵢ − θₜ)/tan²(θᵢ + θₜ)`.
fn textbook(theta_i: f64, n: f64) -> (f64, f64) {
    let theta_t = (theta_i.sin() / n).asin();
    let rs = ((theta_i - theta_t).sin() / (theta_i + theta_t).sin()).powi(2);
    let rp = ((theta_i - theta_t).tan() / (theta_i + theta_t).tan()).powi(2);
    (rs, rp)
}

/// A conductor's reflectances by complex arithmetic: `rₛ = (cos θ − η cos θₜ)/(cos θ + η cos θₜ)`,
/// `rₚ = (η cos θ − cos θₜ)/(η cos θ + cos θₜ)`, `η = n + ik`, `η cos θₜ = √(η² − sin²θ)`.
fn complex_conductor(theta: f64, n: f64, k: f64) -> (f64, f64) {
    type C = (f64, f64);
    let mul = |a: C, b: C| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let div = |a: C, b: C| {
        let d = b.0 * b.0 + b.1 * b.1;
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    };
    let sqrt = |a: C| {
        let r = a.0.hypot(a.1);
        let re = (0.5 * (r + a.0)).sqrt();
        let im = (0.5 * (r - a.0)).sqrt().copysign(a.1);
        (re, im)
    };
    let abs2 = |a: C| a.0 * a.0 + a.1 * a.1;
    let (c, s) = (theta.cos(), theta.sin());
    let eta = (n, k);
    let eta2 = mul(eta, eta);
    let eta_ct = sqrt((eta2.0 - s * s, eta2.1));
    let rs = div((c - eta_ct.0, -eta_ct.1), (c + eta_ct.0, eta_ct.1));
    // η cos θₜ = √(η² − sin²θ), so cos θₜ = that / η.
    let ct = div(eta_ct, eta);
    let ec = (eta.0 * c, eta.1 * c);
    let rp = div((ec.0 - ct.0, ec.1 - ct.1), (ec.0 + ct.0, ec.1 + ct.1));
    (abs2(rs), abs2(rp))
}

#[test]
fn fresnel_at_0_45_and_60_degrees() {
    assert!((fresnel_reflectance(1.0, 1.5) - 0.04).abs() < 1e-15);
    // n = 1.5: 45° 0.05024, 60° 0.08919.
    for (deg, expected) in [(45.0_f64, 0.050_24), (60.0, 0.089_19)] {
        let t = deg.to_radians();
        let r = fresnel_reflectance(t.cos(), 1.5);
        assert!((r - expected).abs() < 5e-6, "{deg}°: {r}");
        let (rs, rp) = textbook(t, 1.5);
        assert!((r - 0.5 * (rs + rp)).abs() < 1e-14, "{deg}°");
        let [s, p] = fresnel_reflectance_sp(t.cos(), 1.5);
        assert!((s - rs).abs() < 1e-14 && (p - rp).abs() < 1e-14, "{deg}°");
    }
    // At 45° Rₚ = Rₛ², for any index.
    for n in [1.33, 1.5, 1.52, 2.4] {
        let [rs, rp] = fresnel_reflectance_sp(0.5f64.sqrt(), n);
        assert!((rp - rs * rs).abs() < 1e-15, "{n}");
    }
    // Brewster's angle: Rₚ vanishes, R = Rₛ/2; grazing: R → 1.
    let b = 1.5f64.atan();
    let (rs, _) = textbook(b, 1.5);
    assert!((fresnel_reflectance(b.cos(), 1.5) - 0.5 * rs).abs() < 1e-14);
    assert!(fresnel_reflectance_sp(b.cos(), 1.5)[1] < 1e-30);
    assert_eq!(fresnel_reflectance(0.0, 1.5), 1.0);
}

#[test]
fn the_amplitudes_and_their_signs() {
    // Normal incidence: rₛ = (1 − n)/(1 + n) = −rₚ (Hecht).
    let [rs, rp] = fresnel_amplitudes_sp(1.0, 1.5).unwrap();
    assert!((rs + 0.2).abs() < 1e-15 && (rp - 0.2).abs() < 1e-15);
    // Past Brewster's angle rₚ changes sign; rₛ stays negative from air.
    let past = fresnel_amplitudes_sp(80f64.to_radians().cos(), 1.5).unwrap();
    assert!(past[0] < 0.0 && past[1] < 0.0, "{past:?}");
    // The power reflectances are their squares, bit for bit.
    let c = 0.7;
    let [a, b] = fresnel_amplitudes_sp(c, 1.57).unwrap();
    assert_eq!(fresnel_reflectance_sp(c, 1.57), [a * a, b * b]);
}

/// Disagreement 1 of ADR 0013 (calib-light's `fresnel_dielectric_sp` clamps `n ≥ 1`): the face
/// seen from inside glass, relative index `1/1.5`, reflects all light beyond the critical angle
/// `asin(1/1.5)` = 41.81° (Snell), and inside it what the same face reflects from outside at the
/// refracted angle (Stokes's relations: `R` is the same both ways along one ray).
#[test]
fn inside_the_glass_the_face_reflects_totally_past_the_critical_angle() {
    let n: f64 = 1.0 / 1.5;
    let critical = n.asin();
    let beyond = (critical + 1e-6).cos();
    assert_eq!(fresnel_reflectance_sp(beyond, n), [1.0, 1.0]);
    assert_eq!(fresnel_amplitudes_sp(beyond, n), None);
    let inside = 30f64.to_radians();
    let outside = (inside.sin() * 1.5).asin();
    let [si, pi] = fresnel_reflectance_sp(inside.cos(), n);
    let [so, po] = fresnel_reflectance_sp(outside.cos(), 1.5);
    assert!((si - so).abs() < 1e-14 && (pi - po).abs() < 1e-14);
    // calib-light's clamp would take n = 1 there: no reflection at all.
    assert_eq!(fresnel_reflectance(inside.cos(), 1.0), 0.0);
}

/// Disagreement 2 of ADR 0013: calib-light's 400-point midpoint rule gives 0.0917785 for
/// `n = 1.5`; the Gauss–Legendre mean is exact to 2e-12 (a 200 000-panel midpoint rule, whose
/// error goes as the panel's square, agrees to 1e-9) at 0.0917780.
#[test]
fn the_hemispherical_means_of_glass() {
    let re = fresnel_hemispherical_reflectance(1.5);
    assert!((re - 0.091_778_0).abs() < 1e-7, "{re}");
    let ri = fresnel_internal_reflectance(1.5);
    assert!((ri - 0.596).abs() < 1e-3, "{ri}");
    let midpoint = |panels: u32| -> f64 {
        (0..panels)
            .map(|k| {
                let mu = (f64::from(k) + 0.5) / f64::from(panels);
                fresnel_reflectance(mu, 1.5) * 2.0 * mu / f64::from(panels)
            })
            .sum()
    };
    assert!((re - midpoint(200_000)).abs() < 1e-9);
    // calib-light's 400 panels: 5e-7 high.
    let coarse = midpoint(400);
    assert!((coarse - re - 5e-7).abs() < 1e-7, "{coarse} vs {re}");
}

#[test]
fn a_conductor_against_complex_arithmetic() {
    // Aluminium near 405 nm (n ≈ 0.49, k ≈ 4.86), gold near 600 nm (0.25, 3.0), and a
    // dielectric as k → 0.
    for (n, k) in [(0.49, 4.86), (0.25, 3.0), (1.5, 0.0), (2.4, 0.3)] {
        for deg in [0.0_f64, 20.0, 45.0, 70.0, 85.0, 89.9] {
            let t = deg.to_radians();
            let [rs, rp] = fresnel_conductor_sp(t.cos(), n, k);
            let (cs, cp) = complex_conductor(t, n, k);
            assert!((rs - cs).abs() < 1e-12, "{n}+{k}i {deg}°: Rs {rs} vs {cs}");
            assert!((rp - cp).abs() < 1e-12, "{n}+{k}i {deg}°: Rp {rp} vs {cp}");
        }
        // Normal incidence: ((n − 1)² + k²)/((n + 1)² + k²) for both.
        let r0 = ((n - 1.0) * (n - 1.0) + k * k) / ((n + 1.0) * (n + 1.0) + k * k);
        let [rs, rp] = fresnel_conductor_sp(1.0, n, k);
        assert!((rs - r0).abs() < 1e-14 && (rp - r0).abs() < 1e-14);
        // Grazing: everything.
        assert_eq!(fresnel_conductor_sp(0.0, n, k), [1.0, 1.0]);
    }
    // k = 0 is the dielectric.
    for c in [1.0, 0.8, 0.3] {
        let [a, b] = fresnel_conductor_sp(c, 1.5, 0.0);
        let [x, y] = fresnel_reflectance_sp(c, 1.5);
        assert!((a - x).abs() < 1e-14 && (b - y).abs() < 1e-14);
    }
}
