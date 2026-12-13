//! The discrete kernels of the blur operator: the Keys cubic, the defocus disc
//! integrated against it, and the Gaussian integrated against it.
//!
//! # Why the Keys cubic
//!
//! The operator's input is a sampled image whose samples are already integrated over each pixel
//! (the box remap, ADR 0004): it holds the pixel aperture. Blurring it by a continuous PSF `k`
//! means convolving a continuous reconstruction `f(x) = Σ_j f_j φ(x − j)` of the samples with
//! `k`, which is the discrete sum `Σ_j f_j (k ∗ φ)(q − j)`. The reconstruction `φ` must add no
//! blur of its own, or the pixel aperture is counted twice:
//! - the box (`k ∗ box` sampled, an area-coverage "anti-aliased" disc) adds `1/12` px² per axis
//!   on a large disc and none on a tiny one, and its centroid locks to the pixel grid;
//! - the tent (bilinear) adds `1/6`;
//! - the Keys cubic (`a = −½`, Catmull–Rom) reproduces polynomials up to degree two, so
//!   `Σ_n φ(n − x) nᵏ = xᵏ` for `k ≤ 2`, exactly, at every sub-pixel position `x`.
//!
//! With the Keys cubic the discrete kernel `W(n) = (k ∗ φ₂)(n − c)` (φ₂ its tensor product) has
//! exactly the zeroth, first and second moments of `k` shifted by `c`: its weights sum to one, its
//! centroid is `c` to rounding wherever `c` falls between pixels, and its covariance is `k`'s.
//! The integral over `k` is a quadrature whose nodes reproduce `k`'s first two moments exactly
//! (below), so these hold for the quadrature too; the quadrature only shapes the kernel's higher
//! moments, which its node spacing controls.

use super::shape::Shape;

/// The Keys cubic convolution kernel with `a = −½` (Catmull–Rom), support `(−2, 2)`.
#[must_use]
pub(crate) fn keys(x: f64) -> f64 {
    let t = x.abs();
    if t < 1.0 {
        (1.5 * t - 2.5) * t * t + 1.0
    } else if t < 2.0 {
        ((-0.5 * t + 2.5) * t - 4.0) * t + 2.0
    } else {
        0.0
    }
}

/// The four taps `floor(x) − 1 … floor(x) + 2` of a sample at `x` and their Keys weights.
#[inline]
pub(crate) fn keys_taps(x: f64) -> (i64, [f64; 4]) {
    let base = x.floor();
    let f = x - base;
    // φ(n − x) for n = base − 1 … base + 2, i.e. at offsets 1 + f, f, 1 − f, 2 − f.
    let w = [keys(1.0 + f), keys(f), keys(1.0 - f), keys(2.0 - f)];
    (base as i64 - 1, w)
}

/// Gauss–Legendre nodes and weights on `[0, 1]` (weights sum to 1), by Newton's method on the
/// Legendre polynomial.
pub(crate) fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    (0..n)
        .map(|i| {
            let mut x = libm::cos(std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5));
            let mut dp = 1.0;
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
            ((1.0 - x) / 2.0, 1.0 / ((1.0 - x * x) * dp * dp))
        })
        .collect()
}

/// A quadrature of the uniform unit disc: points `u` and weights summing to 1.
///
/// A product rule in polar coordinates: Gauss–Legendre in `t = r²` (the disc's area measure,
/// `n_r` nodes) by the trapezoid rule in the angle (`n_θ ≥ 4` points, offset by half a step). It
/// integrates `1`, `u` and `u uᵀ` exactly (`E[u] = 0`, `E[u uᵀ] = I/4`) for every `n_r ≥ 1`,
/// `n_θ ≥ 3`, so a kernel built from it has the disc's first two moments exactly.
#[derive(Clone, Debug)]
pub(crate) struct DiscRule {
    pub points: Vec<[f64; 2]>,
    pub weight: Vec<f64>,
}

impl DiscRule {
    pub(crate) fn new(n_r: usize, n_theta: usize) -> Self {
        let radial = gauss_legendre(n_r.max(1));
        let n_theta = n_theta.max(4);
        let mut points = Vec::with_capacity(radial.len() * n_theta);
        let mut weight = Vec::with_capacity(radial.len() * n_theta);
        for &(t, w) in &radial {
            let r = t.sqrt();
            for k in 0..n_theta {
                let phi = std::f64::consts::TAU * (k as f64 + 0.5) / n_theta as f64;
                points.push([r * libm::cos(phi), r * libm::sin(phi)]);
                weight.push(w / n_theta as f64);
            }
        }
        Self { points, weight }
    }
}

