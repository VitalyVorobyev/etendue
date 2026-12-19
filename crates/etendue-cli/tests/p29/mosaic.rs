//! A view's image through a real lens: every feature of the print imaged by pupil sampling
//! (`blur::reference::RealLens::patch`), each pixel taken from the patch of the feature nearest
//! to it. The lens's maps are local to a feature (a homography per pupil point through the
//! corners of the feature's cell); the print's radiance is the whole board's, so a patch holds
//! its neighbours' ink where their blur reaches it.

use etendue_synth::blur::reference::{Aberrations, PupilRule, RealLens, Spot};
use nalgebra::{Isometry3, Point3};

use super::cells::{Cell, SIZE};

/// A feature in view: where it truly projects, and its spot.
#[derive(Clone, Copy, Debug)]
pub struct Truth {
    /// The true projection: the chief ray, through the walked pupil.
    pub truth: [f64; 2],
    /// The paraxial projection.
    pub paraxial: [f64; 2],
    pub spot: Spot,
    /// The signed distance from the plane in focus, m.
    pub defocus_m: f64,
    /// The true projection's move per metre of pupil walk, px/m.
    pub walk_basis: [f64; 2],
}

/// `f(k)` for `k` in `0..n`, on every core, in order.
pub fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new((0..n).map(|_| None).collect::<Vec<Option<T>>>());
    std::thread::scope(|s| {
        for _ in 0..threads.min(n.max(1)) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= n {
                        break;
                    }
                    let v = f(k);
                    out.lock().expect("no panics holding it")[k] = Some(v);
                }
            });
        }
    });
    out.into_inner()
        .expect("no panics holding it")
        .into_iter()
        .map(|v| v.expect("every task ran"))
        .collect()
}

/// What a view's render needs.
pub struct Scene<'a> {
    pub cell: &'a Cell,
    pub aberrations: Aberrations,
    /// The target's frame in the camera's mechanical frame.
    pub plane: Isometry3<f64>,
    /// The print's radiance at a plane point, m.
    pub radiance: &'a (dyn Fn([f64; 2]) -> f64 + Sync),
    /// The print's feature points on the plane, m, and the spacing of neighbours.
    pub points: &'a [[f64; 2]],
    pub pitch_m: f64,
    pub rule: &'a PupilRule,
    /// The diffraction Gaussian's σ, px.
    pub gaussian_px: f64,
}

/// The view's image (linear radiance, row-major [`SIZE`]) and its features in or near the frame.
pub fn render(scene: &Scene<'_>) -> (Vec<f64>, Vec<Truth>) {
    let lens = RealLens {
        optics: &scene.cell.optics,
        aberrations: scene.aberrations,
    };
    let walked = RealLens {
        optics: &scene.cell.optics,
        aberrations: Aberrations {
            pupil_walk_m: scene.aberrations.pupil_walk_m + 1e-3,
            ..scene.aberrations
        },
    };
    let focus = scene.cell.focus();
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let reach = 80.0;
    let mut features: Vec<([f64; 2], Truth)> = Vec::new();
    for p in scene.points {
        let point = scene.plane * Point3::new(p[0], p[1], 0.0);
        let (Ok(truth), Ok(paraxial), Ok(moved)) = (
            lens.chief_pixel(&point),
            lens.paraxial_pixel(&point),
            walked.chief_pixel(&point),
        ) else {
            continue;
        };
        let inside = truth.x > -reach
            && truth.y > -reach
            && truth.x < w as f64 + reach
            && truth.y < h as f64 + reach;
        let Some(spot) = inside.then(|| lens.spot(&point, scene.rule).ok()).flatten() else {
            continue;
        };
        features.push((
            *p,
            Truth {
                truth: [truth.x, truth.y],
                paraxial: [paraxial.x, paraxial.y],
                spot,
                defocus_m: focus.signed_distance(&point),
                walk_basis: [(moved.x - truth.x) / 1e-3, (moved.y - truth.y) / 1e-3],
            },
        ));
    }
    assert!(!features.is_empty(), "no feature of the print is in view");
    // Each pixel's nearest feature, then each feature's box of pixels.
    let owner: Vec<usize> = parallel(h, |j| {
        (0..w)
            .map(|i| {
                let d = |f: &([f64; 2], Truth)| {
                    (f.1.truth[0] - i as f64).powi(2) + (f.1.truth[1] - j as f64).powi(2)
                };
                (0..features.len())
                    .min_by(|a, b| d(&features[*a]).total_cmp(&d(&features[*b])))
                    .expect("features")
            })
            .collect::<Vec<_>>()
    })
    .into_iter()
    .flatten()
    .collect();
    let mut boxes = vec![[usize::MAX, usize::MAX, 0, 0]; features.len()];
    for j in 0..h {
        for i in 0..w {
            let b = &mut boxes[owner[j * w + i]];
            *b = [b[0].min(i), b[1].min(j), b[2].max(i), b[3].max(j)];
        }
    }
    let patches = parallel(features.len(), |k| {
        let b = boxes[k];
        (b[0] != usize::MAX).then(|| {
            lens.patch(
                &scene.plane,
                features[k].0,
                0.6 * scene.pitch_m,
                scene.radiance,
                scene.rule,
                scene.gaussian_px,
                [b[0] as i64, b[1] as i64],
                [b[2] - b[0] + 1, b[3] - b[1] + 1],
            )
            .expect("a feature's patch")
        })
    });
    let mut image = vec![0.0; w * h];
    for j in 0..h {
        for i in 0..w {
            let k = owner[j * w + i];
            let (b, patch) = (boxes[k], patches[k].as_ref().expect("an owner's patch"));
            image[j * w + i] = patch.at(i - b[0], j - b[1]);
        }
    }
    (image, features.into_iter().map(|f| f.1).collect())
}
