use super::*;

/// `∫₀¹ f(μ) 2μ dμ` by a 100 000-panel midpoint rule: an independent check of the
/// Gauss–Legendre means.
fn midpoint(f: impl Fn(f64) -> f64) -> f64 {
    let n = 100_000;
    (0..n)
        .map(|k| {
            let mu = (f64::from(k) + 0.5) / f64::from(n);
            f(mu) * 2.0 * mu / f64::from(n)
        })
        .sum()
}

#[test]
fn the_bonded_print_transfer() {
    assert_eq!(PrintTransfer::bare().factor(0.8, 0.3), 1.0);
    assert_eq!(PrintTransfer::covered(1.0).factor(0.8, 0.3), 1.0);
    // Under n = 1.5 at normal view, white 0.2: 0.9082 · 0.96 / (2.25 · (1 − 0.596 · 0.2)).
    let k = PrintTransfer::covered(1.5).factor(0.2, 1.0);
    let expected = (1.0 - 0.0918) * 0.96 / (2.25 * (1.0 - 0.596 * 0.2));
    assert!((k / expected - 1.0).abs() < 1e-3, "{k} vs {expected}");
    // The trapped light favours the white: the print's contrast rises a little.
    let t = PrintTransfer::covered(1.5);
    let contrast = 0.2 * t.factor(0.2, 1.0) / (0.025 * t.factor(0.025, 1.0));
    assert!(contrast > 8.0 && contrast < 9.0, "{contrast}");
    // A glossy front alone traps nothing.
    let f = PrintTransfer::front(1.57);
    assert_eq!(f.factor(0.2, 0.7), f.factor(0.025, 0.7));
    assert_eq!(f, PrintTransfer::bare().with_front(1.57));
    // A front matched to a bonded cover changes nothing.
    let matched = PrintTransfer::covered(1.5).with_front(1.5);
    assert_eq!(matched.factor(0.2, 0.8), t.factor(0.2, 0.8));
}

/// Disagreement 6 of ADR 0013: calib-light's `LayeredDielectric` cover takes a print's factor as
/// the two crossings of the top face, `(1 − R)²` = 0.9216 at n = 1.5, normal: πL/E = 0.184 at
/// ρ = 0.2 and 0.023 at ρ = 0.025, and the contrast stays the bare ratio. The radiance law `L/n²`
/// and the trapped light's series (Saunderson, module docs) give 0.088 and 0.0098, and
/// the contrast of 0.42/0.028 rises from 15.0 to 19.7.
#[test]
fn saunderson_against_two_crossings() {
    let t = PrintTransfer::covered(1.5);
    let level = |rho: f64| rho * t.factor(rho, 1.0);
    assert!((level(0.2) - 0.088).abs() < 5e-4, "{}", level(0.2));
    assert!((level(0.025) - 0.0098).abs() < 5e-5, "{}", level(0.025));
    let crossings = (1.0 - fresnel_reflectance(1.0, 1.5)).powi(2);
    assert!((0.2 * crossings - 0.184).abs() < 5e-4);
    let ratio = 0.2 * crossings / level(0.2);
    assert!(ratio > 2.0 && ratio < 2.2, "{ratio}");
    let contrast = level(0.42) / level(0.028);
    assert!((contrast - 19.7).abs() < 0.05, "{contrast}");
}

/// Disagreement 5 of ADR 0013: calib-light gives a bare print with a glossy front (n = 1.57) the
/// factor 1; the front costs `(1 − r̄)(1 − R(θᵥ))` = 0.854 at normal view (its reflectance for
/// the diffuse light on the way in, and Fresnel's at the view on the way out).
#[test]
fn a_glossy_front_costs_fifteen_percent() {
    let f = PrintTransfer::bare().with_front(1.57).factor(0.2, 1.0);
    let rbar = midpoint(|mu| fresnel_reflectance(mu, 1.57));
    let r0 = (0.57_f64 / 2.57).powi(2);
    assert!((f - (1.0 - rbar) * (1.0 - r0)).abs() < 1e-9, "{f}");
    assert!((f - 0.854).abs() < 2e-3, "{f}");
}

