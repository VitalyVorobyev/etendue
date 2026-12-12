//! A laser-triangulation head (ADR 0008 §5, PLAN P10): a physical camera and a line laser fixed to
//! its body, analysed where they meet, in the laser plane.
//!
//! # Coordinates
//!
//! Everything is in the camera's mechanical frame M. The laser plane is parameterised from the
//! laser's origin: `a` along the laser line (laser `+y`), `b` along its central ray (laser `+z`).
//! A head's design *window* is `b ∈ [near, far]`, `|a| ≤ width/2`.
//!
//! The *section* is the plane through the camera's axis perpendicular to the laser plane: the
//! plane the Scheimpflug construction is drawn in. Its 2-D coordinates are `(s, z)`: `z` along the
//! camera axis, `s` across it (camera `+y` for a laser plane that tilts about camera `x`).
//!
//! # What a sample gives
//!
//! At a point of the laser plane:
//! - whether the camera sees it (in front, on the sensor, within the fan);
//! - the geometric blur ([`CameraOptics::coc_m`](crate::optics::CameraOptics::coc_m)), the diffraction blur (the Airy diameter at the
//!   working f-number and the laser's wavelength), and their root sum of squares, in pixels;
//! - the size of a pixel along the laser line (lateral resolution), and of a pixel across the
//!   imaged line in depth (`dZ/px`, the depth resolution of triangulation), from the projection's
//!   Jacobian;
//! - the triangulation angle: between the laser's ray and the camera's view of the point.

use nalgebra::{Isometry3, Point2, Point3, Vector2, Vector3};
use serde::Serialize;
use vision_calibration_core::CameraParams;

use etendue_scene::{HeadDesign, HeadWindow};

use crate::from_scene::{derive, physical_camera};
use crate::optics::camera::PhysicalCamera;
use crate::{Error, Result};

mod optimise;
mod radiometry;
mod section;

pub use optimise::{Optimum, Search};
pub use radiometry::{Exposure, Stripe, StripeSummary, summarise_stripes};
pub use section::{Line2, P2, Plane3, Ray3, Section, SectionRay, Solid};

/// The line laser of a head.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    /// Fan half-angle (radians).
    pub half_angle: f64,
    /// Fan reach along its edge rays (m).
    pub length: f64,
    /// Wavelength (m).
    pub wavelength: f64,
    /// The beam's `1/e²` waist radius across the line (m), when known.
    pub waist: Option<f64>,
    /// How far from the laser the waist is, along each ray (m): where it is focused.
    pub waist_distance: f64,
}

impl Beam {
    /// The beam's `1/e²` radius across the line (m) at `distance` from the laser along a ray, when
    /// its waist is known. A Gaussian beam: `w(r) = w₀·√(1 + ((r − r₀)/z_R)²)`, `z_R = π·w₀²/λ`,
    /// `r` the distance travelled and `r₀` the waist's.
    #[must_use]
    pub fn radius_at(&self, distance: f64) -> Option<f64> {
        self.waist.map(|w0| {
            let rayleigh = std::f64::consts::PI * w0 * w0 / self.wavelength;
            let r = (distance - self.waist_distance) / rayleigh;
            w0 * (1.0 + r * r).sqrt()
        })
    }
}

/// The points `(a, b)` of `window` on `grid`, in [`Head::map`]'s order.
fn grid_points(window: &Window, grid: [usize; 2]) -> impl Iterator<Item = (f64, f64)> {
    let [na, nb] = grid;
    let at = |i: usize, n: usize, lo: f64, hi: f64| {
        if n <= 1 {
            0.5 * (lo + hi)
        } else {
            lo + (hi - lo) * i as f64 / (n - 1) as f64
        }
    };
    let w = *window;
    (0..nb).flat_map(move |j| {
        let b = at(j, nb, w.near, w.far);
        (0..na).map(move |i| (at(i, na, -0.5 * w.width, 0.5 * w.width), b))
    })
}

