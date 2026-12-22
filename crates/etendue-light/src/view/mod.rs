//! One camera at one capture. Every marker the camera sees gets its light ([`light`]), its
//! levels through the measured sensor, its blur through the tilted lens, the bound on its
//! centre's precision ([`crate::marker`]) and the chance it is found ([`crate::yield_model`]).
//!
//! It is done in three passes. [`Sight`] is where the markers are seen, which no light changes, so
//! a search keeps it. [`View::new`] lights them. [`View::develop`] reads them at an exposure,
//! which an automatic camera chooses over its whole run.

mod light;

use etendue_core::optics::BlurSettings;
use nalgebra::{Isometry3, Matrix2, Point3};
use serde::{Deserialize, Serialize};

use crate::glare::mirror_images;
use crate::marker::{MarkerLevels, Profile};
use crate::solve::SolvedCell;
use crate::station::{RingTarget, StationCamera};
use crate::yield_model::{MarkerFeatures, found_probability};
use light::{Develop, Field, PointLight};

/// The steepest veil step within one marker's footprint that is not harmful, as a share of the
/// marker's white–black difference. A hard edge or a small bright light mirrored onto the
/// pattern steps by about the marker's contrast or many times it.
pub const VEIL_STEP_MAX_SHARE: f64 = 0.5;

/// How a view is judged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Every `stride`-th marker is used (1: all).
    pub stride: usize,
    /// A marker counts as saturated when its paper level times this reaches full scale.
    pub headroom: f64,
    /// Mirrored lights are looked for this far beyond the pattern, metres.
    pub margin_m: f64,
    /// Mirrored light points checked for a veil step per view, at most.
    pub mirror_points: usize,
    /// Return every marker.
    pub markers: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            stride: 1,
            headroom: 1.0,
            margin_m: 0.0,
            mirror_points: 96,
            markers: false,
        }
    }
}

/// One marker's prediction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    /// Its index in the target's print.
    pub index: usize,
    /// Where it is seen.
    pub pixel: [f64; 2],
    /// Whether all of it is in the image.
    pub whole: bool,
    /// Its paper's and ink's levels, the veil included, DN.
    pub white_dn: f64,
    /// See `white_dn`.
    pub black_dn: f64,
    /// Its blur σ, px.
    pub sigma_px: f64,
    /// The bound on its centre's precision, per axis, px (infinite when it has no contrast).
    pub bound_px: f64,
    /// The veil's steepest step across it, as a share of its white–black difference.
    pub veil_step_share: f64,
    /// The angle between its line of sight and the target's normal, degrees.
    pub obliquity_deg: f64,
    /// The chance it is found.
    pub found: f64,
}

/// One view's prediction.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ViewPrediction {
    /// Markers whose centre is in the image, and those wholly in it.
    pub visible: usize,
    /// See `visible`.
    pub whole: usize,
    /// Markers expected to be found among the whole ones.
    pub found: f64,
    /// Medians over the markers, DN: bright and dark pixels around a marker, and the veil above
    /// black.
    pub white_dn: f64,
    /// See `white_dn`.
    pub black_dn: f64,
    /// See `white_dn`.
    pub veil_dn: f64,
    /// Median blur σ, px.
    pub blur_px: f64,
    /// The share of markers whose paper reaches full scale.
    pub saturated: f64,
    /// RMS over the whole, unclipped markers of the bound on their centres, px.
    pub bound_px: f64,
    /// A light is mirrored over the pattern.
    pub mirrored: bool,
    /// The steepest veil step a mirrored light puts across a marker, as a share of its
    /// white–black difference.
    pub veil_step_share: f64,
    /// The exposure, seconds.
    pub exposure_s: f64,
    /// Every marker ([`Options::markers`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
}

/// A marker's place in an image.
struct SeenMarker {
    index: usize,
    at: [f64; 2],
    pixel: [f64; 2],
    /// The least scale, px per metre of target.
    least_scale: f64,
    whole: bool,
    sigma: f64,
    obliquity_deg: f64,
    profile: Profile,
}

