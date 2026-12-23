use super::*;
use crate::geom::{area_of, Path, P};

fn spec() -> BoxSpec {
    BoxSpec {
        size: [200.0, 150.0, 100.0],
        measured: Measured::Outside,
        lid: Lid::Closed,
        thickness: 6.0,
        // About 20 wide.
        fingers: [9, 7, 5],
        play: 0.0,
        lid_play: 0.5,
        lid_height: 30.0,
        dividers: [0, 0],
        cutter: 0.0,
        screws: None,
        handles: None,
        nuts: None,
        tenons: None,
        mitred: false,
        reliefs: true,
    }
}

fn area(p: &Panel) -> f64 {
    area_of(&Path::closed(p.outline().to_vec()))
}

fn inside(pts: &[P], q: P) -> bool {
    let mut odd = false;
    let n = pts.len();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a[1] > q[1]) != (b[1] > q[1]) && q[0] < a[0] + (q[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

#[test]
fn a_closed_box_has_six_panels_of_its_outside_sizes() {
    let panels = spec().panels().unwrap();
    let kinds: Vec<PanelKind> = panels.iter().map(|p| p.kind()).collect();
    use PanelKind::*;
    assert_eq!(kinds, vec![Bottom, Top, Front, Back, Left, Right]);
    let size = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap().size();
    assert_eq!(size(Bottom), [200.0, 150.0]);
    assert_eq!(size(Front), [200.0, 100.0]);
    assert_eq!(size(Left), [150.0, 100.0]);
    for p in &panels {
        assert!(p.outline().iter().all(|q| q[0] >= -1e-9 && q[1] >= -1e-9 && q[0] <= p.size()[0] + 1e-9 && q[1] <= p.size()[1] + 1e-9));
    }
}

/// With no play, the six panels fill the box's walls exactly: their areas add up to the outside of
/// the box less its inside, each board-thick square at a corner and strip along an edge counted once.
#[test]
fn the_panels_fill_the_walls_exactly() {
    let s = spec();
    let [w, d, h] = s.outside();
    let t = s.thickness;
    let volume = w * d * h - (w - 2.0 * t) * (d - 2.0 * t) * (h - 2.0 * t);
    let panels = s.panels().unwrap();
    let total: f64 = panels.iter().map(|p| area(p) * t).sum();
    assert!((total - volume).abs() < 1e-6, "{total} vs {volume}");
    let open = BoxSpec { lid: Lid::Open, ..s };
    let volume = w * d * h - (w - 2.0 * t) * (d - 2.0 * t) * (h - t);
    let total: f64 = open.panels().unwrap().iter().map(|p| area(p) * t).sum();
    assert!((total - volume).abs() < 1e-6, "open: {total} vs {volume}");
}

/// The front's corners are whole; the bottom's and the sides' are cut where the front's go.
#[test]
fn the_front_and_back_own_the_corners() {
    let panels = spec().panels().unwrap();
    let of = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap();
    let front = of(PanelKind::Front).outline();
    assert!(inside(front, [1.0, 1.0]) && inside(front, [199.0, 99.0]));
    let bottom = of(PanelKind::Bottom).outline();
    assert!(!inside(bottom, [1.0, 1.0]) && inside(bottom, [100.0, 75.0]));
    let left = of(PanelKind::Left).outline();
    assert!(!inside(left, [1.0, 1.0]) && !inside(left, [149.0, 99.0]));
}

/// An odd number of fingers on each edge, about as wide as asked, and the two panels along an
/// edge fit into each other: where one has a finger the other has a gap.
#[test]
fn fingers_and_gaps_alternate_and_match() {
    let panels = spec().panels().unwrap();
    let of = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap().outline().to_vec();
    let (front, bottom) = (of(PanelKind::Front), of(PanelKind::Bottom));
    // Along the front's bottom edge (y in 0..6) and the bottom's front edge (y in 0..6).
    let mut changes = 0;
    let mut last = None;
    for k in 0..1880 {
        let x = 6.0 + 0.1 + k as f64 * 0.1;
        let (f, b) = (inside(&front, [x, 3.0]), inside(&bottom, [x, 3.0]));
        assert!(f != b, "one of the two at x = {x}");
        if last.is_some_and(|l| l != f) {
            changes += 1;
        }
        last = Some(f);
    }
    // 188 between the corners at about 20: 9 fingers and gaps, 8 changes.
    assert_eq!(changes, 8);
}

#[test]
fn play_makes_fingers_narrower_than_their_gaps() {
    let s = BoxSpec { play: 0.2, ..spec() };
    let tight = spec().panels().unwrap();
    let loose = s.panels().unwrap();
    for (a, b) in tight.iter().zip(&loose) {
        assert!(area(b) < area(a), "{:?}", a.kind());
    }
}

#[test]
fn inside_corners_are_cleared_for_the_cutter() {
    let s = BoxSpec { cutter: 6.0, ..spec() };
    let plain = spec().panels().unwrap();
    let cleared = s.panels().unwrap();
    for (a, b) in plain.iter().zip(&cleared) {
        assert!(area(b) < area(a), "{:?}: material taken out at the inside corners", a.kind());
        assert!(b.outline().len() > a.outline().len());
    }
    // Every gap still takes a finger: the bottom of a gap on the front is past the board's depth.
    let front = cleared.iter().find(|p| p.kind() == PanelKind::Front).unwrap();
    // A dog-bone of radius 3.06 reaches 3.06 - 3.06 / sqrt(2) past the corner.
    let past = 3.06 - 3.06 * std::f64::consts::FRAC_1_SQRT_2;
    assert!(front.outline().iter().any(|q| (q[1] - (6.0 + past)).abs() < 0.05));
}

#[test]
fn inside_sizes_add_the_boards() {
    let s = BoxSpec { measured: Measured::Inside, ..spec() };
    assert_eq!(s.outside(), [212.0, 162.0, 112.0]);
    let open = BoxSpec { lid: Lid::Open, ..s };
    assert_eq!(open.outside(), [212.0, 162.0, 106.0]);
}

#[test]
fn boxes_that_cant_be_made_say_why() {
    assert_eq!(BoxSpec { thickness: 0.0, ..spec() }.panels(), Err(BoxProblem::NotASize));
    assert_eq!(BoxSpec { size: [10.0, 150.0, 100.0], ..spec() }.panels(), Err(BoxProblem::TooSmall));
    assert!(matches!(BoxSpec { fingers: [61, 45, 29], cutter: 6.0, ..spec() }.panels(), Err(BoxProblem::GapsTooNarrow(_))));
}

/// A box both badly typed (a negative size) and smaller than two boards: the person is told it is not a
/// size, before it is told it is too small.
#[test]
fn a_box_too_small_and_badly_typed_says_not_a_size_first() {
    assert_eq!(BoxSpec { size: [-5.0, 150.0, 100.0], ..spec() }.panels(), Err(BoxProblem::NotASize));
}

/// A set-on lid: the box is open at the top, and two plain panels come with it: the lid the size of the
/// box, and the plug that goes inside it with its play all round.
#[test]
fn a_set_on_lid_is_a_flat_lid_and_its_plug() {
    let s = BoxSpec { lid: super::Lid::SetOn, ..spec() };
    let panels = s.panels().unwrap();
    use PanelKind::*;
    let kinds: Vec<PanelKind> = panels.iter().map(|p| p.kind()).collect();
    assert_eq!(kinds, vec![Bottom, Front, Back, Left, Right, Lid, LidPlug]);
    let of = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap();
    assert_eq!(of(Lid).size(), [200.0, 150.0]);
    assert_eq!(of(Lid).outline().len(), 4);
    assert_eq!(of(LidPlug).size(), [200.0 - 12.0 - 1.0, 150.0 - 12.0 - 1.0]);
    // The walls are those of the open box.
    let open = BoxSpec { lid: super::Lid::Open, ..spec() }.panels().unwrap();
    assert_eq!(&panels[..5], &open[..]);
    assert_eq!(BoxSpec { lid_play: 70.0, ..s }.panels(), Err(BoxProblem::TooSmall));
}

/// A slip-on lid: a shallow open box, turned over, whose inside is the box's outside and the play.
#[test]
fn a_slip_on_lid_is_a_shallow_box_over_the_top() {
    let s = BoxSpec { lid: super::Lid::SlipOn, ..spec() };
    let panels = s.panels().unwrap();
    let open = BoxSpec { lid: super::Lid::Open, ..spec() }.panels().unwrap();
    assert_eq!(&panels[..5], &open[..]);
    let lid: Vec<&Panel> = panels[5..].iter().collect();
    assert!(lid.iter().all(|p| p.in_lid()) && !panels[..5].iter().any(|p| p.in_lid()));
    use PanelKind::*;
    assert_eq!(lid.iter().map(|p| p.kind()).collect::<Vec<_>>(), vec![Bottom, Front, Back, Left, Right]);
    // Inside it: 200 + 2 × 0.5 by 150 + 2 × 0.5, so 213 by 163 outside.
    assert_eq!(lid[0].size(), [213.0, 163.0]);
    assert_eq!(lid[1].size(), [213.0, 30.0]);
    assert_eq!(BoxSpec { lid_height: 10.0, ..s }.panels(), Err(BoxProblem::TooSmall));
}

/// Two dividers front to back and one side to side: three panels more, the bottom and the walls they meet
/// slotted, and each divider's tabs as many as the slots it goes through.
#[test]
fn dividers_stand_in_slots_and_cross_each_other() {
    let s = BoxSpec { dividers: [2, 1], cutter: 3.0, ..spec() };
    let panels = s.panels().unwrap();
    use PanelKind::*;
    let count = |k: PanelKind| panels.iter().filter(|p| p.kind() == k).count();
    assert_eq!((count(DividerFrontToBack), count(DividerSideToSide)), (2, 1));
    let of = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap();
    // Between the walls, standing on the bottom, up to the closed top; and the tabs of their ends.
    assert_eq!(of(DividerFrontToBack).size(), [150.0 - 12.0 + 12.0, 100.0 - 12.0 + 6.0]);
    assert_eq!(of(DividerSideToSide).size(), [200.0 - 12.0 + 12.0, 100.0 - 12.0 + 6.0]);
    let ends = of(DividerFrontToBack).outline().iter().filter(|p| p[0] < 1e-9).count() / 2;
    assert!(ends >= 1);
    // Each wall a divider meets has a slot for each of its end tabs; the others have none.
    assert_eq!(of(Front).holes().len(), 2 * ends);
    assert_eq!(of(Left).holes().len(), ends);
    assert!(of(Top).holes().is_empty());
    // The slots are as wide as the board and the play, no narrower than the cutter, and inside the panel.
    for p in [of(Bottom), of(Front), of(Left)] {
        for hole in p.holes() {
            let (xs, ys): (Vec<f64>, Vec<f64>) = hole.iter().map(|q| (q[0], q[1])).unzip();
            let span = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min);
            assert!(span(&xs).min(span(&ys)) >= 6.0 - 1e-9, "{:?}", p.kind());
            assert!(inside(p.outline(), hole[0]), "{:?}", p.kind());
        }
    }
    // Where they cross, each is cut halfway: one from the top, the other from the bottom.
    let mid = 6.0 + (100.0 - 12.0) / 2.0;
    assert!(of(DividerFrontToBack).outline().iter().any(|p| (p[1] - mid).abs() < 1e-9));
    assert!(of(DividerSideToSide).outline().iter().any(|p| (p[1] - mid).abs() < 1e-9));
    // A label goes where no slot is.
    let [lo, hi] = of(Bottom).label_room();
    assert!(hi[0] < 200.0 / 3.0 && hi[1] < 75.0 && lo[0] >= 6.0);
}

#[test]
fn dividers_need_slots_the_cutter_can_cut() {
    let s = BoxSpec { dividers: [1, 0], cutter: 8.0, ..spec() };
    assert!(matches!(s.panels(), Err(BoxProblem::SlotsTooNarrow(_))));
    let crowded = BoxSpec { dividers: [20, 0], ..spec() };
    assert_eq!(crowded.panels(), Err(BoxProblem::TooSmall));
}

#[test]
fn finger_counts_are_as_asked_made_odd() {
    let front = |fingers: [usize; 3]| {
        let panels = BoxSpec { fingers, ..spec() }.panels().unwrap();
        panels.into_iter().find(|p| p.kind() == PanelKind::Front).unwrap().outline().to_vec()
    };
    assert_eq!(front([4, 7, 5]), front([5, 7, 5]), "an even count is taken as the next odd one");
    assert_eq!(front([1, 7, 5]), front([3, 7, 5]), "at least three");
    assert_ne!(front([3, 7, 5]), front([5, 7, 5]));
    // 9 along the width: 5 fingers and 4 gaps on the front's bottom edge, 8 changes of depth there.
    let bottom_edge = front([9, 7, 5]).iter().filter(|p| p[1].abs() < 1e-9 || (p[1] - 6.0).abs() < 1e-9).count();
    assert!(bottom_edge >= 2 * 8, "{bottom_edge}");
    assert_eq!(BoxSpec::fingers_near(200.0, 6.0, 20.0), 9);
    assert_eq!(BoxSpec::fingers_near(100.0, 6.0, 20.0), 5);
    assert_eq!(spec().fingers_for(20.0), [9, 7, 5]);
}

/// A screw hole in the middle of every finger, halfway into the board: each goes through its finger
/// into the end of the panel it meets.
#[test]
fn a_screw_hole_in_every_finger() {
    let panels = BoxSpec { screws: Some(3.0), ..spec() }.panels().unwrap();
    let count = |kind: PanelKind| panels.iter().filter(|p| p.kind() == kind).map(|p| p.screws().len()).sum::<usize>();
    // Every finger of every edge, on one panel or the other: 4 edges of 9, of 7 and of 5.
    assert_eq!(panels.iter().map(|p| p.screws().len()).sum::<usize>(), 4 * 9 + 4 * 7 + 4 * 5);
    assert_eq!(count(PanelKind::Front), 5 + 5 + 3 + 3);
    assert_eq!(count(PanelKind::Bottom), 4 + 4 + 4 + 4);
    assert_eq!(count(PanelKind::Left), 3 + 3 + 2 + 2);
    for p in &panels {
        for s in p.screws() {
            assert!(inside(p.outline(), *s), "{:?} {s:?}", p.kind());
            // Halfway into the board from the nearest edge.
            let [w, h] = p.size();
            let edge = s[0].min(w - s[0]).min(s[1]).min(h - s[1]);
            assert!((edge - 3.0).abs() < 1e-9, "{:?} {s:?}", p.kind());
        }
    }
    // A screw on the front's bottom edge goes into the bottom where the bottom has a gap: its
    // finger fills that gap.
    let front = panels.iter().find(|p| p.kind() == PanelKind::Front).unwrap();
    let bottom = panels.iter().find(|p| p.kind() == PanelKind::Bottom).unwrap();
    for s in front.screws().iter().filter(|s| s[1] < 6.0) {
        assert!(!inside(bottom.outline(), [s[0], 3.0]), "{s:?}");
    }
    // None without.
    assert!(spec().panels().unwrap().iter().all(|p| p.screws().is_empty()));
}

#[test]
fn screws_must_fit_in_the_board_and_the_fingers() {
    assert!(matches!(BoxSpec { screws: Some(6.0), ..spec() }.panels(), Err(BoxProblem::ScrewsTooBig(r)) if r == 6.0));
    // 41 fingers up 100: 2.15 each, narrower than the board.
    let thin = BoxSpec { screws: Some(2.5), fingers: [9, 7, 41], ..spec() }.panels();
    assert!(matches!(thin, Err(BoxProblem::ScrewsTooBig(r)) if r < 2.5), "{thin:?}");
    assert!(BoxSpec { screws: Some(0.0), ..spec() }.panels().is_err());
}

/// A hand hole through the left and right panels, near their top, rounded at its ends; the label
/// goes under it.
#[test]
fn handles_are_hand_holes_near_the_top_of_the_sides() {
    let panels = BoxSpec { handles: Some([80.0, 25.0]), ..spec() }.panels().unwrap();
    for p in &panels {
        let sides = matches!(p.kind(), PanelKind::Left | PanelKind::Right);
        assert_eq!(p.holes().len(), usize::from(sides), "{:?}", p.kind());
    }
    let left = panels.iter().find(|p| p.kind() == PanelKind::Left).unwrap();
    let hole = &left.holes()[0];
    let ys: Vec<f64> = hole.iter().map(|p| p[1]).collect();
    let xs: Vec<f64> = hole.iter().map(|p| p[0]).collect();
    let top = ys.iter().copied().fold(f64::MIN, f64::max);
    let bottom = ys.iter().copied().fold(f64::MAX, f64::min);
    // Under the top's board, a hole's height of wood above it, 25 tall, 80 wide, in the middle.
    assert!((top - (100.0 - 6.0 - 25.0)).abs() < 1e-6, "{top}");
    assert!((top - bottom - 25.0).abs() < 1e-6);
    let (x0, x1) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
    assert!((x1 - x0 - 80.0).abs() < 1e-6 && ((x0 + x1) / 2.0 - 75.0).abs() < 1e-6);
    // Clockwise, as a hole is.
    assert!(super::handles::turning(hole) < 0.0);
    assert!(left.label_room()[1][1] <= bottom + 1e-9);
    // Under a slip-on lid's rim.
    let slip = BoxSpec { handles: Some([80.0, 20.0]), lid: Lid::SlipOn, ..spec() }.panels().unwrap();
    let left = slip.iter().find(|p| p.kind() == PanelKind::Left && !p.in_lid()).unwrap();
    let top = left.holes()[0].iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!(top <= 100.0 - (30.0 - 6.0) - 20.0 + 1e-6, "{top}");
    assert!(slip.iter().filter(|p| p.in_lid()).all(|p| p.holes().is_empty()));
}

#[test]
fn handles_that_dont_fit_say_why() {
    let too_wide = BoxSpec { handles: Some([140.0, 25.0]), ..spec() };
    assert_eq!(too_wide.panels(), Err(BoxProblem::HandlesDontFit));
    let too_tall = BoxSpec { handles: Some([80.0, 40.0]), ..spec() };
    assert_eq!(too_tall.panels(), Err(BoxProblem::HandlesDontFit));
    let thinner_than_the_cutter = BoxSpec { handles: Some([80.0, 5.0]), cutter: 6.0, ..spec() };
    assert_eq!(thinner_than_the_cutter.panels(), Err(BoxProblem::HandlesDontFit));
    let over_a_divider = BoxSpec { handles: Some([80.0, 25.0]), dividers: [0, 1], ..spec() };
    assert_eq!(over_a_divider.panels(), Err(BoxProblem::HandlesOverSlots));
    assert!(BoxSpec { handles: Some([80.0, 25.0]), dividers: [1, 0], ..spec() }.panels().is_ok());
}

fn m4() -> Nut {
    Nut { width: 7.0, thickness: 3.2, length: 20.0 }
}

/// With bolts and nuts, every gap between the corners has a T-shaped slot in its middle, open at the
/// gap's bottom, where the other panel's finger and its bolt go: a channel as wide as the hole, and a
/// pocket across it for the nut.
#[test]
fn nuts_sit_in_t_slots_where_the_bolts_come() {
    // No cutter, so no corner is cleared and the area lost is the slots alone.
    let s = BoxSpec { screws: Some(4.5), nuts: Some(m4()), cutter: 0.0, ..spec() };
    let panels = s.panels().unwrap();
    let plain = spec().panels().unwrap();
    let front = |ps: &[Panel]| ps.iter().find(|p| p.kind() == PanelKind::Front).unwrap().outline().to_vec();
    let bottom = |ps: &[Panel]| ps.iter().find(|p| p.kind() == PanelKind::Bottom).unwrap().outline().to_vec();
    // Each T takes away the channel and the pocket: (20 - 6 + 1.6) x 4.5, plus (7 + 0.0) x 3.2 wider.
    let one = 15.6 * 4.5 + (7.0 - 4.5) * 3.2;
    // The front's gaps between the corners: 4 on each 9-finger edge along the width, 2 on each 5 up
    // the height.
    let lost = area_of(&Path::closed(front(&plain))) - area_of(&Path::closed(front(&panels)));
    assert!((lost - 12.0 * one).abs() < 1e-6, "{lost} {}", 12.0 * one);
    let lost = area_of(&Path::closed(bottom(&plain))) - area_of(&Path::closed(bottom(&panels)));
    // The bottom: 5 gaps on each edge of 9 (it gives there), 3 on each of 7 (it keeps).
    assert!((lost - 16.0 * one).abs() < 1e-6, "{lost} {}", 16.0 * one);
    // The front's bolt holes line up with the bottom's slots: a hole's middle lies in a channel.
    let f = panels.iter().find(|p| p.kind() == PanelKind::Front).unwrap();
    let b = panels.iter().find(|p| p.kind() == PanelKind::Bottom).unwrap();
    for hole in f.screws().iter().filter(|s| s[1] < 6.0) {
        // In the bottom, just past the gap's bottom on the same side: outside its outline.
        assert!(!inside(b.outline(), [hole[0], 6.0 + 1.0]), "{hole:?}");
        assert!(inside(b.outline(), [hole[0] + 3.0, 6.0 + 1.0]), "{hole:?}");
    }
}

#[test]
fn bolts_and_nuts_that_dont_work_say_why() {
    let with = |nut: Nut, cutter: f64| BoxSpec { screws: Some(4.5), nuts: Some(nut), cutter, ..spec() }.panels();
    assert!(matches!(with(Nut { length: 10.0, ..m4() }, 3.0), Err(BoxProblem::BoltsTooShort(_))));
    assert_eq!(with(Nut { length: 80.0, ..m4() }, 3.0), Err(BoxProblem::BoltsTooLong));
    assert!(matches!(with(m4(), 4.0), Err(BoxProblem::NutSlotsTooNarrow(w)) if (w - 3.2).abs() < 1e-9));
    assert_eq!(with(Nut { width: 40.0, ..m4() }, 3.0), Err(BoxProblem::NutsTooWide));
    // Without screw holes, a nut does nothing.
    assert!(BoxSpec { nuts: Some(m4()), ..spec() }.panels().is_ok());
}

/// A sliding lid: the front stops at the bottom of the groove, the back and the sides go up full
/// height with a groove near their top, and the lid fits the grooves and reaches the front's face.
#[test]
fn a_sliding_lid_runs_in_grooves_over_the_front() {
    let s = BoxSpec { lid: super::Lid::Sliding, play: 0.2, ..spec() };
    let panels = s.panels().unwrap();
    let kinds: Vec<PanelKind> = panels.iter().map(Panel::kind).collect();
    use PanelKind::*;
    assert_eq!(kinds, [Bottom, Front, Back, Left, Right, SlidingLid]);
    let get = |k: PanelKind| panels.iter().find(|p| p.kind() == k).unwrap();
    // The groove: 6.2 wide, a board under the top.
    assert_eq!(s.groove(100.0), [100.0 - 12.0 - 0.2, 94.0]);
    assert!((get(Front).size()[1] - 87.8).abs() < 1e-9);
    for k in [Back, Left, Right] {
        assert_eq!(get(k).size()[1], 100.0, "{k:?}");
        assert_eq!(get(k).grooves().len(), 1, "{k:?}");
        let [lo, hi] = get(k).grooves()[0];
        assert!((lo[1] - 87.8).abs() < 1e-9 && (hi[1] - 94.0).abs() < 1e-9, "{k:?}");
    }
    assert!(get(Front).grooves().is_empty());
    // The left's groove is open at its front (x = 0), the right's, drawn from inside, at x = 150.
    assert!(get(Left).grooves()[0][0][0] < 0.0 && (get(Left).grooves()[0][1][0] - 147.0).abs() < 1e-9);
    assert!(get(Right).grooves()[0][1][0] > 150.0 && (get(Right).grooves()[0][0][0] - 3.0).abs() < 1e-9);
    // Above the front's top, the sides go on straight to their front edge.
    let left = get(Left);
    assert!(inside(left.outline(), [1.0, 95.0]) && inside(left.outline(), [1.0, 99.0]));
    let right = get(Right);
    assert!(inside(right.outline(), [149.0, 95.0]));
    assert!(super::handles::turning(right.outline()) > 0.0, "still anticlockwise");
    // The lid: into both side grooves and the back's, out to the front's face.
    assert_eq!(get(SlidingLid).size(), [200.0 - 6.0 - 0.2, 150.0 - 3.0 - 0.1]);
    // The walls still fill the box's sides exactly where they meet: the same area as an open box's
    // walls, less the front's top and plus nothing else.
    let open = BoxSpec { lid: super::Lid::Open, play: 0.2, ..spec() }.panels().unwrap();
    let back = |ps: &[Panel]| area(ps.iter().find(|p| p.kind() == Back).unwrap());
    assert!((back(&panels) - back(&open)).abs() < 1e-6);
}

/// Without play, the walls and the bottom of a box with a sliding lid fill an open box's walls
/// exactly, less the front above the groove's bottom: the sides' corners go on up there instead.
#[test]
fn the_sliding_lids_walls_fill_the_box_exactly() {
    let s = BoxSpec { lid: super::Lid::Sliding, ..spec() };
    let [w, d, h] = s.outside();
    let t = s.thickness;
    let low = s.groove(h)[0];
    let volume = w * d * h - (w - 2.0 * t) * (d - 2.0 * t) * (h - t) - (w - 2.0 * t) * t * (h - low);
    let panels = s.panels().unwrap();
    let total: f64 = panels.iter().filter(|p| p.kind() != PanelKind::SlidingLid).map(|p| area(p) * t).sum();
    assert!((total - volume).abs() < 1e-6, "{total} vs {volume}");
}

#[test]
fn a_sliding_lid_needs_grooves_the_cutter_can_cut() {
    let s = BoxSpec { lid: Lid::Sliding, cutter: 8.0, fingers: [5, 5, 3], ..spec() };
    assert!(matches!(s.panels(), Err(BoxProblem::GroovesTooNarrow(w)) if (w - 6.0).abs() < 1e-9));
}

/// Through tenons: the walls' tenons fill mortises in the bottom and the top exactly, so without
/// play the panels fill the box's walls, plus the plates reaching past them all round.
#[test]
fn through_tenons_fill_their_mortises() {
    for lid in [super::Lid::Closed, super::Lid::Open] {
        let s = BoxSpec { tenons: Some(10.0), lid, ..spec() };
        let [w, d, h] = s.outside();
        let t = s.thickness;
        let inner = (w - 2.0 * t) * (d - 2.0 * t) * if lid == super::Lid::Closed { h - 2.0 * t } else { h - t };
        let plates = if lid == super::Lid::Closed { 2.0 } else { 1.0 };
        let past = ((w + 20.0) * (d + 20.0) - w * d) * t * plates;
        let volume = w * d * h - inner + past;
        let panels = s.panels().unwrap();
        // The plates: holes, no edge cut.
        let bottom = panels.iter().find(|p| p.kind() == PanelKind::Bottom).unwrap();
        assert_eq!(bottom.size(), [220.0, 170.0]);
        assert_eq!(bottom.outline().len(), 4);
        // Every hole: the bottom's area less the mortises.
        let holes: f64 = bottom.holes().iter().map(|m| area_of(&Path::closed(m.clone())).abs()).sum();
        let total: f64 =
            panels.iter().map(|p| (area(p) - p.holes().iter().map(|m| area_of(&Path::closed(m.clone())).abs()).sum::<f64>()) * t).sum();
        assert!(holes > 0.0);
        assert!((total - volume).abs() < 1e-6, "{lid:?}: {total} vs {volume}");
        // Every mortise inside the plate, under a wall.
        for m in bottom.holes() {
            for p in m {
                assert!(p[0] > 10.0 - 1e-9 && p[0] < 210.0 + 1e-9 && p[1] > 10.0 - 1e-9 && p[1] < 160.0 + 1e-9, "{p:?}");
            }
        }
    }
    // No screw goes in a tenon.
    let screwed = BoxSpec { tenons: Some(10.0), screws: Some(3.0), ..spec() }.panels().unwrap();
    let front = screwed.iter().find(|p| p.kind() == PanelKind::Front).unwrap();
    assert_eq!(front.screws().len(), 3 + 3, "only up the sides, in the fingers of 5");
}

/// A mitred box: the bottom and four walls going round, each wall's upright edges chamfered and a
/// groove for the bottom; with the 45° faces taken off, the walls and the bottom fill the box.
#[test]
fn a_mitred_box_has_chamfered_walls_and_a_bottom_in_a_groove() {
    let s = BoxSpec { mitred: true, lid: super::Lid::Open, ..spec() };
    let [w, d, h] = s.outside();
    let t = s.thickness;
    let panels = s.panels().unwrap();
    let kinds: Vec<PanelKind> = panels.iter().map(|p| p.kind()).collect();
    assert_eq!(kinds, [PanelKind::Bottom, PanelKind::Front, PanelKind::Right, PanelKind::Back, PanelKind::Left]);
    for wall in &panels[1..] {
        let long = wall.size()[0];
        assert_eq!(wall.size()[1], h);
        assert_eq!(wall.outline().len(), 4, "straight edges: the V-bit makes the mitre");
        assert_eq!(wall.chamfers(), [[[0.0, 0.0], [0.0, h]], [[long, 0.0], [long, h]]]);
        assert_eq!(wall.grooves(), [[[0.0, t], [long, 2.0 * t + s.play]]]);
        assert!(wall.screws().is_empty() && wall.holes().is_empty());
    }
    // The bottom reaches half a board into each groove, less the play.
    assert_eq!(panels[0].size(), [w - t - s.play, d - t - s.play]);
    // Mitred, a wall's volume is its face less two 45° triangles of t by t along its height.
    let walls: f64 = panels[1..].iter().map(|p| (p.size()[0] * t - t * t) * h).sum();
    assert!((walls - (w * d - (w - 2.0 * t) * (d - 2.0 * t)) * h).abs() < 1e-6);
    // Inside sizes add the walls and the wood under the bottom's groove.
    let inside = BoxSpec { measured: super::Measured::Inside, ..s };
    assert_eq!(inside.outside(), [s.size[0] + 2.0 * t, s.size[1] + 2.0 * t, s.size[2] + 2.0 * t]);
    // A set-on lid goes on it; a closed top doesn't.
    assert!(BoxSpec { lid: super::Lid::SetOn, ..s }.panels().is_ok());
    assert_eq!(BoxSpec { lid: super::Lid::Closed, ..s }.panels(), Err(BoxProblem::MitredLid));
    assert!(matches!(BoxSpec { cutter: 20.0, ..s }.panels(), Err(BoxProblem::GroovesTooNarrow(_))));
}
