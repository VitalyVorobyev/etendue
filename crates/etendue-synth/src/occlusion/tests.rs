//! Gate G22a(1): occluders with a known shadow, classified exactly.

use etendue_core::geom::mesh::TriMesh;
use nalgebra::{Isometry3, Point3, Translation3, UnitQuaternion, Vector3};

use super::glb::tests::mesh_glb;
use super::*;

/// An axis-aligned box `[lo, hi]` as twelve triangles.
fn cuboid(lo: [f64; 3], hi: [f64; 3]) -> Vec<[Point3<f64>; 3]> {
    let cube = TriMesh::unit_cube(1.0);
    cube.triangles()
        .map(|t| {
            t.map(|v| {
                Point3::new(
                    lo[0] + (v.x + 0.5) * (hi[0] - lo[0]),
                    lo[1] + (v.y + 0.5) * (hi[1] - lo[1]),
                    lo[2] + (v.z + 0.5) * (hi[2] - lo[2]),
                )
            })
        })
        .collect()
}

/// Whether the open segment `from → to` meets the box `[lo, hi]` grown by `grow` (the box's
/// shadow, in closed form: the intersection of the three slabs' parameter intervals).
fn through_box(
    from: &Point3<f64>,
    to: &Point3<f64>,
    lo: [f64; 3],
    hi: [f64; 3],
    grow: f64,
) -> bool {
    let length = (to - from).norm();
    let (mut a, mut b) = (END_TOLERANCE_M / length, 1.0 - END_TOLERANCE_M / length);
    for k in 0..3 {
        let (o, d) = (from[k], to[k] - from[k]);
        let (l, h) = (lo[k] - grow, hi[k] + grow);
        if d == 0.0 {
            if o < l || o > h {
                return false;
            }
            continue;
        }
        let (s, t) = ((l - o) / d, (h - o) / d);
        a = a.max(s.min(t));
        b = b.min(s.max(t));
    }
    a <= b
}

/// An axis-aligned box: its low and high corners.
type Cuboid = ([f64; 3], [f64; 3]);

/// Every case: occluder boxes in their frame, the frame's pose, and the eye.
fn cases() -> Vec<(Vec<Cuboid>, Isometry3<f64>, Point3<f64>)> {
    let turned = Isometry3::from_parts(
        Translation3::new(0.03, -0.02, 0.1),
        UnitQuaternion::from_scaled_axis(Vector3::new(0.3, -0.2, 0.5)),
    );
    vec![
        // A cube half-way to the board, square on the axis.
        (
            vec![([-0.05, -0.05, 0.45], [0.05, 0.05, 0.55])],
            Isometry3::identity(),
            Point3::origin(),
        ),
        // A long bar across the view (a forearm), off-axis, and a second block.
        (
            vec![
                ([-0.4, 0.02, 0.6], [0.4, 0.06, 0.65]),
                ([0.1, -0.2, 0.3], [0.15, -0.1, 0.9]),
            ],
            Isometry3::identity(),
            Point3::new(0.01, -0.02, 0.0),
        ),
        // The same bar in a turned and shifted frame, seen from off the axis.
        (
            vec![([-0.4, 0.02, 0.5], [0.4, 0.06, 0.55])],
            turned,
            Point3::new(-0.05, 0.04, 0.02),
        ),
    ]
}

/// The board: a 41 × 41 grid in `z = 1`, about ±0.3 m, off the boxes' round numbers.
fn board() -> Vec<Point3<f64>> {
    (0..41)
        .flat_map(|i| (0..41).map(move |j| (i, j)))
        .map(|(i, j)| {
            Point3::new(
                -0.2987 + 0.015 * f64::from(i),
                -0.3011 + 0.015 * f64::from(j),
                1.0,
            )
        })
        .collect()
}

