use super::*;
use crate::{fresnel_reflectance, fresnel_reflectance_sp, ggx_reflection};

const N: f64 = 1.5;

/// A ray travelling down onto a level face, at `deg` from its normal in the x–z plane.
fn ray(deg: f64) -> Vector3<f64> {
    let t = deg.to_radians();
    Vector3::new(-t.sin(), 0.0, -t.cos())
}

fn mirrored(k: &Vector3<f64>) -> Vector3<f64> {
    Vector3::new(k.x, k.y, -k.z)
}

/// An ideal film on `k`, `deg` from the direction across the plane of incidence.
fn ideal(k: &Vector3<f64>, deg: f64) -> Film {
    let (s, c) = deg.to_radians().sin_cos();
    let towards = if k.z < 0.0 { -k } else { *k };
    Film {
        axis: Vector3::y() * c + Vector3::y().cross(&towards) * s,
        along: 1.0,
        across: 0.0,
    }
}

#[test]
fn without_films_it_is_the_unpolarised_reflectance() {
    for deg in [0.0, 30.0, 56.3, 80.0] {
        let k = ray(deg);
        let r = film_reflectance(
            N,
            &k,
            &Vector3::z(),
            &Film::none(&k),
            &Film::none(&mirrored(&k)),
        );
        assert!((r - fresnel_reflectance(-k.z, N)).abs() < 1e-14, "{deg}");
    }
}

#[test]
fn films_along_s_and_p_pick_their_reflectances() {
    for deg in [10.0, 45.0, 75.0] {
        let (k, z) = (ray(deg), Vector3::z());
        let out = mirrored(&k);
        let [rs, rp] = fresnel_reflectance_sp(-k.z, N);
        let r = |a, b| film_reflectance(N, &k, &z, &ideal(&k, a), &ideal(&out, b));
        assert!((r(0.0, 0.0) - 0.5 * rs).abs() < 1e-14);
        assert!((r(90.0, 90.0) - 0.5 * rp).abs() < 1e-14);
        assert!(r(0.0, 90.0) < 1e-28 && r(90.0, 0.0) < 1e-28);
    }
    // Brewster's angle: no p light comes back.
    let k = ray(N.atan().to_degrees());
    let (a, b) = (ideal(&k, 90.0), ideal(&mirrored(&k), 90.0));
    assert!(film_reflectance(N, &k, &Vector3::z(), &a, &b) < 1e-28);
}

/// Crossed films at 45° to the plane of incidence: dark at normal incidence, and elsewhere the
/// leak `½ ((|rₛ| − |rₚ|)/2)²` below Brewster's angle, the sum above it.
#[test]
fn crossed_films_leak_away_from_normal_incidence() {
    for deg in [0.0, 20.0, 45.0, 56.0, 70.0] {
        let k = ray(deg);
        let (a, b) = (ideal(&k, 45.0), ideal(&mirrored(&k), -45.0));
        let leak = film_reflectance(N, &k, &Vector3::z(), &a, &b);
        let [rs, rp] = fresnel_reflectance_sp(-k.z, N);
        let sign = if deg < N.atan().to_degrees() {
            -1.0
        } else {
            1.0
        };
        let amplitude = 0.5 * (rs.sqrt() + sign * rp.sqrt());
        assert!(
            (leak - 0.5 * amplitude * amplitude).abs() < 1e-14,
            "{deg}: {leak}"
        );
    }
}

#[test]
fn a_pair_of_analysers_at_right_angles_sees_all_the_light() {
    let (k, z) = (ray(38.0), Vector3::z());
    let out = mirrored(&k);
    let source = ideal(&k, 27.0);
    let all = film_reflectance(N, &k, &z, &source, &Film::none(&out));
    for deg in [0.0, 33.0, 71.0] {
        let sum = film_reflectance(N, &k, &z, &source, &ideal(&out, deg))
            + film_reflectance(N, &k, &z, &source, &ideal(&out, deg + 90.0));
        assert!((sum - all).abs() < 1e-14);
    }
}

#[test]
fn a_rough_face_without_films_is_the_plain_lobe() {
    let n = Vector3::z();
    let l = -ray(35.0);
    for v in [Vector3::new(-0.5, 0.1, 0.8), Vector3::new(0.2, -0.6, 0.7)] {
        let v = v.normalize();
        let films = ggx_film_reflection(0.2, N, (&l, &Film::none(&l)), (&v, &Film::none(&v)), &n);
        let plain = ggx_reflection(0.2, N, &l, &v, &n);
        assert!((films / plain - 1.0).abs() < 1e-13);
    }
}

#[test]
fn diffuse_light_through_films() {
    let k = Vector3::z();
    let (film, none) = (ideal(&k, 0.0), Film::none(&k));
    // Depolarised light loses half at each film, however they are turned.
    for cos2 in [0.0, 0.4, 1.0] {
        assert!((film_diffuse_transmission(&film, &film, cos2, 1.0) - 0.25).abs() < 1e-15);
        assert!((film_diffuse_transmission(&none, &none, cos2, 0.3) - 1.0).abs() < 1e-15);
    }
    // Light that keeps its polarisation follows Malus's law.
    assert!((film_diffuse_transmission(&film, &film, 0.4, 0.0) - 0.2).abs() < 1e-15);
}
