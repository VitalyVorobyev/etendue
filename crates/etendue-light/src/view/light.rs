//! The light at a point of the print toward one camera: what the lights and the walls put on it,
//! seen through the target's front, and the veil that front mirrors over it.

use std::f64::consts::PI;

use etendue_core::photometry::relative_illumination;
use etendue_core::radiometry::Readout;
use etendue_core::radiometry::mirror::{Interface, fresnel};
use nalgebra::{Isometry3, Point2, Point3, Vector3};

use crate::cell::Light;
use crate::solve::{Seen, SolvedCell};
use crate::station::{RingTarget, StationCamera};

/// Lattice points per side over the pattern for the walls' return.
const LATTICE: usize = 5;

/// Veil samples per footprint radius along each diameter.
const STEP_SAMPLES: u32 = 4;

/// Radiances toward the camera at one point of the print, as the point's pixel weighs them (times
/// its relative illumination), W/(m²·sr).
#[derive(Clone, Copy, Default)]
pub(super) struct PointLight {
    /// Of the paper and of the ink, without the veil.
    pub(super) white: f64,
    pub(super) black: f64,
    pub(super) veil: f64,
    /// A light is mirrored here.
    pub(super) mirrored: bool,
}

/// What the veil does across one marker's footprint.
pub(super) struct VeilStep {
    /// Its steepest step as a share of the marker's white–black difference.
    pub(super) share: f64,
}

/// One camera over one target pose in a solved cell.
pub(super) struct Field<'a> {
    cell: &'a SolvedCell,
    camera: &'a StationCamera,
    white: f64,
    black: f64,
    transfer: fresnel::PrintTransfer,
    /// The mirroring front: its index and its height over the print.
    front: Option<[f64; 2]>,
    pub(super) eye: Point3<f64>,
    pub(super) normal: Vector3<f64>,
    world_se3_target: Isometry3<f64>,
    /// Half-axes of the entrance pupil.
    pupil: [Vector3<f64>; 2],
    /// The walls' return over the pattern `rect`, row by row.
    lattice: [f64; LATTICE * LATTICE],
    rect: [f64; 4],
    shade: Vec<f64>,
}

impl<'a> Field<'a> {
    pub(super) fn new(
        cell: &'a SolvedCell,
        camera: &'a StationCamera,
        target: &RingTarget,
        world_se3_camera: &Isometry3<f64>,
        world_se3_target: &Isometry3<f64>,
    ) -> Self {
        let pad = target.rings.outer_ink_m();
        let [x0, y0, x1, y1] = target.extent();
        let rect = [x0 - pad, y0 - pad, x1 + pad, y1 + pad];
        let normal = world_se3_target.rotation * Vector3::z();
        // The target's plate shades the discs below it.
        let shade = cell.disc_shading(&target.plate(world_se3_target));
        let mut lattice = [0.0; LATTICE * LATTICE];
        for (k, e) in lattice.iter_mut().enumerate() {
            let f = |m: usize| m as f64 / (LATTICE - 1) as f64;
            let local = Point3::new(
                rect[0] + f(k % LATTICE) * (rect[2] - rect[0]),
                rect[1] + f(k / LATTICE) * (rect[3] - rect[1]),
                0.0,
            );
            *e = cell.returned(&(world_se3_target * local), &normal, &shade);
        }
        let (transfer, front) = match target.print.interface {
            Interface::None => (fresnel::PrintTransfer::bare(), None),
            Interface::Cover {
                index, thickness_m, ..
            } => (
                fresnel::PrintTransfer::covered(index),
                Some([index, thickness_m]),
            ),
            Interface::Front { index } => {
                (fresnel::PrintTransfer::front(index), Some([index, 0.0]))
            }
        };
        let radius = 0.5 * camera.optics().entrance_pupil_diameter_m();
        let rot = world_se3_camera.rotation;
        Self {
            cell,
            camera,
            white: target.print.white,
            black: target.print.black,
            transfer,
            front,
            eye: Point3::from(world_se3_camera.translation.vector),
            normal,
            world_se3_target: *world_se3_target,
            pupil: [rot * Vector3::x() * radius, rot * Vector3::y() * radius],
            lattice,
            rect,
            shade,
        }
    }

