//! The real study's laws fitted to a measurement: the blur shift `c σ`, the blur-gradient bias
//! `κ σ ∇σ` and the pupil walk, three ways, and the spot's own statistics.
//!
//! 1. **Against the truth**: `detected − true projection ≈ c σ + κ σ∇σ`. What the blur does to
//!    the detector, the camera known exactly (pupil walk included).
//! 2. **A central camera**: `detected − paraxial projection ≈ c σ + κ σ∇σ + camera`. What a
//!    calibration with a central camera would call blur shift and κ. What it may refit of the
//!    camera is stood in for by camera-fixed fields ([`camera_fields`]): focal length, principal
//!    point, `k1`, `k2`, the sensor tilt's two perspective terms, and the projection centre's
//!    place along the lens axis.
//! 3. **A central camera with a pupil walk**: the same plus `e · ∂(projection)/∂e`.
//!
//! Fits 2 and 3 also give every view the two moves of its target that look the same in each
//! camera of a ring (along the rig's axis and about it): what the rig's one target pose per view
//! can absorb of a bias all its cameras share. The stand-in is still partial: the study has one
//! camera, and a calibration solves the six with their own intrinsics and the rig's geometry.

use etendue_synth::blur::reference::Spot;
use nalgebra::{DMatrix, DVector, Matrix2};

use super::cells;

const SIZE: [f64; 2] = [cells::SIZE[0] as f64, cells::SIZE[1] as f64];

/// One detected feature of one view.
#[derive(Clone, Copy, Debug)]
pub struct Record {
    pub view: usize,
    /// The true projection: the chief ray, through the walked pupil.
    pub truth: [f64; 2],
    /// The paraxial projection (the central camera's).
    pub paraxial: [f64; 2],
    /// The detected centre.
    pub detected: [f64; 2],
    /// The detector's blur σ, px.
    pub sigma_px: f64,
    /// The geometric spot.
    pub spot: Spot,
    /// The signed distance from the plane in focus, m (positive beyond it).
    pub defocus_m: f64,
    /// The true projection's move per metre of pupil walk, px/m.
    pub walk_basis: [f64; 2],
}

impl Record {
    const FIELDS: usize = 21;