/// Where one camera sees the target's markers at a capture.
pub(crate) struct Sight {
    world_se3_camera: Isometry3<f64>,
    world_se3_target: Isometry3<f64>,
    seen: Vec<SeenMarker>,
}

impl Sight {
    /// `target` through `camera` at the poses given, every `stride`-th marker; `None` when none
    /// is seen.
    pub(crate) fn new(
        camera: &StationCamera,
        target: &RingTarget,
        world_se3_camera: &Isometry3<f64>,
        world_se3_target: &Isometry3<f64>,
        stride: usize,
    ) -> Option<Self> {
        let camera_se3_target = world_se3_camera.inverse() * world_se3_target;
        let eye = camera_se3_target.inverse_transform_point(&Point3::origin());
        if eye.z <= 0.0 {
            return None;
        }
        let project =
            |x: f64, y: f64| camera.project(&(camera_se3_target * target.seen_at(&eye, [x, y])));
        let mut seen = Vec::new();
        for (index, &at) in target.markers.iter().enumerate().step_by(stride.max(1)) {
            let [x, y] = at;
            let Some(pixel) = project(x, y).filter(|px| camera.sees(px)) else {
                continue;
            };
            // The projection's Jacobian, px per metre of target, by central differences.
            let d = 2e-4;
            let (Some(xp), Some(xm), Some(yp), Some(ym)) = (
                project(x + d, y),
                project(x - d, y),
                project(x, y + d),
                project(x, y - d),
            ) else {
                continue;
            };
            let k = 1.0 / (2.0 * d);
            let jacobian = Matrix2::new(
                (xp[0] - xm[0]) * k,
                (yp[0] - ym[0]) * k,
                (xp[1] - xm[1]) * k,
                (yp[1] - ym[1]) * k,
            );
            let least_scale = jacobian.svd(false, false).singular_values.min();
            let margin = 0.6 * least_scale * target.rings.pitch_m + 2.0;
            let print = Point3::new(x, y, 0.0);
            let to_eye = (eye - print).normalize();
            let sigma = camera.blur_px(&(camera_se3_target * print));
            let scale = jacobian.determinant().abs().sqrt();
            seen.push(SeenMarker {
                index,
                at,
                pixel,
                least_scale,
                whole: camera.sees_within(&pixel, margin),
                sigma,
                profile: Profile::new(&target.rings, scale, sigma),
                obliquity_deg: libm::acos(to_eye.z.clamp(-1.0, 1.0)).to_degrees(),
            });
        }
        (!seen.is_empty()).then_some(Self {
            world_se3_camera: *world_se3_camera,
            world_se3_target: *world_se3_target,
            seen,
        })
    }
}

/// What a camera sees of the target at a capture, lit.
pub(crate) struct View<'a> {
    field: Field<'a>,
    camera: &'a StationCamera,
    target: &'a RingTarget,
    sight: &'a Sight,
    /// Each marker's light, in the sight's order.
    lights: Vec<PointLight>,
}

impl<'a> View<'a> {
    /// `sight` of `target` through `camera`, in the light of `cell`.
    pub(crate) fn new(
        cell: &'a SolvedCell,
        camera: &'a StationCamera,
        target: &'a RingTarget,
        sight: &'a Sight,
    ) -> Self {
        let field = Field::new(
            cell,
            camera,
            target,
            &sight.world_se3_camera,
            &sight.world_se3_target,
        );
        let lights = sight
            .seen
            .iter()
            .map(|s| field.at(s.at, s.pixel, false))
            .collect();
        Self {
            field,
            camera,
            target,
            sight,
            lights,
        }
    }
}