    /// The lights.
    pub(super) fn lights(&self) -> &[Light] {
        self.cell.lights()
    }

    /// The mirroring front's height over the print, if it mirrors.
    pub(super) fn lift(&self) -> Option<f64> {
        self.front.map(|[_, thickness]| thickness)
    }

    fn returned(&self, x: f64, y: f64) -> f64 {
        let [x0, y0, x1, y1] = self.rect;
        let last = (LATTICE - 1) as f64;
        let g = |v: f64, a: f64, b: f64| ((v - a) / (b - a)).clamp(0.0, 1.0) * last;
        let (gx, gy) = (g(x, x0, x1), g(y, y0, y1));
        let (i, j) = (
            (gx as usize).min(LATTICE - 2),
            (gy as usize).min(LATTICE - 2),
        );
        let (fx, fy) = (gx - i as f64, gy - j as f64);
        let e = |i: usize, j: usize| self.lattice[j * LATTICE + i];
        (e(i, j) * (1.0 - fx) + e(i + 1, j) * fx) * (1.0 - fy)
            + (e(i, j + 1) * (1.0 - fx) + e(i + 1, j + 1) * fx) * fy
    }

    fn falloff(&self, pixel: [f64; 2]) -> f64 {
        relative_illumination(self.camera.physical(), &Point2::new(pixel[0], pixel[1]))
    }

    fn view_cosine(&self, p: &Point3<f64>) -> f64 {
        let to_eye = self.eye - p;
        (to_eye.dot(&self.normal) / to_eye.norm()).clamp(0.0, 1.0)
    }

    /// The light at the print point `[x, y]`, seen at `pixel`; the veil through the pupil's
    /// centre, or its mean over four points of the pupil's rim.
    pub(super) fn at(&self, [x, y]: [f64; 2], pixel: [f64; 2], through_rim: bool) -> PointLight {
        let p = self.world_se3_target * Point3::new(x, y, 0.0);
        let e = self.cell.direct(&p, &self.normal) + self.returned(x, y);
        let cos = self.view_cosine(&p);
        let k = self.falloff(pixel);
        let leaving = |rho: f64| rho * e / PI * self.transfer.factor(rho, cos) * k;
        let (veil, mirrored) = self.mirrored(&p, cos, through_rim);
        PointLight {
            white: leaving(self.white),
            black: leaving(self.black),
            veil: veil * k,
            mirrored,
        }
    }

    /// The radiance the front mirrors toward the camera at the print point `p`, and whether a
    /// light is in it.
    fn mirrored(&self, p: &Point3<f64>, cos: f64, through_rim: bool) -> (f64, bool) {
        let Some([index, thickness]) = self.front else {
            return (0.0, false);
        };
        let top = p + self.normal * thickness;
        let look = |eye: Point3<f64>| {
            let d = (top - eye).normalize();
            let r = d - self.normal * (2.0 * d.dot(&self.normal));
            self.cell.seen(&top, &r, &self.shade)
        };
        let (radiance, light) = if through_rim {
            let [a, b] = self.pupil;
            let (mut sum, mut any) = (0.0, false);
            for eye in [self.eye + a, self.eye - a, self.eye + b, self.eye - b] {
                let (l, kind) = look(eye);
                sum += l;
                any |= kind == Seen::Light && l > 0.0;
            }
            (sum / 4.0, any)
        } else {
            let (l, kind) = look(self.eye);
            (l, kind == Seen::Light && l > 0.0)
        };
        (fresnel::reflectance(cos, index) * radiance, light)
    }