/// The largest node counts of the disc rule: beyond them a disc is sampled more sparsely than
/// [`DEFAULT_NODE_SPACING_PX`] (its moments stay exact).
pub(crate) const MAX_RADIAL_NODES: usize = 48;
/// See [`MAX_RADIAL_NODES`].
pub(crate) const MAX_ANGULAR_NODES: usize = 256;

/// The default largest spacing of the disc rule's nodes on the image, px.
pub(crate) const DEFAULT_NODE_SPACING_PX: f64 = 1.0;

/// The node counts `(n_r, n_θ)` that sample an ellipse of largest semi-axis `a` px at about
/// `spacing` px.
pub(crate) fn node_counts(a: f64, spacing: f64) -> (usize, usize) {
    let n_r = ((a / spacing).ceil() as usize).clamp(1, MAX_RADIAL_NODES);
    let n_theta =
        ((std::f64::consts::TAU * a / spacing).ceil() as usize).clamp(4, MAX_ANGULAR_NODES);
    (n_r, n_theta)
}

/// The symmetric square root of a 2 × 2 covariance `[xx, xy, yy]` (clamped to positive
/// semi-definite), and its largest eigenvalue.
pub(crate) fn sqrt_psd(c: [f64; 3]) -> ([f64; 3], f64) {
    let [a, b, d] = c;
    let mean = 0.5 * (a + d);
    let diff = 0.5 * (a - d);
    let r = (diff * diff + b * b).sqrt();
    let (l1, l2) = ((mean + r).max(0.0), (mean - r).max(0.0));
    let (s1, s2) = (l1.sqrt(), l2.sqrt());
    if r == 0.0 {
        return ([s1, 0.0, s1], l1);
    }
    // Eigenvector of l1: (cos θ, sin θ) with tan 2θ = 2b / (a − d).
    let (c2, s2t) = (diff / r, b / r);
    // cos²θ = (1 + cos 2θ)/2, sin²θ = (1 − cos 2θ)/2, sinθ cosθ = sin 2θ / 2.
    let (cc, ss, cs) = (0.5 * (1.0 + c2), 0.5 * (1.0 - c2), 0.5 * s2t);
    ([s1 * cc + s2 * ss, (s1 - s2) * cs, s1 * ss + s2 * cc], l1)
}

/// The buffers [`defocus_kernel`] reuses: the nodes on the image, their weights, the kernel.
#[derive(Default)]
pub(crate) struct KernelScratch {
    nodes: Vec<[f64; 2]>,
    weights: Vec<f64>,
    pub(crate) kernel: Vec<f64>,
}

/// The weighted mean and covariance `[xx, xy, yy]` of `nodes`.
fn node_moments(nodes: &[[f64; 2]], weights: &[f64]) -> ([f64; 2], [f64; 3]) {
    let mut mean = [0.0; 2];
    for (x, &w) in nodes.iter().zip(weights) {
        mean[0] += w * x[0];
        mean[1] += w * x[1];
    }
    let mut c = [0.0; 3];
    for (x, &w) in nodes.iter().zip(weights) {
        let (dx, dy) = (x[0] - mean[0], x[1] - mean[1]);
        c[0] += w * dx * dx;
        c[1] += w * dx * dy;
        c[2] += w * dy * dy;
    }
    (mean, c)
}

