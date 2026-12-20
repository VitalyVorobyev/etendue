//! Radiosity of a box (P28): the light in a matte cell lit by strips, as an analytic reference
//! for the render and a fast model for a study.
//!
//! # The model
//!
//! A rectangular box ([`BoxCavity`]; its frame has the origin at the centre of the
//! floor, `z` up) whose faces are Lambertian, each of one reflectance `ρ < 1`, or **open**: an
//! open face returns nothing, which is what a black one does, so it is solved as `ρ = 0` and
//! reported as dark. The light comes from rectangular Lambertian emitters ([`RectEmitter`], the
//! LED strips), one-sided, which neither reflect nor shade. Each face is cut into equal
//! rectangular patches, and the radiance of the reflected light is taken as constant on a patch.
//!
//! With `Eᵢ` the direct irradiance of patch `i` (its mean over the patch, module `direct`), `Fᵢⱼ` the
//! view factor from `i` to `j` (closed form, module `form_factor`) and `Bᵢ` the exitance of the light
//! `i` reflects,
//!
//! ```text
//! Hᵢ = Eᵢ + Σⱼ Fᵢⱼ Bⱼ,      Bᵢ = ρᵢ Hᵢ,      Lᵢ = Bᵢ / π,
//! ```
//!
//! `Hᵢ` the patch's total irradiance and `Lᵢ` the radiance a camera sees on the wall.
//!
//! # The solve, and its bound
//!
//! `B ← ρ (E + F B)` is iterated from `B = ρE` (Jacobi: each sweep adds one more bounce). The
//! rows of `F` sum to at most 1 (to 1 in the box, where every ray ends on a face), so the map
//! contracts by `ρ_max = max ρᵢ < 1` in the maximum norm and the iterate `k` is within
//! `ρ_max / (1 − ρ_max) · ‖Bₖ − Bₖ₋₁‖∞` of the solution. The iteration stops when that bound is
//! below [`RADIOSITY_TOLERANCE`] times `‖Bₖ‖∞`; [`Radiosity::error_bound`] is the bound it stopped at. It
//! takes about `ln(RADIOSITY_TOLERANCE · (1 − ρ)) / ln ρ` sweeps: 50 at ρ = 0.56, 500 at 0.95.
//!
//! # What is exact
//!
//! In a closed box of one reflectance, whatever the strips' arrangement, the power balance
//! `Φ = (1 − ρ) Σ Aᵢ Hᵢ` fixes the **area-weighted means**: the mean irradiance of the walls is
//! `Φ / (A (1 − ρ))`, and the mean radiance of the reflected light
//!
//! ```text
//! L̄ = Φ ρ / (π A (1 − ρ)),
//! ```
//!
//! of which the bounce `n` carries `Φ ρⁿ / (π A)` (the first, `Φ ρ / (π A)`). These hold for the
//! true light and for the discrete solution alike (they need only `Σᵢ Aᵢ Fᵢⱼ = Aⱼ`: reciprocity
//! and unit row sums, which the closed forms keep to rounding), provided `Σ Aᵢ Eᵢ = Φ`: the one
//! quadrature of the model, [`Radiosity::direct_balance`]. They say nothing about one patch:
//! the walls are not uniform (brighter near a strip), which is what the patches resolve.
//!
//! # Limits
//!
//! No occluders: nothing in the box (a robot, a rig, a target, the strips' own bodies) shades or
//! reflects; a render is the check on that. Matte walls only. The patch radiance is piecewise
//! constant: within about one patch of a strip the wall's radiance is the patch's mean, not its
//! profile ([`Radiosity::gathered_radiance`] gives the profile). Transcendentals go through `libm` and every sum has a fixed order (wasm parity).

mod direct;
mod form_factor;
mod grid;
#[cfg(test)]
mod tests;

use nalgebra::{Point3, Vector3};

use crate::{Error, Result};

use super::polygon_irradiance::contour_irradiance;
pub use direct::RectEmitter;
use grid::Grid;
pub use grid::{BoxFace, BoxPatch};

/// The relative accuracy of the solve (the bound of the module's documentation).
pub const RADIOSITY_TOLERANCE: f64 = 1e-10;

/// A box with matte faces.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BoxCavity {
    /// The interior `[x, y, z]`, metres.
    pub size_m: [f64; 3],
    /// The reflectance of each face in [`BoxFace::ALL`]'s order, in `[0, 1)`; `None` is an open face.
    pub reflectance: [Option<f64>; 6],
}