    /// The veil across the footprint (radius `radius_m`) of a marker at `at`, sampled along four
    /// diameters at a quarter of the radius, in DN as `dn` reads it.
    pub(super) fn veil_step(
        &self,
        at: [f64; 2],
        radius_m: f64,
        pixel: [f64; 2],
        dn: &dyn Fn(f64) -> f64,
    ) -> VeilStep {
        if self.front.is_none() {
            return VeilStep { share: 0.0 };
        }
        let c = self.at(at, pixel, true);
        let contrast = dn(c.white + c.veil) - dn(c.black + c.veil);
        let k = self.falloff(pixel);
        let veil = |x: f64, y: f64| {
            let p = self.world_se3_target * Point3::new(x, y, 0.0);
            dn(self.mirrored(&p, self.view_cosine(&p), true).0 * k)
        };
        let step = steepest(&veil, dn(c.veil), at, radius_m);
        // A clipped or contrastless marker counts its step against one DN.
        VeilStep {
            share: step / contrast.max(1.0),
        }
    }
}

/// The largest change of `f` (its value `centre` at `[x, y]`) between neighbouring samples along
/// four diameters of the disc of `radius_m` there.
fn steepest(f: &dyn Fn(f64, f64) -> f64, centre: f64, [x, y]: [f64; 2], radius_m: f64) -> f64 {
    let mut step = 0.0_f64;
    for k in 0..4 {
        let (sin, cos) = libm::sincos(std::f64::consts::FRAC_PI_4 * f64::from(k));
        let mut last: Option<f64> = None;
        for t in 0..=2 * STEP_SAMPLES {
            let v = if t == STEP_SAMPLES {
                centre
            } else {
                let s = radius_m * (f64::from(t) / f64::from(STEP_SAMPLES) - 1.0);
                f(x + s * cos, y + s * sin)
            };
            if let Some(u) = last {
                step = step.max((v - u).abs());
            }
            last = Some(v);
        }
    }
    step
}

/// The readout's level and noise at an exposure.
pub(super) struct Develop {
    readout: Readout,
    /// Electrons per unit radiance on the axis over the exposure.
    electrons: f64,
    exposure_s: f64,
}

impl Develop {
    pub(super) fn new(camera: &StationCamera, exposure_s: f64) -> Self {
        Self {
            readout: camera.readout(),
            electrons: camera.electrons_per_radiance_s() * exposure_s,
            exposure_s,
        }
    }

    pub(super) fn max_dn(&self) -> f64 {
        self.readout.max_dn()
    }

    pub(super) fn black_dn(&self) -> f64 {
        self.readout.black_level_dn
    }

    /// The level of a radiance (weighted by its pixel's relative illumination), DN.
    pub(super) fn dn(&self, radiance: f64) -> f64 {
        etendue_core::radiometry::readout(radiance * self.electrons, self.exposure_s, &self.readout)
            .mean_dn
    }

    /// The noise variance at a level, DN².
    pub(super) fn variance(&self, level_dn: f64) -> f64 {
        let r = &self.readout;
        let dark = r.dark_current_e_per_s * self.exposure_s;
        let signal = ((level_dn - r.black_level_dn) / r.gain_dn_per_e - dark).max(0.0);
        etendue_core::radiometry::readout(signal, self.exposure_s, r).variance_dn2
    }
}

#[cfg(test)]
mod tests {
    use super::steepest;

    #[test]
    fn a_ramp_does_not_step_and_an_edge_does() {
        let r = 0.0024;
        let ramp = |x: f64, _: f64| 55.0 + 110.0 * x / (2.0 * r);
        assert!((steepest(&ramp, 55.0, [0.0, 0.0], r) - 110.0 / 8.0).abs() < 1e-9);
        let edge = |x: f64, _: f64| if x > 0.3 * r { 50.0 } else { 0.0 };
        assert_eq!(steepest(&edge, 0.0, [0.0, 0.0], r), 50.0);
    }
}
