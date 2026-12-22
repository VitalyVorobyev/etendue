//! The lights a search tries, as points of the unit cube: a number of lights, each a soft ring
//! table about the rig's axis or a rectangular panel anywhere, with its size and its power.

use std::f64::consts::PI;

use etendue_scene::{AnnulusTaper, FrameRef, LightShape, LightSpec};
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};

use super::keep_out::KeepOut;

/// Values per light, after the light count.
const PER_LIGHT: usize = 9;

/// The radiant power of one light, W, on a log scale.
const POWER_W: [f64; 2] = [0.2, 30.0];

/// A panel's side, metres.
const PANEL_M: [f64; 2] = [0.02, 0.8];
/// A table's height over the cameras' plane, toward the target.
const TABLE_HEIGHT_M: [f64; 2] = [-0.03, 0.05];
/// A table's inner radius beyond the least one, its width, and its edges' ramps.
const TABLE_INNER_M: [f64; 2] = [0.0, 0.2];
const TABLE_WIDTH_M: [f64; 2] = [0.05, 0.35];
const TAPER_M: [f64; 2] = [0.0, 0.15];

/// The least throw from a panel to the wall it faces, metres: closer, it lights a spot the
/// walls' solve cannot resolve.
const MIN_THROW_M: f64 = 0.12;

/// Points per side checked over a panel.
const PANEL_POINTS: usize = 5;

/// The kinds of light tried.
pub(super) struct Space<'a> {
    pub(super) max_lights: usize,
    pub(super) keep: &'a KeepOut,
    /// Whether there are walls to face.
    pub(super) walls: bool,
    pub(super) color: [f64; 3],
}

/// Lights, and the share of their points that break a rule.
pub(super) struct Decoded {
    pub(super) lights: Vec<LightSpec>,
    pub(super) violation: f64,
}