/// Where a head must work, in its laser plane (m from the laser's origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Range along the central ray.
    pub near: f64,
    pub far: f64,
    /// Width along the line, centred.
    pub width: f64,
}

/// A head: a physical camera and a line laser in the camera's body frame.
#[derive(Clone, Debug)]
pub struct Head {
    camera: PhysicalCamera,
    resolution: [u32; 2],
    beam: Beam,
    origin: Point3<f64>,
    /// Along the line (laser `+y`).
    line: Vector3<f64>,
    /// Along the central ray (laser `+z`).
    central: Vector3<f64>,
    /// The laser plane's normal (laser `+x`).
    normal: Vector3<f64>,
}

/// What a head does at one point of its laser plane.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Sample {
    /// The camera sees it: in front, on the sensor, within the fan.
    pub visible: bool,
    /// Where it images (px), when in front of the camera.
    pub pixel: Option<[f64; 2]>,
    /// Geometric blur: the circle of confusion, `4σ` of the uniformly filled defocus footprint
    /// (px; `CameraOptics::coc_px`).
    pub coc_px: f64,
    /// Diffraction blur: the Airy disc's diameter to its first zero, `2.44 λ N_w` (px).
    pub airy_px: f64,
    /// Both, root sum of squares (px): the design tool's blur diameter.
    ///
    /// This is the classical spot-diameter rule: a circle of confusion (for an untilted sensor,
    /// exactly the geometric disc's diameter) combined with the diffraction spot to its first
    /// zero, the size lens design and depth-of-field tables use. It is kept so a blur limit means
    /// what it meant before P25a, and the head's optimum and the rig's coverage (gates G10, G11)
    /// do not move. It is not a detector's σ: diffraction's best-fit Gaussian has
    /// `σ = 0.42 λ N_w`, so its `4σ` is `1.68 λ N_w`, smaller than `2.44 λ N_w`; a detector's
    /// blur is `CameraOptics::blur_budget` (`etendue-optics`, ADR 0012).
    pub blur_px: f64,
    /// Along the laser line, metres per pixel.
    pub lateral_m_per_px: f64,
    /// Depth (along the central ray) per pixel of stripe displacement across the line.
    pub depth_m_per_px: f64,
    /// Between the laser's ray and the camera's view of the point (rad).
    pub triangulation_rad: f64,
    /// The beam's `1/e²` thickness across the laser plane, imaged across the stripe (px): the
    /// stripe's own width before blur, on a target that contains the plane's normal. `NaN` when
    /// the waist is unknown or the point is not in front of the camera.
    pub beam_px: f64,
}

/// A camera setting a head can be built with.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Setting {
    /// Physical sensor tilt `[τx, τy]` (rad, calibration-rs's convention).
    pub tilt: [f64; 2],
    /// Focus distance from the image-plane datum (m).
    pub focus_distance_m: f64,
    /// f-number.
    pub f_number: f64,
}

impl From<&HeadWindow> for Window {
    fn from(w: &HeadWindow) -> Self {
        Self {
            near: w.near_m,
            far: w.far_m,
            width: w.width_m,
        }
    }
}

/// `design` with its camera at `setting`: the optics' tilt, focus and f-number changed, and the
/// camera's params derived again.
///
/// # Errors
///
/// [`Error::InvalidInput`] for a camera without optics; as [`PhysicalCamera::new`].
pub fn apply(design: &HeadDesign, setting: &Setting) -> Result<HeadDesign> {
    let mut out = design.clone();
    let optics = out
        .camera
        .optics
        .as_mut()
        .ok_or_else(|| Error::InvalidInput {
            reason: "a head's camera must be physical (have optics)".into(),
        })?;
    optics.tilt_rad = setting.tilt;
    optics.focus_distance_m = setting.focus_distance_m;
    optics.lens.f_number = setting.f_number;
    out.camera.params = derive(optics, &out.camera.params)?.0;
    Ok(out)
}

