//! The box's radiosity against closed forms: the power balance, the integrating-cavity mean,
//! the view factors' sums and reciprocity, refinement.

use core::f64::consts::PI;

use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};

use super::super::polygon_irradiance::contour_irradiance;
use super::grid::Grid;
use super::*;

const SIZE: [f64; 3] = [1.0, 0.8, 1.2];

/// Four cove strips, 10 mm wide, 20 mm from the walls and 0.2 m under the ceiling, facing up,
/// and one on a wall facing across: 1 W each.
fn strips() -> Vec<RectEmitter> {
    let z = SIZE[2] - 0.2;
    let (hx, hy) = (0.5 * SIZE[0] - 0.02, 0.5 * SIZE[1] - 0.02);
    let up = |x: f64, y: f64, size: [f64; 2]| {
        RectEmitter::of_power(Isometry3::translation(x, y, z), size, 1.0)
    };
    let across = Isometry3::from_parts(
        Translation3::new(-0.5 * SIZE[0] + 0.005, 0.1, 0.4),
        UnitQuaternion::from_axis_angle(&Vector3::y_axis(), 0.5 * PI),
    );
    vec![
        up(-hx, 0.0, [0.01, 0.6]),
        up(hx, 0.0, [0.01, 0.6]),
        up(0.0, -hy, [0.8, 0.01]),
        up(0.0, hy, [0.8, 0.01]),
        RectEmitter::of_power(across, [0.3, 0.01], 1.0),
    ]
}

#[test]
fn the_view_factors_sum_to_one_and_are_reciprocal() {
    let grid = Grid::new(SIZE, [3, 4, 5]);
    let patches: Vec<BoxPatch> = (0..grid.len()).map(|i| grid.patch(i)).collect();
    assert_eq!(patches.len(), 2 * (12 + 20 + 15));
    for a in &patches {
        let mut row = 0.0;
        for b in &patches {
            let (ab, ba) = (grid.view_factor(a, b), grid.view_factor(b, a));
            assert!((Grid::area(a) * ab - Grid::area(b) * ba).abs() < 1e-15);
            row += ab;
        }
        assert!((row - 1.0).abs() < 1e-12, "{row}");
    }
}

#[test]
fn a_view_factor_is_the_mean_of_the_point_irradiance() {
    // An independent route: F_ab = 1/(π A_a) ∫ (E/L of b at a point of a) dA, by a midpoint rule
    // on 40 × 40 points (good to 1e-3 next to the shared edge), for a patch against every patch of the other faces. It also holds the
    // bookkeeping of which coordinate is which on perpendicular faces.
    let grid = Grid::new(SIZE, [2, 2, 2]);
    let a = grid.patch(grid.index(BoxFace::XMin, 1, 0));
    let normal = Grid::normal(a.face);
    for j in 0..grid.len() {
        let b = grid.patch(j);
        if b.face == a.face {
            continue;
        }
        let corners = grid.corners(&b);
        let m = 40;
        let mut sum = 0.0;
        for s in 0..m {
            for t in 0..m {
                let p = grid.point(&a, (s as f64 + 0.5) / m as f64, (t as f64 + 0.5) / m as f64);
                sum += contour_irradiance(&corners, &p, &normal);
            }
        }
        let quadrature = sum / (m * m) as f64 / PI;
        let closed = grid.view_factor(&a, &b);
        assert!(
            (quadrature - closed).abs() < 1e-3 * closed.max(0.01),
            "{j}: {quadrature} {closed}"
        );
    }
}

#[test]
fn a_closed_box_absorbs_what_is_emitted() {
    for rho in [0.56, 0.9, 0.95] {
        let solved = solve_radiosity(&BoxCavity::closed(SIZE, rho), &strips(), [5, 4, 6]).unwrap();
        assert!(solved.error_bound() <= RADIOSITY_TOLERANCE);
        let emitted = solved.emitted_w();
        assert!((emitted - 5.0).abs() < 1e-12);
        // The solve conserves the power the patches received, to its tolerance…
        let received = emitted * (1.0 + solved.direct_balance());
        assert!((solved.absorbed_w() / received - 1.0).abs() < 1e-9);
        // …and the patches received what was emitted, to the quadrature of the direct light.
        assert!(
            solved.direct_balance().abs() < 2e-4,
            "{}",
            solved.direct_balance()
        );
    }
}