/// The plate over an air gap against its closed forms without absorption, `T_p = (1 − R)/(1 + R)`
/// and `R_p = 2R/(1 + R)`, the exchange summed bounce by bounce, and calib-light's `AirGap`
/// (no exchange, and the mean of the ratio taken as the ratio of the means): 4.6 % below at
/// ρ = 0.2 and n = 1.5.
#[test]
fn a_plate_over_an_air_gap() {
    let n = 1.5;
    let gap = PrintTransfer::air_gap(n);
    let tp = |mu: f64| {
        let r = fresnel_reflectance(mu, n);
        (1.0 - r) / (1.0 + r)
    };
    let t_in = midpoint(tp);
    let r_back = midpoint(|mu| {
        let r = fresnel_reflectance(mu, n);
        2.0 * r / (1.0 + r)
    });
    for (rho, cos_v) in [(0.0, 1.0), (0.2, 1.0), (0.8, 0.6), (0.42, 0.9)] {
        // Light reaching the print: t_in, then each round trip ρ·R̄_p more.
        let (mut reaching, mut pass) = (0.0, t_in);
        for _ in 0..200 {
            reaching += pass;
            pass *= rho * r_back;
        }
        let expected = reaching * tp(cos_v);
        let k = gap.factor(rho, cos_v);
        assert!(
            (k / expected - 1.0).abs() < 1e-9,
            "ρ {rho}, {cos_v}: {k} vs {expected}"
        );
    }
    let rbar = fresnel_hemispherical_reflectance(n);
    let calib_light = (1.0 - rbar) / (1.0 + rbar) * tp(1.0);
    let ratio = calib_light / gap.factor(0.2, 1.0);
    assert!(ratio > 0.95 && ratio < 0.96, "{ratio}");
    // With the print's front (n = 1.57) its own crossings come on top.
    let fronted = gap.with_front(1.57);
    assert!(fronted.factor(0.2, 1.0) < 0.87 * gap.factor(0.2, 1.0));
    assert!(fronted.factor(0.2, 1.0) > 0.84 * gap.factor(0.2, 1.0));
}

#[test]
fn an_absorbing_cover() {
    // Thin limit: the absorbing branch meets the clear one.
    for t in [PrintTransfer::covered(1.5), PrintTransfer::air_gap(1.5)] {
        let thin = t.with_absorption(1e-9, 1e-3);
        for (rho, c) in [(0.2, 1.0), (0.8, 0.5)] {
            assert!((thin.factor(rho, c) / t.factor(rho, c) - 1.0).abs() < 1e-10);
        }
    }
    // Bonded, αt = 0.05: against the module's integrals by the midpoint rule.
    let (n, depth) = (1.5_f64, 0.05_f64);
    let mu_t = |mu: f64| (1.0 - (1.0 - mu * mu) / (n * n)).sqrt();
    let tau = |mu: f64| (-depth / mu_t(mu)).exp();
    let t_in = midpoint(|mu| (1.0 - fresnel_reflectance(mu, n)) * tau(mu));
    let mu_c = (1.0 - 1.0 / (n * n)).sqrt();
    let m = 200_000;
    let trapped: f64 = (0..m)
        .map(|k| {
            let x = (f64::from(k) + 0.5) / f64::from(m) * mu_c;
            (-2.0 * depth / x).exp() * 2.0 * x * mu_c / f64::from(m)
        })
        .sum();
    let r_i = trapped + midpoint(|mu| tau(mu) * tau(mu) * fresnel_reflectance(mu, n)) / (n * n);
    let absorbing = PrintTransfer::covered(n).with_absorption(50.0, 1e-3);
    for (rho, c) in [(0.2_f64, 1.0_f64), (0.42, 0.8)] {
        let expected =
            t_in * tau(c) * (1.0 - fresnel_reflectance(c, n)) / (n * n * (1.0 - r_i * rho));
        let k = absorbing.factor(rho, c);
        assert!((k / expected - 1.0).abs() < 1e-8, "{k} vs {expected}");
        assert!(k < PrintTransfer::covered(n).factor(rho, c));
    }
    // No cover, nothing to absorb.
    assert_eq!(
        PrintTransfer::bare()
            .with_absorption(50.0, 1e-3)
            .factor(0.2, 1.0),
        1.0
    );
}

#[test]
fn the_refraction_shift() {
    // t = 1.5 mm, n = 1.5, 30°: tan 30° − tan(asin(1/3)) = 0.57735 − 0.35355.
    let t = 30f64.to_radians();
    let shift = cover_refraction_shift(1.5e-3, 1.5, t.cos());
    let textbook = 1.5e-3 * (t.tan() - (t.sin() / 1.5).asin().tan());
    assert!((shift - textbook).abs() < 1e-15, "{shift} vs {textbook}");
    assert!((shift - 0.335_7e-3).abs() < 1e-7);
    assert_eq!(cover_refraction_shift(1.5e-3, 1.5, 1.0), 0.0);
}
