//! The mirror-footprint glare criterion (`etendue_core::radiometry::mirror`) on a scene: its
//! lights as emitters, its targets' surfaces as prints, its planar patterns, and over a baked
//! scenario every camera at every capture ([`scenario`]).

mod scenario;

pub use scenario::{
    CameraSummary, ENCLOSURE_NOTE, GlareReport, GlareRow, NOTE, Summary, TierShares, Worst, note,
    scenario, summarise,
};

use etendue_core::radiometry::annulus::annulus_radiance;
use etendue_core::radiometry::annulus_taper::tapered_annulus_radiance;
use etendue_core::radiometry::mirror::{
    Emitter, EmitterShape, Glare, Interface, Options, Pattern, Print, Surround, View, evaluate_in,
};
use etendue_scene::{CoverFinish, LightShape, LightSpec, SceneSpec, SurfaceSpec, TargetGeometry};
use nalgebra::Isometry3;
use vision_calibration_core::CameraModel;
use vision_calibration_dataset::TargetSpec as Board;

use crate::cell::CellLight;
use crate::light_field::WallLight;
use crate::{Error, Result};

/// The paper and ink of a target without surface optics: those the renderer prints without them.
pub const PAPER: f64 = 0.8;
/// See [`PAPER`].
pub const INK: f64 = 0.04;

/// Light `light` at `world_se3_light` as an emitter: an annulus (its taper included) or a
/// rectangle, at the radiance its power gives a Lambertian emitter of its area. `None` for a
/// light the criterion does not take (a point, a spot, an indirect station).
#[must_use]
pub fn emitter(light: &LightSpec, world_se3_light: Isometry3<f64>) -> Option<Emitter> {
    let (shape, radiance) = match light.shape {
        LightShape::Annulus {
            inner_radius_m,
            outer_radius_m,
            edge_taper,
        } => {
            let taper_m = edge_taper.map_or([0.0, 0.0], |t| [t.inner_width_m, t.outer_width_m]);
            let radiance = if edge_taper.is_some() {
                tapered_annulus_radiance(light.power_w, inner_radius_m, outer_radius_m, taper_m)
            } else {
                annulus_radiance(light.power_w, inner_radius_m, outer_radius_m)
            };
            (
                EmitterShape::Annulus {
                    inner_m: inner_radius_m,
                    outer_m: outer_radius_m,
                    taper_m,
                },
                radiance,
            )
        }
        LightShape::Area { size_m } => (
            EmitterShape::Rectangle { size_m },
            light.power_w / (core::f64::consts::PI * size_m[0] * size_m[1]),
        ),
        _ => return None,
    };
    Some(Emitter {
        world_se3_light,
        radiance,
        shape,
    })
}

/// A target's surface as the criterion's print: its reflectances and its specular interface (the
/// cover's top when it has one, else its own glossy front); fixed paper and ink without one.
#[must_use]
pub fn print(surface: Option<&SurfaceSpec>) -> Print {
    let Some(s) = surface else {
        return Print {
            white: PAPER,
            black: INK,
            interface: Interface::None,
        };
    };
    let interface = match (&s.cover, &s.specular) {
        (Some(c), _) => Interface::Cover {
            index: c.refractive_index,
            thickness_m: c.thickness_m,
            clear: matches!(c.finish, CoverFinish::Clear),
        },
        (None, Some(f)) => Interface::Front {
            index: f.refractive_index,
        },
        (None, None) => Interface::None,
    };
    Print {
        white: s.white_reflectance,
        black: s.black_reflectance,
        interface,
    }
}

/// The feature pitch of a target's pattern, metres: a ring grid's pitch, a board's square; a
/// fiftieth of a plain rectangle's shorter side.
#[must_use]
pub fn pitch_m(geometry: &TargetGeometry) -> Option<f64> {
    use etendue_scene::PrintedTarget as P;
    match geometry {
        TargetGeometry::Board { board } => match board {
            Board::Ringgrid { pitch_m, .. } => Some(*pitch_m),
            Board::Chessboard { square_size_m, .. } | Board::Charuco { square_size_m, .. } => {
                Some(*square_size_m)
            }
            Board::Puzzleboard { cell_size_m, .. } => Some(*cell_size_m),
            #[allow(unreachable_patterns)]
            _ => None,
        },
        TargetGeometry::Printed { target } => match target {
            P::Chessboard { square_size_mm, .. }
            | P::MarkerBoard { square_size_mm, .. }
            | P::Charuco { square_size_mm, .. }
            | P::PuzzleBoard { square_size_mm, .. } => Some(square_size_mm / 1000.0),
            P::PuzzlePole { .. } => None,
        },
        TargetGeometry::Rectangle { width, height } => Some(width.min(*height) / 50.0),
    }
}

/// A planar target's pattern at `world_se3_target`: its extent about the origin and its pitch.
/// `None` for a target that is not planar or of unknown size.
#[must_use]
pub fn pattern(geometry: &TargetGeometry, world_se3_target: Isometry3<f64>) -> Option<Pattern> {
    let [w, h] = geometry.extent_m()?;
    Some(Pattern {
        world_se3_target,
        rect_m: [-0.5 * w, -0.5 * h, 0.5 * w, 0.5 * h],
        pitch_m: pitch_m(geometry)?,
    })
}

/// The ambient radiance the criterion takes for `scene`: the options' own when it is set
/// (above 0), else the scene's `ambient`, its colour weighted to a luminance (Rec. 709), else 0.
#[must_use]
pub fn ambient_radiance(scene: &SceneSpec, options: &Options) -> f64 {
    if options.ambient_radiance > 0.0 {
        return options.ambient_radiance;
    }
    scene.ambient.map_or(0.0, |a| {
        let [r, g, b] = a.rgb_radiance();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    })
}