/// The discrete defocus kernel of one pixel: the projective disc ([`crate::blur::shape`],
/// `shape`, built from the covariance and the perspective part of the offset), brightened along
/// the fill offset `fill` (px) by a linear density ramp, with covariance `cov` (px²) and centroid
/// `centroid` (px) from the chief ray, integrated against the Keys cubic. Written into
/// `scratch.kernel` (row-major, `size × size`, the chief ray at the centre tap
/// `(size/2, size/2)`); returns `size`.
///
/// The disc rule's nodes are mapped onto the shape; the ramp `1 + a·(x − x̄)` that moves their
/// mean by `fill` reweights them (`a = Σ_n⁻¹ fill`, clamped to stay positive); then the affine
/// map that gives their weighted mean and covariance exactly `centroid` and `cov` moves them (the
/// map is non-linear, so the rule alone has them only to its quadrature error): the kernel's
/// first two moments are exact. `rule` must sample the unit disc at the spacing the shape needs
/// ([`node_counts`]).
pub(crate) fn defocus_kernel(
    shape: &Shape,
    cov: [f64; 3],
    centroid: [f64; 2],
    fill: [f64; 2],
    rule: &DiscRule,
    scratch: &mut KernelScratch,
) -> usize {
    let KernelScratch {
        nodes,
        weights,
        kernel: out,
    } = scratch;
    nodes.clear();
    nodes.extend(rule.points.iter().map(|u| shape.map(*u)));
    weights.clear();
    weights.extend_from_slice(&rule.weight);
    let (mut mean, mut c) = node_moments(nodes, weights);
    let det = c[0] * c[2] - c[1] * c[1];
    if fill != [0.0; 2] && det > 1e-12 * (c[0] + c[2]) * (c[0] + c[2]) && det > 0.0 {
        let a = [
            (c[2] * fill[0] - c[1] * fill[1]) / det,
            (c[0] * fill[1] - c[1] * fill[0]) / det,
        ];
        let mut total = 0.0;
        for (x, w) in nodes.iter().zip(weights.iter_mut()) {
            *w *= (1.0 + a[0] * (x[0] - mean[0]) + a[1] * (x[1] - mean[1])).max(0.0);
            total += *w;
        }
        for w in weights.iter_mut() {
            *w /= total;
        }
        (mean, c) = node_moments(nodes, weights);
    }
    // L = Σ_t^½ Σ_n^(−½), when the nodes span the plane.
    let (target_root, _) = sqrt_psd(cov);
    let det = c[0] * c[2] - c[1] * c[1];
    // A degenerate footprint (a line: the nodes' covariance singular to rounding) keeps its
    // nodes, moved to the centroid.
    let l = if det > 1e-12 * (c[0] + c[2]) * (c[0] + c[2]) && det > 0.0 {
        let (nr, _) = sqrt_psd(c);
        let d = nr[0] * nr[2] - nr[1] * nr[1];
        let inv = [nr[2] / d, -nr[1] / d, nr[0] / d];
        let [a, b, e] = target_root;
        let l = [
            a * inv[0] + b * inv[1],
            a * inv[1] + b * inv[2],
            b * inv[0] + e * inv[1],
            b * inv[1] + e * inv[2],
        ];
        if l.iter().all(|v| v.is_finite()) {
            l
        } else {
            [1.0, 0.0, 0.0, 1.0]
        }
    } else {
        [1.0, 0.0, 0.0, 1.0]
    };
    let mut reach: f64 = 0.0;
    for x in nodes.iter_mut() {
        let (dx, dy) = (x[0] - mean[0], x[1] - mean[1]);
        *x = [
            centroid[0] + l[0] * dx + l[1] * dy,
            centroid[1] + l[2] * dx + l[3] * dy,
        ];
        reach = reach.max(x[0].abs()).max(x[1].abs());
    }
    let reach = reach.ceil() as usize + 2;
    let size = 2 * reach + 1;
    out.clear();
    out.resize(size * size, 0.0);
    let half = reach as f64;
    for (x, &w) in nodes.iter().zip(weights.iter()) {
        let (bx, wx) = keys_taps(half + x[0]);
        let (by, wy) = keys_taps(half + x[1]);
        for (dy, &vy) in wy.iter().enumerate() {
            let row = (by + dy as i64) as usize * size;
            let wy = w * vy;
            for (dx, &vx) in wx.iter().enumerate() {
                out[row + (bx + dx as i64) as usize] += wy * vx;
            }
        }
    }
    size
}