impl View<'_> {
    /// The brightest paper in view, as its pixel weighs it, W/(m²·sr).
    pub(crate) fn brightest(&self) -> f64 {
        self.lights
            .iter()
            .map(|l| l.white + l.veil)
            .fold(0.0, f64::max)
    }

    /// Read the view at `exposure_s`.
    pub(crate) fn develop(&self, exposure_s: f64, options: &Options) -> ViewPrediction {
        let sensor = Develop::new(self.camera, exposure_s);
        let dn = |radiance: f64| sensor.dn(radiance);
        let max_dn = sensor.max_dn();
        let mut out = ViewPrediction {
            visible: self.sight.seen.len(),
            exposure_s,
            ..ViewPrediction::default()
        };
        let (mut whites, mut blacks) = (Vec::new(), Vec::new());
        let (mut veils, mut sigmas) = (Vec::new(), Vec::new());
        let (mut bound2, mut measured, mut saturated) = (0.0, 0usize, 0usize);
        for (s, l) in self.sight.seen.iter().zip(&self.lights) {
            let (white_dn, black_dn) = (dn(l.white + l.veil), dn(l.black + l.veil));
            let levels = MarkerLevels { white_dn, black_dn };
            let rings = &self.target.rings;
            let result = s.profile.analyse(&levels, &|l| sensor.variance(l), max_dn);
            let step = self
                .field
                .veil_step(s.at, rings.outer_ink_m(), s.pixel, &dn);
            let found = found_probability(&MarkerFeatures {
                relative_blur: s.sigma / (s.least_scale * rings.outer_radius_m()).max(1e-12),
                clipped: white_dn >= max_dn,
                veil_step_share: step.share,
                obliquity_deg: s.obliquity_deg,
                contrast_share: (white_dn - black_dn) / max_dn,
            });
            if s.whole {
                out.whole += 1;
                out.found += found;
                // A clipped marker counts as saturated; its bound says nothing.
                if result.bound_px.is_finite() && white_dn < max_dn {
                    bound2 += result.bound_px * result.bound_px;
                    measured += 1;
                }
            }
            whites.push(result.p90_dn);
            blacks.push(result.p10_dn);
            veils.push(dn(l.veil) - sensor.black_dn());
            sigmas.push(s.sigma);
            saturated += usize::from(white_dn * options.headroom >= max_dn);
            out.mirrored |= l.mirrored;
            if options.markers {
                out.markers.push(Marker {
                    index: s.index,
                    pixel: s.pixel,
                    whole: s.whole,
                    white_dn,
                    black_dn,
                    sigma_px: s.sigma,
                    bound_px: result.bound_px,
                    veil_step_share: step.share,
                    obliquity_deg: s.obliquity_deg,
                    found,
                });
            }
        }
        out.white_dn = median(&mut whites);
        out.black_dn = median(&mut blacks);
        out.veil_dn = median(&mut veils);
        out.blur_px = median(&mut sigmas);
        out.saturated = saturated as f64 / self.lights.len() as f64;
        if measured > 0 {
            out.bound_px = (bound2 / measured as f64).sqrt();
        }
        self.mirror_steps(&mut out, &dn, options);
        out
    }

    /// The veil steps at the lights' mirror images, which may fall between the markers.
    fn mirror_steps(&self, out: &mut ViewPrediction, dn: &dyn Fn(f64) -> f64, options: &Options) {
        let Some(lift) = self.field.lift() else {
            return;
        };
        let r = self.target.rings.outer_radius_m();
        let [x0, y0, x1, y1] = self.target.extent();
        let images = mirror_images(
            self.field.lights(),
            &self.field.eye,
            &self.sight.world_se3_target,
            lift,
            [x0 - r, y0 - r, x1 + r, y1 + r],
            options.margin_m,
        );
        out.mirrored |= !images.is_empty();
        let camera_se3_target = self.sight.world_se3_camera.inverse() * self.sight.world_se3_target;
        for q in images
            .iter()
            .step_by(images.len().div_ceil(options.mirror_points.max(1)).max(1))
        {
            let top = camera_se3_target * Point3::new(q[0], q[1], lift);
            let Some(pixel) = self.camera.project(&top) else {
                continue;
            };
            let step = self
                .field
                .veil_step(*q, self.target.rings.outer_ink_m(), pixel, dn);
            out.veil_step_share = out.veil_step_share.max(step.share);
            if step.share > VEIL_STEP_MAX_SHARE {
                break;
            }
        }
    }
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The blur settings at `wavelength_m` with a floor.
pub(crate) fn blur_settings(wavelength_m: f64, floor_sigma_px: f64) -> BlurSettings {
    BlurSettings::new(wavelength_m).with_floor_sigma_px(floor_sigma_px)
}
