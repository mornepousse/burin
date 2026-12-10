//! Tests of replacing what is under a plane.

use super::*;
use crate::model3d::relief::Grid;

#[test]
fn what_is_under_the_plane_is_replaced() {
    let g = Grid { nx: 4, ny: 1, cell: 1.0, data: vec![0.0, 0.2, 0.5, 1.0] };
    assert_eq!(replaced(&g, 0.4, false, None).data, [0.0, 0.0, 0.5, 1.0]);
    assert_eq!(replaced(&g, 0.4, true, None).data, [0.0, 0.4, 0.5, 1.0]);
    let other = Grid { data: vec![0.3; 4], ..g.clone() };
    assert_eq!(replaced(&g, 0.4, false, Some(&other)).data, [0.3, 0.3, 0.5, 1.0]);
}