#[test]
fn the_mean_wall_radiance_is_the_integrating_cavitys() {
    // L̄ = Φ ρ / (π A (1 − ρ)), exact for the area-weighted mean of the reflected light, Φ the
    // power the walls receive. One patch on a wall hides nothing of it; neither does a fine grid.
    for (rho, divisions) in [(0.56, [1, 1, 1]), (0.9, [4, 3, 5]), (0.95, [4, 3, 5])] {
        let cavity = BoxCavity::closed(SIZE, rho);
        let solved = solve_radiosity(&cavity, &strips(), divisions).unwrap();
        let received = solved.emitted_w() * (1.0 + solved.direct_balance());
        let closed = received * rho / (PI * cavity.area() * (1.0 - rho));
        assert!(
            (solved.mean_radiance() / closed - 1.0).abs() < 1e-9,
            "{rho}: {} {closed}",
            solved.mean_radiance()
        );
        // The sweeps the bound promises: about ln(tol (1 − ρ)) / ln ρ.
        let promised = ((RADIOSITY_TOLERANCE * (1.0 - rho)).ln() / rho.ln()).ceil() as usize;
        assert!(
            solved.iterations() <= promised + 2,
            "{}",
            solved.iterations()
        );
    }
}

#[test]
fn the_solution_converges_as_the_patches_shrink() {
    let cavity = BoxCavity::closed([1.0; 3], 0.9);
    let lights = [RectEmitter::of_power(
        Isometry3::translation(0.2, 0.1, 0.7),
        [0.3, 0.02],
        1.0,
    )];
    let at = Point3::new(0.1, -0.05, 0.25);
    let up = Vector3::z();
    let run = |n: usize| {
        let solved = solve_radiosity(&cavity, &lights, [n; 3]).unwrap();
        // A wall point too: the radiance seen across the box from the element.
        let seen = solved.seen(&at, &Vector3::new(1.0, 0.3, 0.2)).unwrap();
        (solved.irradiance(&at, &up).walls, seen.radiance())
    };
    let (coarse, mid, fine) = (run(2), run(4), run(8));
    // The element sees no emitter directly (they face up), the walls light it.
    assert!(fine.0 > 0.0);
    let (d1, d2) = ((coarse.0 - mid.0).abs(), (mid.0 - fine.0).abs());
    assert!(
        d2 < 0.5 * d1 && d2 < 1e-2 * fine.0,
        "{coarse:?} {mid:?} {fine:?}"
    );
    assert!((mid.1 - fine.1).abs() < 0.03 * fine.1, "{mid:?} {fine:?}");
}

#[test]
fn an_element_in_a_uniform_box_gets_pi_l() {
    // The gather of the walls' light, apart from any solve: under walls of radiance 1 an element
    // anywhere inside, facing anywhere, is irradiated by π, each patch cut at its horizon.
    let grid = Grid::new(SIZE, [3, 2, 4]);
    for (p, n) in [
        (Point3::new(0.2, -0.1, 0.3), Vector3::z()),
        (Point3::new(-0.45, 0.3, 1.1), Vector3::new(0.6, 0.0, -0.8)),
        (Point3::new(0.0, 0.0, 0.01), Vector3::new(0.0, 1.0, 0.0)),
    ] {
        let mut sum = 0.0;
        for i in 0..grid.len() {
            sum += contour_irradiance(&grid.corners(&grid.patch(i)), &p, &n);
        }
        assert!((sum - PI).abs() < 1e-12, "{sum}");
    }
}

#[test]
fn an_open_face_returns_nothing() {
    // A strip under an open ceiling, facing up, 1 mm under it: nearly all it emits leaves.
    let mut cavity = BoxCavity::closed([1.0; 3], 0.9);
    cavity.reflectance[BoxFace::Ceiling.index()] = None;
    let lights = [RectEmitter::of_power(
        Isometry3::translation(0.0, 0.0, 0.999),
        [0.2, 0.2],
        1.0,
    )];
    let solved = solve_radiosity(&cavity, &lights, [4; 3]).unwrap();
    assert!((solved.absorbed_w() / solved.emitted_w() - 1.0).abs() < 1e-3);
    let floor = solved.index(BoxFace::Floor, 1, 1);
    assert!(solved.radiance(floor) < 1e-3 * lights[0].radiance);
    let ceiling = solved.index(BoxFace::Ceiling, 0, 0);
    assert_eq!(solved.radiance(ceiling), 0.0);
    // Rays: up beside the strip, the opening; from under it, its back (not an emitter) and so
    // the opening; from above… there is no above. Down: the floor.
    let from = Point3::new(0.3, 0.3, 0.5);
    assert_eq!(solved.seen(&from, &Vector3::z()), Some(BoxSeen::Opening));
    let under = Point3::new(0.0, 0.0, 0.5);
    assert_eq!(solved.seen(&under, &Vector3::z()), Some(BoxSeen::Opening));
    assert!(matches!(
        solved.seen(&under, &-Vector3::z()),
        Some(BoxSeen::Wall { patch, .. }) if solved.patch(patch).face == BoxFace::Floor
    ));
    assert_eq!(solved.seen(&under, &Vector3::zeros()), None);
}