/// The criterion of scene camera `camera` (`models[camera]`, at its projection frame
/// `world_se3_camera`) on target `target` under light `light`, each at its world pose.
///
/// # Errors
///
/// [`Error::InvalidInput`] for an unknown id, a light the criterion does not take, or a target
/// that is not planar.
pub fn view(
    scene: &SceneSpec,
    models: &[CameraModel],
    camera: (&str, Isometry3<f64>),
    target: (&str, Isometry3<f64>),
    light: (&str, Isometry3<f64>),
    options: &Options,
) -> Result<Glare> {
    view_in_cell(scene, models, camera, target, light, options, None)
}

/// [`view`] with the walls of a solved enclosure `cell` in tier 3: the irradiance they return to
/// the target and the veil they mirror in its cover (`light_field::WallLight`, on the light
/// field's default lattice). Without one it is [`view`], bit for bit.
///
/// # Errors
///
/// As [`view`].
#[allow(clippy::too_many_arguments)]
pub fn view_in_cell(
    scene: &SceneSpec,
    models: &[CameraModel],
    (camera, world_se3_camera): (&str, Isometry3<f64>),
    (target, world_se3_target): (&str, Isometry3<f64>),
    (light, world_se3_light): (&str, Isometry3<f64>),
    options: &Options,
    cell: Option<&CellLight>,
) -> Result<Glare> {
    let index = scene
        .cameras
        .iter()
        .position(|c| c.id == camera)
        .ok_or_else(|| Error::InvalidInput(format!("no camera `{camera}`")))?;
    let t = scene
        .targets
        .iter()
        .find(|t| t.id == target)
        .ok_or_else(|| Error::InvalidInput(format!("no target `{target}`")))?;
    let l = scene
        .lights
        .iter()
        .find(|l| l.id == light)
        .ok_or_else(|| Error::InvalidInput(format!("no light `{light}`")))?;
    let emitter = emitter(l, world_se3_light).ok_or_else(|| {
        Error::InvalidInput(format!(
            "light `{light}` is not an annulus or an area light"
        ))
    })?;
    let pattern = pattern(&t.geometry, world_se3_target)
        .ok_or_else(|| Error::InvalidInput(format!("target `{target}` is not a planar pattern")))?;
    let view = View {
        model: &models[index],
        resolution: scene.cameras[index].resolution,
        world_se3_camera,
    };
    let options = Options {
        ambient_radiance: ambient_radiance(scene, options),
        ..*options
    };
    let lattice = crate::light_field::Options::default().lattice as usize;
    let walls = cell.map(|c| WallLight::new(c, world_se3_target, pattern.rect_m, lattice));
    Ok(evaluate_in(
        &view,
        &pattern,
        &print(t.surface.as_ref()),
        &emitter,
        &options,
        walls.as_ref().map(|w| w as &dyn Surround),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::{AnnulusTaper, CoverSpec, FrameRef, SpecularSpec};

    fn light(shape: LightShape) -> LightSpec {
        LightSpec {
            id: "table".into(),
            parent: FrameRef::world(),
            parent_se3_self: Isometry3::identity(),
            power_w: 6.0,
            color: [1.0; 3],
            shape,
        }
    }

    #[test]
    fn lights_become_emitters_at_the_renderers_radiance() {
        let hard = emitter(
            &light(LightShape::Annulus {
                inner_radius_m: 0.09,
                outer_radius_m: 0.35,
                edge_taper: None,
            }),
            Isometry3::identity(),
        )
        .unwrap();
        assert_eq!(hard.radiance, annulus_radiance(6.0, 0.09, 0.35));
        let soft = emitter(
            &light(LightShape::Annulus {
                inner_radius_m: 0.09,
                outer_radius_m: 0.35,
                edge_taper: Some(AnnulusTaper {
                    inner_width_m: 0.1,
                    outer_width_m: 0.1,
                }),
            }),
            Isometry3::identity(),
        )
        .unwrap();
        assert_eq!(
            soft.radiance,
            tapered_annulus_radiance(6.0, 0.09, 0.35, [0.1, 0.1])
        );
        assert!(matches!(
            soft.shape,
            EmitterShape::Annulus {
                taper_m: [0.1, 0.1],
                ..
            }
        ));
        assert!(
            emitter(
                &light(LightShape::Point { radius_m: 0.0 }),
                Isometry3::identity()
            )
            .is_none()
        );
    }

    #[test]
    fn the_cover_is_the_interface_that_mirrors() {
        let mut s = SurfaceSpec {
            white_reflectance: 0.2,
            black_reflectance: 0.025,
            specular: Some(SpecularSpec {
                refractive_index: 1.57,
                lobe_fwhm_rad: 0.26,
            }),
            cover: Some(CoverSpec {
                thickness_m: 0.00155,
                refractive_index: 1.52,
                finish: CoverFinish::Clear,
                laser_scatter: None,
            }),
        };
        assert_eq!(
            print(Some(&s)).interface,
            Interface::Cover {
                index: 1.52,
                thickness_m: 0.00155,
                clear: true
            }
        );
        s.cover = None;
        assert_eq!(print(Some(&s)).interface, Interface::Front { index: 1.57 });
        assert_eq!(print(None).interface, Interface::None);
    }

    #[test]
    fn a_rectangle_is_stepped_by_a_fiftieth_of_its_side() {
        let g: TargetGeometry =
            serde_json::from_str(r#"{"type": "rectangle", "width": 0.2, "height": 0.1}"#).unwrap();
        assert_eq!(pitch_m(&g), Some(0.002));
        let p = pattern(&g, Isometry3::identity()).unwrap();
        assert_eq!(p.rect_m, [-0.1, -0.05, 0.1, 0.05]);
    }
}
