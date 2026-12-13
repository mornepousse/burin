use super::*;
use crate::geom::{area_of, Path, P};

fn spec() -> BoxSpec {
    BoxSpec {
        size: [200.0, 150.0, 100.0],
        measured: Measured::Outside,
        lid: Lid::Closed,
        thickness: 6.0,
        finger: 20.0,
        play: 0.0,
        lid_play: 0.5,
        lid_height: 30.0,
        cutter: 0.0,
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
    assert!(matches!(BoxSpec { finger: 3.0, cutter: 6.0, ..spec() }.panels(), Err(BoxProblem::GapsTooNarrow(_))));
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