#[test]
fn a_ray_sees_the_front_of_an_emitter() {
    let cavity = BoxCavity::closed([1.0; 3], 0.5);
    let down = Isometry3::from_parts(
        Translation3::new(0.0, 0.0, 0.9),
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), PI),
    );
    let lights = [RectEmitter::of_power(down, [0.2, 0.2], 2.0)];
    let solved = solve_radiosity(&cavity, &lights, [2; 3]).unwrap();
    let seen = solved
        .seen(&Point3::new(0.05, 0.0, 0.1), &Vector3::z())
        .unwrap();
    assert_eq!(
        seen,
        BoxSeen::Emitter {
            index: 0,
            radiance: 2.0 / (PI * 0.04)
        }
    );
    // Beside it, the ceiling behind.
    let beside = solved
        .seen(&Point3::new(0.3, 0.0, 0.1), &Vector3::z())
        .unwrap();
    assert!(matches!(beside, BoxSeen::Wall { patch, radiance }
        if solved.patch(patch).face == BoxFace::Ceiling && radiance > 0.0));
    // A final gather on the floor under it follows the light's profile; the patch has its mean.
    let floor = solved.index(BoxFace::Floor, 1, 1);
    let centre = solved.gathered_radiance(BoxFace::Floor, &Point3::new(0.0, 0.0, 0.0));
    let corner = solved.gathered_radiance(BoxFace::Floor, &Point3::new(0.45, 0.45, 0.0));
    assert!(
        corner < solved.radiance(floor) && solved.radiance(floor) < centre,
        "{corner} {} {centre}",
        solved.radiance(floor)
    );
    // Under it the direct light is the strip's: E = L · (E/L of the square overhead).
    let e = solved.irradiance(&Point3::new(0.0, 0.0, 0.1), &Vector3::z());
    let s = 0.1 / 0.1_f64.hypot(0.8);
    assert!((e.direct - lights[0].radiance * 4.0 * s * s.atan()).abs() < 1e-12);
}

#[test]
fn bad_input_is_refused() {
    let ok = BoxCavity::closed([1.0; 3], 0.9);
    assert!(solve_radiosity(&ok, &[], [2; 3]).is_ok());
    assert!(solve_radiosity(&BoxCavity::closed([1.0, 0.0, 1.0], 0.9), &[], [2; 3]).is_err());
    assert!(solve_radiosity(&BoxCavity::closed([1.0; 3], 1.0), &[], [2; 3]).is_err());
    assert!(solve_radiosity(&ok, &[], [2, 0, 2]).is_err());
    let flat = RectEmitter {
        box_se3_emitter: Isometry3::identity(),
        size_m: [0.1, 0.0],
        radiance: 1.0,
    };
    assert!(solve_radiosity(&ok, &[flat], [2; 3]).is_err());
}

#[test]
fn an_element_on_the_floor_takes_nothing_from_the_floor() {
    let solved = solve_radiosity(&BoxCavity::closed(SIZE, 0.8), &strips(), [4, 4, 4]).unwrap();
    let (on, above) = (Point3::new(0.1, 0.05, 0.0), Point3::new(0.1, 0.05, 1e-7));
    let lying = solved.irradiance_on(BoxFace::Floor, &on, &Vector3::z());
    let raised = solved.irradiance(&above, &Vector3::z());
    assert!(
        (lying.walls / raised.walls - 1.0).abs() < 1e-5,
        "{lying:?} {raised:?}"
    );
    // Lambert's formula alone gives the floor's patch under it a whole hemisphere, π L.
    let floor = solved.radiance(solved.index(BoxFace::Floor, 2, 2));
    let naive = solved.irradiance(&on, &Vector3::z());
    assert!((naive.walls - lying.walls - PI * floor).abs() < 1e-9 * naive.walls);
}
