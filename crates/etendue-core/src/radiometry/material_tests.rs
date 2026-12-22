use super::*;
use etendue_scene::{CoverSpec, SpecularSpec};

fn paper() -> SurfaceSpec {
    SurfaceSpec {
        white_reflectance: 0.8,
        black_reflectance: 0.05,
        specular: None,
        cover: None,
    }
}

fn glass(finish: CoverFinish) -> SurfaceSpec {
    SurfaceSpec {
        cover: Some(CoverSpec {
            thickness_m: 0.001,
            refractive_index: 1.5,
            finish,
            laser_scatter: None,
        }),
        ..paper()
    }
}

fn at(light_deg: f64, view_deg: f64) -> Geometry {
    Geometry {
        light_rad: light_deg.to_radians(),
        view_rad: view_deg.to_radians(),
        light_size_rad: 0.05,
        depolarisation: 1.0,
        light_film: None,
        camera_film: None,
    }
}

fn film(deg: f64) -> Option<FilmSpec> {
    Some(FilmSpec {
        angle_rad: deg.to_radians(),
        transmittance: 1.0,
        extinction: f64::INFINITY,
    })
}

#[test]
fn bare_paper_is_lambertian() {
    let r = evaluate(&paper(), &at(40.0, 10.0)).unwrap();
    for s in &r.curve {
        assert!((s.white - 0.8 / core::f64::consts::PI).abs() < 1e-15);
        assert!(s.mirrored == 0.0 && s.polarised < 1e-12);
        assert!((s.contrast - 0.75 / 0.85).abs() < 1e-12);
    }
    assert_eq!((r.mirror_reflectance, r.shift_m), (0.0, 0.0));
}

#[test]
fn a_clear_cover_mirrors_in_one_direction_and_crossed_films_clear_it() {
    let surface = glass(CoverFinish::Clear);
    let r = evaluate(&surface, &at(20.0, -20.0)).unwrap();
    let peak = r
        .curve
        .iter()
        .max_by(|a, b| a.mirrored.total_cmp(&b.mirrored))
        .unwrap();
    assert!((peak.view_rad.to_degrees() + 20.0).abs() <= 1.0);
    // On the glare the print is lost; across the plane of incidence films recover it.
    assert!(r.films.none.contrast < 0.1, "{:?}", r.films.none);
    assert!(r.films.crossed.contrast > 0.8, "{:?}", r.films.crossed);
    assert!(r.films.parallel.contrast < r.films.none.contrast);
    assert!(r.shift_m > 0.0);
}

#[test]
fn glare_at_brewsters_angle_is_fully_polarised() {
    let deg = 1.5_f64.atan().to_degrees();
    let mut surface = glass(CoverFinish::Clear);
    (surface.white_reflectance, surface.black_reflectance) = (0.0, 0.0);
    let r = evaluate(&surface, &at(deg, -deg)).unwrap();
    assert!(
        (r.seen.polarised - 1.0).abs() < 1e-9,
        "{}",
        r.seen.polarised
    );
    // A film in the plane of incidence passes none of it.
    let g = Geometry {
        camera_film: film(90.0),
        ..at(deg, -deg)
    };
    assert!(evaluate(&surface, &g).unwrap().mirror_reflectance < 1e-28);
}

#[test]
fn light_and_viewer_may_change_places() {
    let surface = SurfaceSpec {
        specular: Some(SpecularSpec {
            refractive_index: 1.57,
            lobe_fwhm_rad: 0.3,
        }),
        ..paper()
    };
    for s in [
        surface,
        glass(CoverFinish::AntiGlare { lobe_fwhm_rad: 0.3 }),
    ] {
        let (a, b) = (at(50.0, 15.0), at(15.0, 50.0));
        let (a, b) = (
            evaluate(&s, &a).unwrap().seen,
            evaluate(&s, &b).unwrap().seen,
        );
        // The trapped light in the transfer is for the same print, so it cancels.
        assert!((a.white / b.white - 1.0).abs() < 1e-12);
        assert!((a.mirrored / b.mirrored - 1.0).abs() < 1e-12);
    }
}

/// The surface never sends back more than it gets.
#[test]
fn energy_is_conserved() {
    let s = SurfaceSpec {
        white_reflectance: 1.0,
        ..glass(CoverFinish::AntiGlare { lobe_fwhm_rad: 0.4 })
    };
    for deg in [0.0, 30.0, 60.0] {
        let l = evaluate(&s, &at(deg, 0.0)).unwrap().lobes;
        let (dt, dp) = (2f64.to_radians(), core::f64::consts::TAU / AZIMUTHS as f64);
        let mut sum = 0.0;
        for (i, t) in l.polar_rad.iter().enumerate() {
            for j in 0..AZIMUTHS {
                let k = i * AZIMUTHS + j;
                sum += (l.white[k] + l.mirrored[k]) * t.sin() * t.cos() * dt * dp;
            }
        }
        assert!(sum < 1.01 && sum > 0.8, "{deg}°: {sum}");
    }
}

#[test]
fn a_bad_geometry_is_refused() {
    for g in [at(90.0, 0.0), at(10.0, -90.0), at(f64::NAN, 0.0)] {
        assert!(evaluate(&paper(), &g).is_err());
    }
    let g = Geometry {
        light_film: Some(FilmSpec {
            angle_rad: 0.0,
            transmittance: 0.0,
            extinction: 2.0,
        }),
        ..at(10.0, 0.0)
    };
    assert!(evaluate(&paper(), &g).is_err());
}