fn lerp([a, b]: [f64; 2], t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn unlerp([a, b]: [f64; 2], v: f64) -> f64 {
    ((v - a) / (b - a)).clamp(0.0, 1.0)
}

fn log(r: [f64; 2]) -> [f64; 2] {
    r.map(libm::log)
}

impl Space<'_> {
    pub(super) fn dim(&self) -> usize {
        1 + PER_LIGHT * self.max_lights
    }

    /// The panel's position along axis `k`: 2 cm off the room's sides.
    fn along(&self, k: usize) -> [f64; 2] {
        let [lo, hi] = self.keep.room;
        [lo[k] + 0.02, hi[k] - 0.02]
    }

    pub(super) fn decode(&self, u: &[f64]) -> Decoded {
        let n = 1 + ((u[0] * self.max_lights as f64) as usize).min(self.max_lights - 1);
        let (mut bad, mut total) = (0, 0);
        let lights = (0..n)
            .map(|i| {
                let v = &u[1 + PER_LIGHT * i..1 + PER_LIGHT * (i + 1)];
                let (pose, shape, points, extra) = if v[0] < 0.5 {
                    self.table(v)
                } else {
                    self.panel(v)
                };
                bad += extra;
                total += extra + points.len();
                bad += points
                    .iter()
                    .filter(|p| self.keep.broken_by(p).is_some())
                    .count();
                LightSpec {
                    id: format!("light_{}", i + 1),
                    parent: FrameRef::world(),
                    parent_se3_self: pose,
                    power_w: libm::exp(lerp(log(POWER_W), v[8])),
                    color: self.color,
                    shape,
                }
            })
            .collect();
        Decoded {
            lights,
            violation: bad as f64 / total as f64,
        }
    }

    /// A table's pose, shape, points, and further points broken.
    fn table(&self, v: &[f64]) -> (Isometry3<f64>, LightShape, Vec<Point3<f64>>, usize) {
        let facing = if self.keep.up { 1.0 } else { -1.0 };
        let [x, y] = self.keep.axis;
        let z = self.keep.level + facing * lerp(TABLE_HEIGHT_M, v[1]);
        let inner = self.keep.clear_radius_m + lerp(TABLE_INNER_M, v[4]);
        let width = lerp(TABLE_WIDTH_M, v[5]);
        // The ramps share the table's width.
        let ramps = [lerp(TAPER_M, v[2]), lerp(TAPER_M, v[3])];
        let k = (width / (ramps[0] + ramps[1]).max(1e-12)).min(1.0) * (1.0 - 1e-9);
        let rotation = if self.keep.up {
            UnitQuaternion::identity()
        } else {
            UnitQuaternion::from_quaternion(nalgebra::Quaternion::new(0.0, 1.0, 0.0, 0.0))
        };
        let points = (0..8)
            .flat_map(|i| {
                let (sin, cos) = libm::sincos(PI * f64::from(i) / 4.0);
                [inner, inner + width].map(|r| Point3::new(x + r * cos, y + r * sin, z))
            })
            .collect();
        (
            Isometry3::from_parts(Translation3::new(x, y, z), rotation),
            LightShape::Annulus {
                inner_radius_m: inner,
                outer_radius_m: inner + width,
                edge_taper: Some(AnnulusTaper {
                    inner_width_m: k * ramps[0],
                    outer_width_m: k * ramps[1],
                }),
            },
            points,
            0,
        )
    }

    /// A panel's pose, shape, points, and further points broken.
    fn panel(&self, v: &[f64]) -> (Isometry3<f64>, LightShape, Vec<Point3<f64>>, usize) {
        let at = Vector3::from_fn(|k, _| lerp(self.along(k), v[1 + k]));
        let size = [lerp(PANEL_M, v[4]), lerp(PANEL_M, v[5])];
        // Its normal: the polar angle from up, and the azimuth.
        let (st, ct) = libm::sincos(PI * v[6]);
        let (sp, cp) = libm::sincos(2.0 * PI * v[7]);
        let normal = Vector3::new(st * cp, st * sp, ct);
        // One side stays level: across the azimuth.
        let side = Vector3::new(-sp, cp, 0.0);
        let rotation =
            UnitQuaternion::from_rotation_matrix(&nalgebra::Rotation3::from_basis_unchecked(&[
                side,
                normal.cross(&side),
                normal,
            ]));
        let pose = Isometry3::from_parts(Translation3::from(at), rotation);
        let mut extra = 0;
        if self.walls {
            let [lo, hi] = self.keep.room;
            let throw = (0..3)
                .filter(|&k| normal[k].abs() > 1e-9)
                .map(|k| {
                    let wall = if normal[k] > 0.0 { hi[k] } else { lo[k] };
                    (wall - at[k]) / normal[k]
                })
                .fold(f64::INFINITY, f64::min);
            if throw < MIN_THROW_M {
                extra = PANEL_POINTS * PANEL_POINTS;
            }
        }
        let f = |i: usize| i as f64 / (PANEL_POINTS - 1) as f64 - 0.5;
        let points = (0..PANEL_POINTS * PANEL_POINTS)
            .map(|i| {
                let local = Point3::new(
                    f(i % PANEL_POINTS) * size[0],
                    f(i / PANEL_POINTS) * size[1],
                    0.0,
                );
                pose * local
            })
            .collect();
        (pose, LightShape::Area { size_m: size }, points, extra)
    }

    /// The point nearest to `lights` (in the world), for a search to start from what stands
    /// there; `None` for more lights or other kinds than it tries.
    pub(super) fn encode(&self, lights: &[LightSpec]) -> Option<Vec<f64>> {
        let lit: Vec<&LightSpec> = lights.iter().filter(|l| l.power_w > 0.0).collect();
        if lit.is_empty() || lit.len() > self.max_lights {
            return None;
        }
        let mut u = vec![0.5; self.dim()];
        u[0] = (lit.len() as f64 - 0.5) / self.max_lights as f64;
        for (i, light) in lit.iter().enumerate() {
            let v = &mut u[1 + PER_LIGHT * i..1 + PER_LIGHT * (i + 1)];
            v[8] = unlerp(log(POWER_W), libm::log(light.power_w));
            let at = light.parent_se3_self.translation.vector;
            match &light.shape {
                LightShape::Annulus {
                    inner_radius_m,
                    outer_radius_m,
                    edge_taper,
                } => {
                    let facing = if self.keep.up { 1.0 } else { -1.0 };
                    let (a, b) =
                        edge_taper.map_or((0.0, 0.0), |t| (t.inner_width_m, t.outer_width_m));
                    v[0] = 0.25;
                    v[1] = unlerp(TABLE_HEIGHT_M, facing * (at.z - self.keep.level));
                    v[2] = unlerp(TAPER_M, a);
                    v[3] = unlerp(TAPER_M, b);
                    v[4] = unlerp(TABLE_INNER_M, inner_radius_m - self.keep.clear_radius_m);
                    v[5] = unlerp(TABLE_WIDTH_M, outer_radius_m - inner_radius_m);
                }
                LightShape::Area { size_m } => {
                    let r = light.parent_se3_self.rotation;
                    let n = r * Vector3::z();
                    v[0] = 0.75;
                    for k in 0..3 {
                        v[1 + k] = unlerp(self.along(k), at[k]);
                    }
                    v[6] = libm::acos(n.z.clamp(-1.0, 1.0)) / PI;
                    // A panel that faces up or down takes its azimuth from its own side.
                    let side = r * Vector3::x();
                    let azimuth = if libm::hypot(n.x, n.y) > 1e-3 {
                        libm::atan2(n.y, n.x)
                    } else {
                        libm::atan2(-side.x, side.y)
                    };
                    v[7] = azimuth.rem_euclid(2.0 * PI) / (2.0 * PI);
                    // Which of its sides stays level.
                    let level = Vector3::new(-libm::sin(azimuth), libm::cos(azimuth), 0.0);
                    let [a, b] = if side.dot(&level).abs() > std::f64::consts::FRAC_1_SQRT_2 {
                        *size_m
                    } else {
                        [size_m[1], size_m[0]]
                    };
                    v[4] = unlerp(PANEL_M, a);
                    v[5] = unlerp(PANEL_M, b);
                }
                _ => return None,
            }
        }
        Some(u)
    }
}
