//! Tests of the stroke along the middle of a pocket, and of the rings that go on from it.

use super::*;

/// A slot a little over four tools wide, the next ring nearly a tool's width in: its middle is left
/// to a stroke.
fn slot() -> Op {
    pocket_of(vec![Path::closed(rect([5.0, 5.0], 8.0, 1.0875, 0.0))], 0.25, 0.896)
}

/// The person's report: the tool cut along a slot's middle and back over the same line, then lifted
/// and started the next ring in a corner.
#[test]
fn a_slots_middle_is_cut_once_and_its_rings_follow_without_lifting() {
    let o = slot();
    let moves = safe(&o);
    assert_eq!(runs(&moves).len(), 1, "one cut, without lifting");
    // Crossings of the slot's middle, half way along it, at its middle.
    let middle = moves.windows(2).filter(|w| {
        let (a, b) = (w[0].p, w[1].p);
        !w[1].rapid && (a[0] - 5.0) * (b[0] - 5.0) < 0.0 && (a[1] - 5.0).abs() < 0.05
    });
    assert_eq!(middle.count(), 1, "the middle is cut one way only");
    assert_eq!(left_in(&o, &moves), Vec::<P>::new());
}

/// A slot hardly wider than the tool keeps its two walls: the way back cuts the other one.
#[test]
fn a_slot_hardly_wider_than_the_tool_keeps_both_walls() {
    let moves = safe(&pocket_of(vec![Path::closed(rect([5.0, 5.0], 8.0, 0.256, 0.0))], 0.25, 0.896));
    let ys: Vec<f64> = cuts(&moves).iter().map(|p| p[1]).collect();
    let (lo, hi) = ys.iter().fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
    assert!((hi - lo - 0.006).abs() < 1e-3, "{lo} to {hi}");
}

/// The person's idea: rather than a thin last pass, the rings share the width. They are evenly apart,
/// never further than the stepover, and nothing is left behind.
#[test]
fn the_rings_share_the_width_when_asked() {
    // The gaps between the straight passes across the slot, at x = 5.
    let gaps = |o: &Op| {
        let moves = safe(o);
        assert_eq!(left_in(o, &moves), Vec::<P>::new());
        let mut ys: Vec<f64> =
            moves.windows(2).filter(|w| !w[1].rapid && (w[0].p[0] - 5.0) * (w[1].p[0] - 5.0) < 0.0).map(|w| w[0].p[1]).collect();
        ys.sort_by(f64::total_cmp);
        ys.windows(2).map(|w| w[1] - w[0]).collect::<Vec<f64>>()
    };
    for stepover in [0.896, 0.6, 0.4] {
        let mut o = slot();
        o.tool.stepover = stepover;
        let plain = gaps(&o);
        o.even_rings = true;
        let even = gaps(&o);
        let step = even[0];
        assert!(step <= 0.25 * stepover + 1e-3, "{stepover}: {even:?}");
        // The middle is only cut when the tool leaves something there: otherwise twice the step across.
        let same = |g: &f64| (g - step).abs() < 0.01 || (step <= 0.125 && (g - 2.0 * step).abs() < 0.01);
        assert!(even.iter().all(same), "{stepover}: {even:?}");
        assert!(!plain.iter().all(same), "{stepover}: {plain:?}");
    }
    // A slot with room for the wall pass only has nothing to share.
    let mut thin = pocket_of(vec![Path::closed(rect([5.0, 5.0], 8.0, 0.256, 0.0))], 0.25, 0.896);
    let plain = safe(&thin);
    thin.even_rings = true;
    assert_eq!(cuts(&plain), cuts(&safe(&thin)));
}
