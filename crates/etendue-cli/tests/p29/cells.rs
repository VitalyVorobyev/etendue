//! The study's two cameras and the target planes they look at: one camera of the six-camera
//! tilted ring (`examples/library/rigs/ring6_laser.json`) over the ring's working range, and the
//! same lens and sensor untilted, facing slanted planes.

use etendue_core::from_scene::physical_camera;
use etendue_core::optics::{CameraOptics, FocusPlane};
use etendue_scene::LibraryItem;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};

/// Image size, px.
pub const SIZE: [u32; 2] = [720, 540];

/// A camera and the target planes of its views (each target's frame in the camera's mechanical
/// frame; the print is its `z = 0` plane, its centre on the rig's or the camera's axis).
pub struct Cell {
    pub name: &'static str,
    pub optics: CameraOptics,
    pub views: Vec<Isometry3<f64>>,
    /// The axis the rig's cameras stand around, in the camera's mechanical frame: a point on it
    /// and its direction (the lens axis for a camera on its own).
    pub axis: (Point3<f64>, Vector3<f64>),
}

/// A target facing the camera (its +Z against the view's), turned `rx_deg` and `ry_deg` about
/// its own x and y.
fn turned(rx_deg: f64, ry_deg: f64) -> UnitQuaternion<f64> {
    UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI)
        * UnitQuaternion::from_axis_angle(&Vector3::x_axis(), rx_deg.to_radians())
        * UnitQuaternion::from_axis_angle(&Vector3::y_axis(), ry_deg.to_radians())
}

/// Target tilts of the views, degrees about the plane's x and y: a calibration's poses are not
/// all square to the rig.
const TILTS: [[f64; 2]; 8] = [
    [0.0, 0.0],
    [7.0, -4.0],
    [-6.0, 5.0],
    [3.0, 8.0],
    [-8.0, -3.0],
    [5.0, 6.0],
    [0.0, 0.0],
    [-4.0, -7.0],
];

/// Camera 0 of the six-camera ring, and planes across the rig's axis 95 to 200 mm ahead of the
/// entrance pupils (the real captures' 97 to 200 mm).
pub fn station() -> Cell {
    let path = format!(
        "{}/../../examples/library/rigs/ring6_laser.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let item: LibraryItem =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the library rig"))
            .expect("a library item");
    let (cameras, _) = item.rig.expect("a rig").expand("rig");
    let camera = &cameras[0];
    let physical = physical_camera(camera.optics.as_ref().expect("optics"), &camera.params)
        .expect("a physical camera");
    let optics = physical.optics().clone();
    let rig_se3_mech = camera.parent_se3_self;
    // The pupils' height in the rig's frame.
    let pupil = (rig_se3_mech * Point3::new(0.0, 0.0, optics.cardinal_points().entrance_pupil)).z;
    let heights = [0.095, 0.110, 0.125, 0.140, 0.155, 0.170, 0.185, 0.200];
    let views = heights
        .iter()
        .zip(TILTS)
        .map(|(h, [rx, ry])| {
            rig_se3_mech.inverse()
                * Isometry3::from_parts(Translation3::new(0.0, 0.0, pupil + h), turned(rx, ry))
        })
        .collect();
    Cell {
        name: "tilted ring camera",
        optics,
        views,
        axis: (
            rig_se3_mech.inverse() * Point3::origin(),
            rig_se3_mech.inverse() * Vector3::z(),
        ),
    }
}

/// The same lens, sensor and focus without the sensor tilt, facing planes 100 to 200 mm away
/// slanted 20° (so that the blur varies across each image, as on the tilted camera).
pub fn untilted() -> Cell {
    let tilted = station().optics;
    let optics = CameraOptics::new(
        *tilted.lens(),
        tilted.pixel_pitch_m(),
        tilted.focus_distance_m(),
        [0.0, 0.0],
        tilted.principal_point(),
    )
    .expect("untilted optics");
    let depths = [0.105, 0.120, 0.135, 0.150, 0.165, 0.180, 0.195, 0.210];
    let slants = [
        [20.0, 0.0],
        [0.0, 20.0],
        [-20.0, 0.0],
        [0.0, -20.0],
        [14.0, 14.0],
        [-14.0, 14.0],
        [20.0, 0.0],
        [0.0, -20.0],
    ];
    let views = depths
        .iter()
        .zip(slants)
        .map(|(z, [rx, ry])| Isometry3::from_parts(Translation3::new(0.0, 0.0, *z), turned(rx, ry)))
        .collect();
    Cell {
        name: "untilted camera",
        optics,
        views,
        axis: (Point3::origin(), Vector3::z()),
    }
}

impl Cell {
    /// The plane in focus.
    pub fn focus(&self) -> FocusPlane {
        self.optics.plane_of_best_focus()
    }
}