#[test]
fn g22a_1_a_box_hides_exactly_its_shadow() {
    let (mut blocked, mut clear, mut near_edge) = (0, 0, 0);
    for (boxes, world_se3_frame, eye) in cases() {
        let mut occluders = Occluders::none();
        for (k, (lo, hi)) in boxes.iter().enumerate() {
            occluders.push(Occluder::new(format!("box{k}"), &cuboid(*lo, *hi)));
        }
        let posed = occluders.posed(|_, _| Ok(world_se3_frame)).unwrap();
        let frame_se3_world = world_se3_frame.inverse();
        for p in board() {
            let (a, b) = (frame_se3_world * eye, frame_se3_world * p);
            // The closed form, with the box grown and shrunk by 1 nm: a point it cannot decide
            // lies on the shadow's edge (none should, on this grid).
            let inside = boxes
                .iter()
                .any(|(lo, hi)| through_box(&a, &b, *lo, *hi, -1e-9));
            let outside = !boxes
                .iter()
                .any(|(lo, hi)| through_box(&a, &b, *lo, *hi, 1e-9));
            let got = posed.blocked(&eye, &p);
            if inside {
                assert!(got, "{p} is in the shadow");
                blocked += 1;
            } else if outside {
                assert!(!got, "{p} is outside the shadow");
                clear += 1;
            } else {
                near_edge += 1;
            }
        }
    }
    println!(
        "G22a(1): {blocked} blocked, {clear} clear, {near_edge} on an edge; all as the closed form"
    );
    assert!(blocked > 300 && clear > 3000, "{blocked} {clear}");
    assert_eq!(near_edge, 0);
}

#[test]
fn g22a_1_marks_only_visible_points_and_ignores_the_surface_they_lie_on() {
    // A board 1 m ahead, a plate covering its left half at z = 0.5, a block flush behind it.
    let mut occluders = Occluders::none();
    occluders.push(Occluder::new(
        "plate",
        &cuboid([-0.5, -0.5, 0.5], [0.0, 0.5, 0.51]),
    ));
    occluders.push(Occluder::new(
        "flange",
        &cuboid([-0.5, -0.5, 1.0], [0.5, 0.5, 1.05]),
    ));
    let posed = occluders.posed(|_, _| Ok(Isometry3::identity())).unwrap();
    let points: Vec<BoardPoint> = [-0.2, 0.2]
        .iter()
        .map(|&x| BoardPoint::planar([x, 0.0], None, None))
        .collect();
    let target = Isometry3::translation(0.0, 0.0, 1.0);
    let mut seen: Vec<GtPoint> = (0..2)
        .map(|i| GtPoint {
            point: i,
            pixel: Some([0.0, 0.0]),
            occluded: None,
        })
        .collect();
    posed.mark(&mut seen, &points, &target, &[Point3::origin()]);
    assert_eq!(seen[0].occluded, Some(Occlusion::Blocked));
    assert_eq!(
        seen[1].occluded, None,
        "a point on the flange's face is not hidden by it"
    );
    // An earlier reason is kept; a second eye (a laser) can block what the camera sees.
    seen[1].occluded = None;
    seen[0].occluded = Some(Occlusion::OutsideImage);
    posed.mark(
        &mut seen,
        &points,
        &target,
        &[Point3::origin(), Point3::new(-0.8, 0.0, 0.0)],
    );
    assert_eq!(seen[0].occluded, Some(Occlusion::OutsideImage));
    assert_eq!(seen[1].occluded, Some(Occlusion::Blocked));
}

#[test]
fn a_glb_box_occludes_as_its_triangles_do() {
    let tris = cuboid([-0.05, -0.05, 0.45], [0.05, 0.05, 0.55]);
    let as_f32: Vec<[[f32; 3]; 3]> = tris
        .iter()
        .map(|t| t.map(|v| [v.x as f32, v.y as f32, v.z as f32]))
        .collect();
    let glb = Occluder::from_glb("box", &mesh_glb(&as_f32, serde_json::json!({}))).unwrap();
    assert_eq!(glb.triangle_count(), 12);
    let mut occluders = Occluders::none();
    occluders.push(glb);
    let posed = occluders.posed(|_, _| Ok(Isometry3::identity())).unwrap();
    assert!(posed.blocked(&Point3::origin(), &Point3::new(0.0, 0.0, 1.0)));
    assert!(!posed.blocked(&Point3::origin(), &Point3::new(0.2, 0.0, 1.0)));
    assert!(!PosedOccluders::none().blocked(&Point3::origin(), &Point3::new(0.0, 0.0, 1.0)));
}
