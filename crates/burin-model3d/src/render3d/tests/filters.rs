//! The filters that soften and shrink a grid of heights.

use super::*;

#[test]
fn shrinking_averages_and_keeps_the_places() {
    let z: Vec<f32> = (0..81).map(|i| (i % 9) as f32).collect();
    let small = shrunk(&z, 9, 9, 2, 5, 5);
    assert_eq!(small.len(), 25);
    // Along X it rises as before, a cell of the copy being two of the original.
    assert!((small[2] - 4.0).abs() < 1e-5, "{small:?}");
    assert!((small[3] - 6.0).abs() < 1e-5, "{small:?}");
}