/// The taps `h(n)`, `n = −K … K`, of a Gaussian of σ `sigma` px integrated against the Keys
/// cubic, `h(n) = ∫ g(t) φ(n − t) dt`: the same moments as the Gaussian (weights summing to one,
/// variance `σ²`), for the spatially invariant part of the PSF. `σ = 0` gives the identity.
#[must_use]
pub(crate) fn gaussian_taps(sigma: f64) -> Vec<f64> {
    if sigma <= 0.0 {
        return vec![1.0];
    }
    // The Gaussian to ±6σ (it holds all but 2e-9 of its weight and 1e-7 of its variance).
    let span = (6.0 * sigma).ceil() as i64;
    let k = span + 2;
    // Gauss–Legendre over each unit interval of t: φ is a cubic between integers, the Gaussian
    // smooth.
    let nodes = gauss_legendre(12);
    let mut taps = vec![0.0; (2 * k + 1) as usize];
    let norm = 1.0 / (sigma * (std::f64::consts::TAU).sqrt());
    for cell in -span..span {
        for &(s, w) in &nodes {
            let t = cell as f64 + s;
            let g = w * norm * libm::exp(-0.5 * t * t / (sigma * sigma));
            let (base, wt) = keys_taps(t);
            for (i, &v) in wt.iter().enumerate() {
                let n = base + i as i64;
                if n.abs() <= k {
                    taps[(n + k) as usize] += g * v;
                }
            }
        }
    }
    let sum: f64 = taps.iter().sum();
    taps.iter().map(|v| v / sum).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_reproduces_quadratics_at_every_phase() {
        for i in 0..20 {
            let x = -3.0 + 0.3137 * f64::from(i);
            let (base, w) = keys_taps(x);
            let moment = |k: i32| -> f64 {
                w.iter()
                    .enumerate()
                    .map(|(d, v)| v * ((base + d as i64) as f64).powi(k))
                    .sum()
            };
            assert!((moment(0) - 1.0).abs() < 1e-14);
            assert!((moment(1) - x).abs() < 1e-13);
            assert!((moment(2) - x * x).abs() < 1e-12);
        }
    }

    #[test]
    fn the_disc_rule_has_the_discs_first_two_moments() {
        for (n_r, n_t) in [(1, 4), (2, 5), (7, 31)] {
            let rule = DiscRule::new(n_r, n_t);
            let mut m = [0.0; 6];
            for (u, w) in rule.points.iter().zip(&rule.weight) {
                m[0] += w;
                m[1] += w * u[0];
                m[2] += w * u[1];
                m[3] += w * u[0] * u[0];
                m[4] += w * u[0] * u[1];
                m[5] += w * u[1] * u[1];
            }
            let want = [1.0, 0.0, 0.0, 0.25, 0.0, 0.25];
            for (a, b) in m.iter().zip(want) {
                assert!((a - b).abs() < 1e-14, "{n_r}×{n_t}: {m:?}");
            }
        }
    }

    #[test]
    fn the_defocus_kernel_has_the_ellipses_moments_wherever_its_centre_falls() {
        let cov = [2.3, -0.7, 1.1];
        let (a, _) = (2.0 * sqrt_psd(cov).1.sqrt(), 0);
        let (n_r, n_t) = node_counts(a, DEFAULT_NODE_SPACING_PX);
        let rule = DiscRule::new(n_r, n_t);
        let mut scratch = KernelScratch::default();
        for (c, fill) in [
            ([0.0, 0.0], [0.0, 0.0]),
            ([0.07, -0.11], [0.0, 0.0]),
            ([-0.2, 0.15], [0.0, 0.0]),
            ([0.37, -0.81], [0.0, 0.0]),
            ([0.05, -0.02], [0.05, -0.02]),
            ([0.3, 0.1], [-0.04, 0.03]),
        ] {
            let shape = Shape::from_moments(cov, [c[0] - fill[0], c[1] - fill[1]]);
            let size = defocus_kernel(&shape, cov, c, fill, &rule, &mut scratch);
            let out = &scratch.kernel;
            let half = (size / 2) as f64;
            let mut m = [0.0; 6];
            for (i, w) in out.iter().enumerate() {
                let (x, y) = ((i % size) as f64 - half, (i / size) as f64 - half);
                m[0] += w;
                m[1] += w * x;
                m[2] += w * y;
                m[3] += w * x * x;
                m[4] += w * x * y;
                m[5] += w * y * y;
            }
            let want = [
                1.0,
                c[0],
                c[1],
                cov[0] + c[0] * c[0],
                cov[1] + c[0] * c[1],
                cov[2] + c[1] * c[1],
            ];
            for (a, b) in m.iter().zip(want) {
                assert!((a - b).abs() < 1e-12, "{c:?}: {m:?} vs {want:?}");
            }
        }
    }

    #[test]
    fn the_square_root_squares_back() {
        for c in [
            [1.0, 0.0, 1.0],
            [2.3, -0.7, 1.1],
            [0.0, 0.0, 0.0],
            [4.0, 1.9, 1.0],
        ] {
            let ([a, b, d], _) = sqrt_psd(c);
            let back = [a * a + b * b, a * b + b * d, b * b + d * d];
            for (x, y) in back.iter().zip(c) {
                assert!((x - y).abs() < 1e-12, "{c:?} → {back:?}");
            }
        }
    }

    #[test]
    fn gaussian_taps_have_the_gaussians_moments() {
        for sigma in [0.0, 0.2, 0.28, 0.6, 1.7] {
            let h = gaussian_taps(sigma);
            let k = (h.len() / 2) as f64;
            let m0: f64 = h.iter().sum();
            let m1: f64 = h.iter().enumerate().map(|(i, v)| v * (i as f64 - k)).sum();
            let m2: f64 = h
                .iter()
                .enumerate()
                .map(|(i, v)| v * (i as f64 - k).powi(2))
                .sum();
            assert!((m0 - 1.0).abs() < 1e-14);
            assert!(m1.abs() < 1e-14);
            assert!(
                (m2 - sigma * sigma).abs() < 1e-6 * sigma * sigma + 1e-15,
                "{sigma}: {m2}"
            );
        }
    }
}