impl BoxCavity {
    /// A box of interior `size_m` (`[x, y, z]`) with the `reflectance` of each face in
    /// [`BoxFace::ALL`]'s order (`None`: open).
    #[must_use]
    pub const fn new(size_m: [f64; 3], reflectance: [Option<f64>; 6]) -> Self {
        Self {
            size_m,
            reflectance,
        }
    }

    /// A closed box of one reflectance.
    #[must_use]
    pub const fn closed(size_m: [f64; 3], reflectance: f64) -> Self {
        Self {
            size_m,
            reflectance: [Some(reflectance); 6],
        }
    }

    /// The interior area of all six faces, open ones included, m².
    #[must_use]
    pub fn area(&self) -> f64 {
        let [x, y, z] = self.size_m;
        2.0 * (x * y + y * z + z * x)
    }
}

/// The irradiance of a surface element in the box, W/m².
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct BoxIrradiance {
    /// From the emitters, directly.
    pub direct: f64,
    /// From the walls.
    pub walls: f64,
}

impl BoxIrradiance {
    /// The irradiance `direct` from the emitters and from the `walls`.
    #[must_use]
    pub const fn new(direct: f64, walls: f64) -> Self {
        Self { direct, walls }
    }

    /// Both.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.direct + self.walls
    }
}

/// What a ray meets first.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum BoxSeen {
    /// A wall patch, with the radiance of the light it reflects.
    Wall {
        /// The patch.
        patch: usize,
        /// Its radiance, W/(m²·sr).
        radiance: f64,
    },
    /// The front of an emitter, with its radiance.
    Emitter {
        /// Its index in the solve's emitters.
        index: usize,
        /// Its radiance, W/(m²·sr).
        radiance: f64,
    },
    /// An open face: nothing.
    Opening,
}

impl BoxSeen {
    /// The radiance along the ray, W/(m²·sr).
    #[must_use]
    pub fn radiance(&self) -> f64 {
        match *self {
            Self::Wall { radiance, .. } | Self::Emitter { radiance, .. } => radiance,
            Self::Opening => 0.0,
        }
    }
}

/// The solved light of a box.
#[derive(Clone, Debug)]
pub struct Radiosity {
    cavity: BoxCavity,
    grid: Grid,
    emitters: Vec<RectEmitter>,
    /// Per patch: the direct irradiance `E`, the total irradiance `H`.
    direct: Vec<f64>,
    incident: Vec<f64>,
    iterations: usize,
    error_bound: f64,
}

fn invalid(reason: impl Into<String>) -> Error {
    Error::InvalidInput {
        reason: reason.into(),
    }
}