impl Head {
    /// The head of a library design.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a camera without optics; as [`PhysicalCamera::new`].
    pub fn from_design(design: &HeadDesign) -> Result<Self> {
        let optics = design
            .camera
            .optics
            .as_ref()
            .ok_or_else(|| Error::InvalidInput {
                reason: "a head's camera must be physical (have optics)".into(),
            })?;
        let camera = physical_camera(optics, &design.camera.params)?;
        let beam = Beam {
            half_angle: design.laser.fan_half_angle,
            length: design.fan_length_m,
            wavelength: design.laser.wavelength_nm * 1e-9,
            waist: design.laser.beam_waist_m,
            waist_distance: design.laser.waist_distance_m.unwrap_or(0.0),
        };
        Ok(Self::new(
            camera,
            design.camera.resolution,
            beam,
            &design.camera_se3_laser,
        ))
    }

    /// A head with `camera` (built at `resolution`), `beam`, and its laser at `mech_se3_laser`.
    #[must_use]
    pub fn new(
        camera: PhysicalCamera,
        resolution: [u32; 2],
        beam: Beam,
        mech_se3_laser: &Isometry3<f64>,
    ) -> Self {
        let r = mech_se3_laser.rotation;
        Self {
            camera,
            resolution,
            beam,
            origin: mech_se3_laser.translation.vector.into(),
            line: r * Vector3::y(),
            central: r * Vector3::z(),
            normal: r * Vector3::x(),
        }
    }

    /// The camera.
    #[must_use]
    pub fn camera(&self) -> &PhysicalCamera {
        &self.camera
    }

    /// The same head with its camera rebuilt at `setting`.
    ///
    /// # Errors
    ///
    /// As [`PhysicalCamera::new`].
    pub fn with_setting(&self, setting: &Setting) -> Result<Self> {
        let c = &self.camera;
        let mut lens = *c.optics().lens();
        lens.f_number = setting.f_number;
        let camera = PhysicalCamera::new(
            lens,
            c.optics().pixel_pitch_m(),
            setting.focus_distance_m,
            setting.tilt,
            &self.as_built(),
        )?;
        Ok(Self {
            camera,
            ..self.clone()
        })
    }

    fn as_built(&self) -> CameraParams {
        let mut p = self.camera.pinhole().clone();
        let params = &mut p.intrinsics;
        let [cx, cy] = self.camera.optics().principal_point();
        params.cx = cx;
        params.cy = cy;
        p
    }

    /// The point `(a, b)` of the laser plane.
    #[must_use]
    pub fn point(&self, a: f64, b: f64) -> Point3<f64> {
        self.origin + a * self.line + b * self.central
    }

    fn on_sensor(&self, pixel: &Point2<f64>) -> bool {
        let [w, h] = self.resolution.map(f64::from);
        (0.0..=w).contains(&pixel.x) && (0.0..=h).contains(&pixel.y)
    }

    fn in_fan(&self, a: f64, b: f64) -> bool {
        b > 0.0
            && libm::atan2(a, b).abs() <= self.beam.half_angle
            && libm::hypot(a, b) <= self.beam.length
    }

