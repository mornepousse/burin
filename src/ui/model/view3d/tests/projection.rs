//! Tests of the camera and of the projection.

use super::*;

#[test]
fn a_place_on_the_material_is_found_back_with_and_without_perspective() {
    for flat in [false, true] {
        for (yaw, tilt) in [(0.0, 0.0), (-26.0, 30.0), (120.0, 75.0)] {
            let cam = Camera { flat, zoom: 2.0, ..Camera::look(yaw, tilt) };
            let proj = Projection::new(cam, TEST_VIEW, 10.0, 10.0);
            for (x, y) in [(0.0, 0.0), (9.5, 2.0), (3.0, 8.0)] {
                let back = proj.unproject(proj.project(x, y, 0.0));
                assert!((back[0] - x as f64).abs() < 1e-2 && (back[1] - y as f64).abs() < 1e-2, "{cam:?} {back:?}");
                let (eye, dir) = proj.ray(proj.project(x, y, 0.5));
                let t = (0.5 - eye[2]) / dir[2];
                let at = [eye[0] + dir[0] * t, eye[1] + dir[1] * t];
                assert!((at[0] - x).abs() < 1e-2 && (at[1] - y).abs() < 1e-2, "{cam:?} {at:?}");
            }
        }
    }
}

#[test]
fn unproject_undoes_project_on_the_top_surface() {
    let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(1300.0, 950.0));
    let proj = Projection::new(Camera::iso(), rect, 10.0, 10.0);
    for (x, y) in [(0.0, 0.0), (5.0, 5.0), (9.0, 2.0), (3.0, 8.0)] {
        let back = proj.unproject(proj.project(x, y, 0.0));
        assert!((back[0] - x as f64).abs() < 0.02 && (back[1] - y as f64).abs() < 0.02, "{x},{y} -> {back:?}");
    }
}

#[test]
fn default_camera_matches_the_angle_in_the_pictures() {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1360.0, 950.0));
    let p = Projection::new(Camera::iso(), rect, 10.0, 10.0);
    let (o, x, y) = (p.project(0.0, 0.0, 0.0), p.project(10.0, 0.0, 0.0), p.project(0.0, 10.0, 0.0));
    assert!(x.x > o.x && x.y > o.y, "the X edge runs right and down");
    assert!(y.x > o.x && y.y < o.y, "the Y edge runs right and up");
}