/// Solve the box `cavity` lit by `emitters` (in its frame), each axis cut into `divisions`
/// patches (`[x, y, z]`).
///
/// The cost is that of the dense system: `n = 2(nx·ny + ny·nz + nz·nx)` patches, `n²/2` view
/// factors, `n²` products per sweep (a 16³ grid: 1536 patches, about a second).
///
/// # Errors
///
/// [`Error::InvalidInput`] for a size that is not positive and finite, a reflectance outside
/// `[0, 1)`, a zero division, or an emitter without a positive size and a finite radiance `≥ 0`.
pub fn solve_radiosity(
    cavity: &BoxCavity,
    emitters: &[RectEmitter],
    divisions: [usize; 3],
) -> Result<Radiosity> {
    if !cavity.size_m.iter().all(|s| s.is_finite() && *s > 0.0) {
        return Err(invalid("the box's size must be positive"));
    }
    if divisions.contains(&0) {
        return Err(invalid("each axis needs at least one patch"));
    }
    let rho_of = |face: BoxFace| cavity.reflectance[face.index()].unwrap_or(0.0);
    if !BoxFace::ALL
        .iter()
        .all(|&f| (0.0..1.0).contains(&rho_of(f)))
    {
        return Err(invalid("a reflectance must be in [0, 1)"));
    }
    for e in emitters {
        let sized = e.size_m.iter().all(|s| s.is_finite() && *s > 0.0);
        if !(sized && e.radiance.is_finite() && e.radiance >= 0.0) {
            return Err(invalid(
                "an emitter needs a positive size and a radiance ≥ 0",
            ));
        }
    }
    let grid = Grid::new(cavity.size_m, divisions);
    let n = grid.len();
    let patches: Vec<BoxPatch> = (0..n).map(|i| grid.patch(i)).collect();
    let rho: Vec<f64> = patches.iter().map(|p| rho_of(p.face)).collect();
    let rho_max = rho.iter().copied().fold(0.0, f64::max);

    let direct: Vec<f64> = patches
        .iter()
        .map(|p| {
            let mut e = 0.0;
            for emitter in emitters {
                e += emitter.patch_irradiance(&grid, p);
            }
            e
        })
        .collect();

    // The view factors, row-major; the lower triangle by reciprocity.
    let mut f = vec![0.0; n * n];
    for i in 0..n {
        for j in i + 1..n {
            let fij = grid.view_factor(&patches[i], &patches[j]);
            f[i * n + j] = fij;
            f[j * n + i] = fij * Grid::area(&patches[i]) / Grid::area(&patches[j]);
        }
    }

    // Jacobi sweeps: H = E + F B, B = ρ H.
    let mut b: Vec<f64> = (0..n).map(|i| rho[i] * direct[i]).collect();
    let mut incident = direct.clone();
    let mut next = vec![0.0; n];
    let (mut iterations, mut error_bound) = (0, 0.0);
    let scale = rho_max / (1.0 - rho_max);
    loop {
        let (mut step, mut top) = (0.0_f64, 0.0_f64);
        for i in 0..n {
            let row = &f[i * n..(i + 1) * n];
            let mut gathered = 0.0;
            for j in 0..n {
                gathered += row[j] * b[j];
            }
            incident[i] = direct[i] + gathered;
            next[i] = rho[i] * incident[i];
            step = step.max((next[i] - b[i]).abs());
            top = top.max(next[i]);
        }
        core::mem::swap(&mut b, &mut next);
        iterations += 1;
        if top == 0.0 {
            break;
        }
        error_bound = scale * step / top;
        if error_bound <= RADIOSITY_TOLERANCE {
            // One more gather, so the irradiance kept is that of the exitance kept.
            for i in 0..n {
                let row = &f[i * n..(i + 1) * n];
                let mut gathered = 0.0;
                for j in 0..n {
                    gathered += row[j] * b[j];
                }
                incident[i] = direct[i] + gathered;
            }
            break;
        }
    }
    Ok(Radiosity {
        cavity: *cavity,
        grid,
        emitters: emitters.to_vec(),
        direct,
        incident,
        iterations,
        error_bound,
    })
}

impl Radiosity {
    /// The number of patches.
    #[must_use]
    pub fn len(&self) -> usize {
        self.grid.len()
    }

