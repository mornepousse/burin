//! Helpers for the tests of the jointed models: the fingers along one edge of a piece's outline, and
//! the check that two mating edges' fingers go into each other's gaps.

use crate::geom::P;

/// The stretches of `outline` lying where its coordinate `across` (0 for x, 1 for y) is `level`, as
/// (from, to) along the other coordinate, in order: the fingers of the edge there.
pub(in crate::makers) fn fingers_at(outline: &[P], across: usize, level: f64) -> Vec<[f64; 2]> {
    let (along, n) = (1 - across, outline.len());
    let on = |p: P| (p[across] - level).abs() < 1e-9;
    let mut found: Vec<[f64; 2]> = (0..n)
        .map(|i| (outline[i], outline[(i + 1) % n]))
        .filter(|(a, b)| on(*a) && on(*b))
        .map(|(a, b)| [a[along].min(b[along]), a[along].max(b[along])])
        .collect();
    found.sort_by(|a, b| a[0].total_cmp(&b[0]));
    found
}

/// Checks that the fingers of two mating edges go into each other's gaps: taken together, from one
/// end of the joint, `span`, to the other, they come one edge then the other, `play` apart. Where the
/// joint stops at a third piece's face, the finger there stops half the play short of it.
pub(in crate::makers) fn interlock(one: &[[f64; 2]], other: &[[f64; 2]], span: [f64; 2], play: f64) {
    let mut all: Vec<([f64; 2], bool)> = one.iter().map(|f| (*f, true)).chain(other.iter().map(|f| (*f, false))).collect();
    all.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    assert!(all.len() >= 4, "{all:?}");
    let near = |a: f64, b: f64| (a - b).abs() < play / 2.0 + 1e-9;
    assert!(near(all[0].0[0], span[0]) && near(all[all.len() - 1].0[1], span[1]), "{all:?}");
    for pair in all.windows(2) {
        let ((before, mine), (after, theirs)) = (pair[0], pair[1]);
        assert_ne!(mine, theirs, "two fingers of one edge follow each other: {all:?}");
        assert!((after[0] - before[1] - play).abs() < 1e-9, "not the play apart: {all:?}");
    }
}