    /// The record as a line of numbers.
    pub fn line(&self) -> String {
        let s = &self.spot;
        let c = &s.covariance_px2;
        let mut v = vec![self.view as f64];
        v.extend(self.truth);
        v.extend(self.paraxial);
        v.extend(self.detected);
        v.extend([
            self.sigma_px,
            s.transmitted,
            s.centroid_px.x,
            s.centroid_px.y,
        ]);
        v.extend([c[(0, 0)], c[(0, 1)], c[(1, 1)]]);
        v.extend(s.third_px3);
        v.push(self.defocus_m);
        v.extend(self.walk_basis);
        v.iter()
            .map(|x| format!("{x:e}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// The record of a [`Record::line`].
    pub fn parse(line: &str) -> Option<Self> {
        let v: Vec<f64> = line
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        (v.len() == Self::FIELDS).then(|| Self {
            view: v[0] as usize,
            truth: [v[1], v[2]],
            paraxial: [v[3], v[4]],
            detected: [v[5], v[6]],
            sigma_px: v[7],
            spot: Spot {
                transmitted: v[8],
                centroid_px: [v[9], v[10]].into(),
                covariance_px2: Matrix2::new(v[11], v[12], v[12], v[13]),
                third_px3: [v[14], v[15], v[16], v[17]],
            },
            defocus_m: v[18],
            walk_basis: [v[19], v[20]],
        })
    }
}

/// A fit of the laws: the blur shift `c = (u, v)`, κ and the walk `e` (mm per tan²θ; NaN when
/// not fitted), their formal standard errors (features taken as independent, so too small), and
/// what is left, 2-D RMS px.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub c: [f64; 2],
    pub kappa: f64,
    pub kappa_se: f64,
    pub walk_mm: f64,
    pub walk_se: f64,
    pub left_rms: f64,
}

/// A measurement's summary.
#[derive(Clone, Copy, Debug)]
pub struct Summary {
    /// Features in the fits.
    pub n: usize,
    /// The detector's σ: median and largest, px.
    pub sigma: [f64; 2],
    /// The bias (detected − true projection), 2-D RMS px.
    pub bias_rms: f64,
    /// The three fits of the module docs.
    pub truth: Fit,
    pub central: Fit,
    pub walked: Fit,
    /// `detected − paraxial` after the camera's fields alone, 2-D RMS px: what the laws start from.
    pub central_rms: f64,
    /// That residual by depth, mean px over the three nearest views and over the three farthest:
    /// its `v` component in the image's top 30 % and bottom 30 %, and its component toward the
    /// image centre in the left and right 20 %.
    pub top_v: [f64; 2],
    pub bottom_v: [f64; 2],
    pub sides_inward: [f64; 2],
    /// The spot's centroid minus the true projection, in units of its σ, along `v`: mean nearer
    /// than focus and beyond it.
    pub centroid_v_sides: [f64; 2],
    /// The same along the image's radial direction (outward positive).
    pub centroid_radial_sides: [f64; 2],
    /// The spot's skewness along the image's radial direction (third central moment / σ³), mean
    /// over the features with a spot σ above 0.5 px.
    pub skew_radial: f64,
    /// The mean fraction of the pupil the lens passes.
    pub transmitted: f64,
}

/// `∇σ` at every record (px per px): each view's `σ²` fitted by a quadratic in the pixel, so
/// `∇σ = ∇σ² / 2σ`. The real study took a plane through σ at a marker's 8 neighbours.
fn sigma_gradients(records: &[Record]) -> Vec<[f64; 2]> {
    let mut out = vec![[0.0; 2]; records.len()];
    let views = records.iter().map(|r| r.view).max().map_or(0, |v| v + 1);
    let norm = |r: &Record| [r.detected[0] / SIZE[0] - 0.5, r.detected[1] / SIZE[0] - 0.5];
    for view in 0..views {
        let idx: Vec<usize> = (0..records.len())
            .filter(|&i| records[i].view == view)
            .collect();
        if idx.len() < 8 {
            continue;
        }
        let mut a = DMatrix::zeros(idx.len(), 6);
        let mut b = DVector::zeros(idx.len());
        for (row, &i) in idx.iter().enumerate() {
            let [x, y] = norm(&records[i]);
            for (k, v) in [1.0, x, y, x * x, x * y, y * y].into_iter().enumerate() {
                a[(row, k)] = v;
            }
            b[row] = records[i].sigma_px.powi(2);
        }
        let Ok(p) = a.svd(true, true).solve(&b, 1e-12) else {
            continue;
        };
        for &i in &idx {
            let [x, y] = norm(&records[i]);
            let d = [
                (p[1] + 2.0 * p[3] * x + p[4] * y) / SIZE[0],
                (p[2] + p[4] * x + 2.0 * p[5] * y) / SIZE[0],
            ];
            let s = records[i].sigma_px;
            out[i] = [d[0] / (2.0 * s), d[1] / (2.0 * s)];
        }
    }
    out
}

type Basis = Vec<[f64; 2]>;

/// The least-squares coefficients of `target ≈ Σ basis_k · x_k` over both image axes, their
/// formal standard errors, and the 2-D RMS left.
fn regress(targets: &[[f64; 2]], bases: &[&Basis]) -> (Vec<f64>, Vec<f64>, f64, Basis) {
    let (n, p) = (targets.len(), bases.len());
    let mut a = DMatrix::zeros(2 * n, p);
    let mut b = DVector::zeros(2 * n);
    for i in 0..n {
        for axis in 0..2 {
            b[2 * i + axis] = targets[i][axis];
            for (k, basis) in bases.iter().enumerate() {
                a[(2 * i + axis, k)] = basis[i][axis];
            }
        }
    }
    // Columns scaled to unit norm, so that pixels and metres condition alike.
    let scale: Vec<f64> = (0..p).map(|k| a.column(k).norm().max(1e-300)).collect();
    for (k, s) in scale.iter().enumerate() {
        a.column_mut(k).scale_mut(1.0 / s);
    }
    let x = a
        .clone()
        .svd(true, true)
        .solve(&b, 1e-10)
        .unwrap_or_else(|_| DVector::zeros(p));
    let left = &a * &x - &b;
    let rss = left.norm_squared();
    let dof = (2 * n).saturating_sub(p).max(1) as f64;
    let inv = (a.transpose() * &a)
        .pseudo_inverse(1e-12)
        .unwrap_or_else(|_| DMatrix::zeros(p, p));
    (
        (0..p).map(|k| x[k] / scale[k]).collect(),
        (0..p)
            .map(|k| (inv[(k, k)] * rss / dof).sqrt() / scale[k])
            .collect(),
        (rss / n.max(1) as f64).sqrt(),
        (0..n).map(|i| [-left[2 * i], -left[2 * i + 1]]).collect(),
    )
}

/// The camera-fixed fields a central camera's calibration can absorb, at every record, with
/// `field` the tangents of a pixel's chief ray to the lens axis: the focal length `(x, y)`, the
/// principal point, `k1` and `k2` (`(x, y) r²`, `(x, y) r⁴`), the two perspective terms of a
/// sensor tilt (`(x², xy)`, `(xy, y²)`), and the projection centre moved along the lens axis. The
/// last is the walk's field without its `tan²θ`: a pupil centred off the axis by a constant
/// times the field angle's tangent is a centre of projection somewhere else on the axis.
fn camera_fields(records: &[Record], field: &dyn Fn([f64; 2]) -> [f64; 2]) -> Vec<Basis> {
    let xy: Vec<[f64; 2]> = records.iter().map(|r| field(r.paraxial)).collect();
    let each = |f: &dyn Fn([f64; 2], &Record) -> [f64; 2]| -> Basis {
        records.iter().zip(&xy).map(|(r, t)| f(*t, r)).collect()
    };
    vec![
        each(&|t, _| t),
        each(&|_, _| [1.0, 0.0]),
        each(&|_, _| [0.0, 1.0]),
        each(&|[x, y], _| [x * (x * x + y * y), y * (x * x + y * y)]),
        each(&|[x, y], _| {
            let r2 = x * x + y * y;
            [x * r2 * r2, y * r2 * r2]
        }),
        each(&|[x, y], _| [x * x, x * y]),
        each(&|[x, y], _| [x * y, y * y]),
        each(&|[x, y], r| {
            let t2 = x * x + y * y;
            if t2 > 1e-5 {
                r.walk_basis.map(|w| w / t2 * 1e-3)
            } else {
                [0.0; 2]
            }
        }),
    ]
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    if n == 0 { f64::NAN } else { sum / n as f64 }
}

/// The laws fitted to `records`: the features the detector gave a blur σ for (it gives none to a
/// ring blurred beyond a quarter of its outer radius, and the real calibration has none either).
pub fn summarise(
    records: &[Record],
    field: &dyn Fn([f64; 2]) -> [f64; 2],
    pose: &dyn Fn(&Record) -> [[f64; 2]; 2],
) -> Summary {
    let gradients = sigma_gradients(records);
    let n = records.len();
    let centre = [SIZE[0] / 2.0, SIZE[1] / 2.0];
    let off = |from: fn(&Record) -> [f64; 2]| -> Basis {
        records
            .iter()
            .map(|r| {
                let f = from(r);
                [r.detected[0] - f[0], r.detected[1] - f[1]]
            })
            .collect()
    };
    let (bias, from_paraxial) = (off(|r| r.truth), off(|r| r.paraxial));
    let each = |f: &dyn Fn(&Record, usize) -> [f64; 2]| -> Basis {
        records.iter().enumerate().map(|(i, r)| f(r, i)).collect()
    };
    let shift_u = each(&|r, _| [r.sigma_px, 0.0]);
    let shift_v = each(&|r, _| [0.0, r.sigma_px]);
    let gradient = each(&|r, i| gradients[i].map(|g| g * r.sigma_px));
    let walk = each(&|r, _| r.walk_basis);
    let mut intrinsics = camera_fields(records, field);
    // `P29_REFIT=intrinsics`: a poorer refit, of the focal length, the principal point, `k1` and
    // `k2` only, to see what a field the camera model lacks does to κ and c.
    let poorer = std::env::var("P29_REFIT").is_ok_and(|v| v == "intrinsics");
    if poorer {
        intrinsics.truncate(5);
    }
    // Each view's two target moves.
    let moves: Vec<[[f64; 2]; 2]> = records.iter().map(pose).collect();
    let views = if poorer {
        0
    } else {
        records.iter().map(|r| r.view + 1).max().unwrap_or(0)
    };
    for view in 0..views {
        for k in 0..2 {
            let basis: Basis = records
                .iter()
                .zip(&moves)
                .map(|(r, m)| if r.view == view { m[k] } else { [0.0; 2] })
                .collect();
            if basis.iter().any(|b| b != &[0.0; 2]) {
                intrinsics.push(basis);
            }
        }
    }
    let fit = |targets: &Basis, with_intrinsics: bool, with_walk: bool| -> Fit {
        let mut bases: Vec<&Basis> = vec![&shift_u, &shift_v, &gradient];
        if with_walk {
            bases.push(&walk);
        }
        if with_intrinsics {
            bases.extend(intrinsics.iter());
        }
        let (x, se, left_rms, _) = regress(targets, &bases);
        Fit {
            c: [x[0], x[1]],
            kappa: x[2],
            kappa_se: se[2],
            walk_mm: if with_walk { x[3] * 1e3 } else { f64::NAN },
            walk_se: if with_walk { se[3] * 1e3 } else { f64::NAN },
            left_rms,
        }
    };
    let (_, _, central_rms, central_left) =
        regress(&from_paraxial, &intrinsics.iter().collect::<Vec<_>>());
    // The central camera's residual by depth: the three nearest views against the three farthest.
    let views = records.iter().map(|r| r.view).max().unwrap_or(0);
    let by_depth = |f: &dyn Fn(&Record, [f64; 2]) -> Option<f64>| {
        [true, false].map(|near| {
            mean(
                records
                    .iter()
                    .zip(&central_left)
                    .filter(|(r, _)| {
                        if near {
                            r.view <= 2
                        } else {
                            r.view + 2 >= views
                        }
                    })
                    .filter_map(|(r, left)| f(r, *left)),
            )
        })
    };
    let top_v = by_depth(&|r, left| (r.truth[1] < SIZE[1] * 0.3).then_some(left[1]));
    let bottom_v = by_depth(&|r, left| (r.truth[1] > SIZE[1] * 0.7).then_some(left[1]));
    let sides_inward = by_depth(&|r, left| {
        let x = r.truth[0] - SIZE[0] / 2.0;
        (x.abs() > SIZE[0] * 0.3).then_some(-left[0] * x.signum())
    });

    let mut sigmas: Vec<f64> = records.iter().map(|r| r.sigma_px).collect();
    sigmas.sort_by(f64::total_cmp);
    let blurred = |r: &&Record| r.spot.sigma_px() > 0.5;
    let radial = |r: &Record| {
        let d = nalgebra::Vector2::new(r.truth[0] - centre[0], r.truth[1] - centre[1]);
        (d.norm() > 30.0).then(|| d.normalize())
    };
    let sides = |f: &dyn Fn(&Record) -> Option<f64>| {
        [true, false].map(|near| {
            mean(
                records
                    .iter()
                    .filter(blurred)
                    .filter(|r| (r.defocus_m < 0.0) == near)
                    .filter_map(f),
            )
        })
    };
    Summary {
        n,
        sigma: [
            sigmas.get(n / 2).copied().unwrap_or(f64::NAN),
            sigmas.last().copied().unwrap_or(f64::NAN),
        ],
        bias_rms: (bias.iter().map(|b| b[0] * b[0] + b[1] * b[1]).sum::<f64>() / n.max(1) as f64)
            .sqrt(),
        truth: fit(&bias, false, false),
        central: fit(&from_paraxial, true, false),
        walked: fit(&from_paraxial, true, true),
        central_rms,
        top_v,
        bottom_v,
        sides_inward,
        centroid_v_sides: sides(&|r| Some(r.spot.centroid_px.y / r.spot.sigma_px())),
        centroid_radial_sides: sides(&|r| {
            radial(r).map(|d| r.spot.centroid_px.dot(&d) / r.spot.sigma_px())
        }),
        skew_radial: mean(
            records.iter().filter(blurred).filter_map(|r| {
                radial(r).map(|d| r.spot.third_along(&d) / r.spot.sigma_px().powi(3))
            }),
        ),
        transmitted: mean(records.iter().map(|r| r.spot.transmitted)),
    }
}