    /// What the head does at `(a, b)` of its laser plane.
    #[must_use]
    pub fn sample(&self, a: f64, b: f64) -> Sample {
        let cam = &self.camera;
        let optics = cam.optics();
        let pitch = optics.pixel_pitch_m();
        let p = self.point(a, b);
        let pixel = cam.project(&p);
        let visible = pixel.is_some_and(|px| self.on_sensor(&px)) && self.in_fan(a, b);
        let coc_px = optics.coc_px(&p).unwrap_or(f64::INFINITY);
        let airy_px = optics.airy_diameter_m(self.beam.wavelength) / pitch;
        let blur_px = libm::hypot(coc_px, airy_px);
        // The projection's Jacobian along the line and along the central ray.
        let h = 1e-5;
        let d = |dir: Vector3<f64>| -> Option<Vector2<f64>> {
            let plus = cam.project(&(p + h * dir))?;
            let minus = cam.project(&(p - h * dir))?;
            Some((plus - minus) / (2.0 * h))
        };
        // Across the imaged line: perpendicular to the line's image.
        let ja = d(self.line).filter(|ja| ja.norm() > 0.0);
        let across = ja.map(|ja| Vector2::new(-ja.y, ja.x) / ja.norm());
        let (lateral_m_per_px, depth_m_per_px) = match (ja, across, d(self.central)) {
            (Some(ja), Some(across), Some(jb)) => (1.0 / ja.norm(), 1.0 / across.dot(&jb).abs()),
            _ => (f64::INFINITY, f64::INFINITY),
        };
        let beam_px = match (
            self.beam.radius_at((p - self.origin).norm()),
            across,
            d(self.normal),
        ) {
            (Some(w), Some(across), Some(jn)) => 2.0 * w * across.dot(&jn).abs(),
            _ => f64::NAN,
        };
        let pupil = Point3::new(0.0, 0.0, cam.optics().cardinal_points().entrance_pupil);
        let laser_ray = (p - self.origin).normalize();
        let view = (pupil - p).normalize();
        Sample {
            visible,
            pixel: pixel.map(|px| [px.x, px.y]),
            coc_px,
            airy_px,
            blur_px,
            lateral_m_per_px,
            depth_m_per_px,
            triangulation_rad: libm::acos((-laser_ray).dot(&view).clamp(-1.0, 1.0)),
            beam_px,
        }
    }

    /// Samples over `window`: `grid[0]` across (along `a`) by `grid[1]` along the range (`b`), row
    /// by row from `near`, each row from `−width/2`.
    #[must_use]
    pub fn map(&self, window: &Window, grid: [usize; 2]) -> Vec<Sample> {
        grid_points(window, grid)
            .map(|(a, b)| self.sample(a, b))
            .collect()
    }

    /// The camera setting that puts the plane of best focus on the laser plane (the Scheimpflug
    /// condition), at the head's f-number: the focus where the plane meets the camera's axis, and
    /// the sensor parallel to the plane's conjugate.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the laser plane contains the camera's axis or meets it where
    /// the lens cannot focus; propagates the camera model's errors.
    pub fn scheimpflug(&self) -> Result<Setting> {
        let n = self.normal;
        if n.z.abs() < 1e-9 {
            return Err(Error::InvalidInput {
                reason: "the laser plane contains the camera's axis".into(),
            });
        }
        let focus = n.dot(&self.origin.coords) / n.z;
        let untilted = Setting {
            tilt: [0.0, 0.0],
            focus_distance_m: focus,
            f_number: self.camera.optics().lens().f_number,
        };
        let head = self.with_setting(&untilted)?;
        let cam = &head.camera;
        let axis = Point3::new(0.0, 0.0, focus);
        // Two directions in the laser plane, and their images.
        let step = 1e-2 * focus.abs().max(1e-3);
        let u = self.line;
        let v = n.cross(&u);
        let i0 = cam.optics().image_of(&axis)?;
        let iu = cam.optics().image_of(&(axis + step * u))?;
        let iv = cam.optics().image_of(&(axis + step * v))?;
        let mut normal = (iu - i0).cross(&(iv - i0)).normalize();
        if normal.z < 0.0 {
            normal = -normal;
        }
        // The sensor normal in calibration-rs's tilt form: (sin τy, −cos τy sin τx, cos τy cos τx).
        let tilt_y = libm::asin(normal.x.clamp(-1.0, 1.0));
        let tilt_x = libm::atan2(-normal.y, normal.z);
        Ok(Setting {
            tilt: [tilt_x, tilt_y],
            ..untilted
        })
    }
}