    /// Whether there is no patch (never: a solve has at least six).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.grid.len() == 0
    }

    /// Patch `index`: its face and rectangle.
    #[must_use]
    pub fn patch(&self, index: usize) -> BoxPatch {
        self.grid.patch(index)
    }

    /// The index of the patch `(iu, iv)` of `face` (its `u` and `v` axes, [`BoxFace::in_plane`]).
    #[must_use]
    pub fn index(&self, face: BoxFace, iu: usize, iv: usize) -> usize {
        self.grid.index(face, iu, iv)
    }

    /// The centre of patch `index`, box frame.
    #[must_use]
    pub fn centre(&self, index: usize) -> Point3<f64> {
        self.grid.point(&self.grid.patch(index), 0.5, 0.5)
    }

    fn rho(&self, index: usize) -> f64 {
        self.cavity.reflectance[self.grid.patch(index).face.index()].unwrap_or(0.0)
    }

    /// The mean irradiance the emitters put on patch `index` directly, W/m².
    #[must_use]
    pub fn direct_irradiance(&self, index: usize) -> f64 {
        self.direct[index]
    }

    /// The total irradiance of patch `index` (direct and from the walls), W/m².
    #[must_use]
    pub fn wall_irradiance(&self, index: usize) -> f64 {
        self.incident[index]
    }

    /// The radiance of the light patch `index` reflects, W/(m²·sr): `ρ H / π` (0 on an open
    /// face).
    #[must_use]
    pub fn radiance(&self, index: usize) -> f64 {
        self.rho(index) * self.incident[index] / core::f64::consts::PI
    }

    /// The area-weighted mean of [`Self::radiance`] over all six faces.
    #[must_use]
    pub fn mean_radiance(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..self.len() {
            sum += Grid::area(&self.grid.patch(i)) * self.radiance(i);
        }
        sum / self.cavity.area()
    }

    /// The sweeps the solve took.
    #[must_use]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// The bound on the relative error of the exitances (maximum norm) the solve stopped at.
    #[must_use]
    pub fn error_bound(&self) -> f64 {
        self.error_bound
    }

    /// The power the emitters emit, watts.
    #[must_use]
    pub fn emitted_w(&self) -> f64 {
        let mut sum = 0.0;
        for e in &self.emitters {
            sum += e.power_w();
        }
        sum
    }

    /// The power the faces absorb (an open face: that leaves through it), watts:
    /// `Σ Aᵢ (1 − ρᵢ) Hᵢ`. It equals the power the patches receive directly.
    #[must_use]
    pub fn absorbed_w(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..self.len() {
            sum += Grid::area(&self.grid.patch(i)) * (1.0 - self.rho(i)) * self.incident[i];
        }
        sum
    }

    /// The power the patches receive directly over the power emitted, minus 1: the error of the
    /// direct light's quadrature when every emitter is inside the box.
    #[must_use]
    pub fn direct_balance(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..self.len() {
            sum += Grid::area(&self.grid.patch(i)) * self.direct[i];
        }
        sum / self.emitted_w() - 1.0
    }

    /// The irradiance of a surface element at `p` (box frame, inside the box) with unit
    /// `normal`: from the emitters (exact) and from the walls' patches (exact for their
    /// piecewise-constant radiance), each cut at the element's horizon. For an element inside
    /// the box, not on a wall (there: [`Self::gathered_radiance`]).
    #[must_use]
    pub fn irradiance(&self, p: &Point3<f64>, normal: &Vector3<f64>) -> BoxIrradiance {
        self.gather(p, normal, None)
    }

    /// [`Self::irradiance`] of an element lying on `face`'s plane (a card on the floor): the
    /// face's own patches lie in its horizon and add nothing (Lambert's formula alone would give
    /// the patch under it a whole hemisphere).
    #[must_use]
    pub fn irradiance_on(
        &self,
        face: BoxFace,
        p: &Point3<f64>,
        normal: &Vector3<f64>,
    ) -> BoxIrradiance {
        self.gather(p, normal, Some(face))
    }

    /// [`Self::irradiance`], leaving out the patches of `skip`: the face the element lies on,
    /// whose plane is its horizon.
    fn gather(
        &self,
        p: &Point3<f64>,
        normal: &Vector3<f64>,
        skip: Option<BoxFace>,
    ) -> BoxIrradiance {
        let mut direct = 0.0;
        for e in &self.emitters {
            direct += e.irradiance(p, normal);
        }
        let mut walls = 0.0;
        for i in 0..self.len() {
            let patch = self.grid.patch(i);
            let radiance = self.radiance(i);
            if radiance > 0.0 && Some(patch.face) != skip {
                walls += radiance * contour_irradiance(&self.grid.corners(&patch), p, normal);
            }
        }
        BoxIrradiance { direct, walls }
    }

    /// The radiance of the light the wall reflects at the point `p` of `face` (box frame), by a
    /// final gather: `ρ / π` times [`Self::irradiance`] there. Unlike [`Self::radiance`], the
    /// patch's mean, it follows the wall's profile next to a strip (the direct light is exact at
    /// the point). 0 on an open face.
    #[must_use]
    pub fn gathered_radiance(&self, face: BoxFace, p: &Point3<f64>) -> f64 {
        let rho = self.cavity.reflectance[face.index()].unwrap_or(0.0);
        rho * self.gather(p, &Grid::normal(face), Some(face)).total() / core::f64::consts::PI
    }

    /// What a ray from `origin` (box frame, inside the box) along `dir` meets first: the front
    /// of an emitter, or the wall patch behind. `None` for a zero direction.
    #[must_use]
    pub fn seen(&self, origin: &Point3<f64>, dir: &Vector3<f64>) -> Option<BoxSeen> {
        let (patch, wall_t) = self.grid.exit(origin, dir)?;
        let mut nearest: Option<(usize, f64)> = None;
        for (k, e) in self.emitters.iter().enumerate() {
            if let Some(t) = e.hit(origin, dir)
                && t <= wall_t
                && nearest.is_none_or(|(_, best)| t < best)
            {
                nearest = Some((k, t));
            }
        }
        Some(match nearest {
            Some((index, _)) => BoxSeen::Emitter {
                index,
                radiance: self.emitters[index].radiance,
            },
            None if self.cavity.reflectance[self.grid.patch(patch).face.index()].is_none() => {
                BoxSeen::Opening
            }
            None => BoxSeen::Wall {
                patch,
                radiance: self.radiance(patch),
            },
        })
    }
}
