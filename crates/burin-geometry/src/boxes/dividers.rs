//! Dividers standing inside a box: each held by tabs through slots in the bottom and in the two walls
//! it meets, and, where two cross, by half-lap slots, one cut halfway down from the top of the one and
//! the other halfway up from the bottom of the other.

use super::panel::{Panel, PanelKind};
use super::spec::{BoxProblem, BoxSpec, Lid};
use crate::geom::P;

/// How wide a tab is at most, as a share of the stretch of edge it stands in.
const TAB_SHARE: f64 = 1.0 / 3.0;

/// Adds the dividers of `spec` to the panels of a box `outside` wide, deep and tall, and cuts the slots
/// that hold them through its bottom and its walls.
pub(super) fn add(spec: &BoxSpec, outside: [f64; 3], panels: &mut Vec<Panel>) -> Result<(), BoxProblem> {
    let t = spec.thickness;
    let [w, d, h] = outside;
    let slot = t + spec.play;
    // Under a set-on lid's plug, or a closed top, the dividers stop a board lower.
    let height = match spec.lid {
        Lid::Closed | Lid::SetOn => h - 2.0 * t,
        Lid::Open | Lid::SlipOn => h - t,
        // Up to the bottom of the sliding lid.
        Lid::Sliding => spec.groove(h)[0] - t,
    };
    let [across, along] = spec.dividers;
    let roomy = |length: f64, n: usize| (length - 2.0 * t) / (n + 1) as f64 > 2.0 * slot;
    if height <= 2.0 * t || !roomy(w, across) || !roomy(d, along) {
        return Err(BoxProblem::TooSmall);
    }
    let (xs, ys) = (spaced(w, t, across), spaced(d, t, along));
    // Where the dividers of the other way cross each, from its own start.
    let (cross_x, cross_y): (Vec<f64>, Vec<f64>) = (xs.iter().map(|x| x - t).collect(), ys.iter().map(|y| y - t).collect());
    let ends = tabs(height, &[], spec.finger_up(), slot);
    let low_front_to_back = tabs(d - 2.0 * t, &cross_y, spec.finger_up(), slot);
    let low_side_to_side = tabs(w - 2.0 * t, &cross_x, spec.finger_up(), slot);
    let narrowest = ends.iter().chain(&low_front_to_back).chain(&low_side_to_side).map(|(a, b)| b - a).fold(f64::MAX, f64::min);
    if slot.min(narrowest + spec.play) < spec.cutter {
        return Err(BoxProblem::SlotsTooNarrow(slot.min(narrowest + spec.play)));
    }
    let shape = Shape { height, slot, t };
    let front_to_back = shape.divider(PanelKind::DividerFrontToBack, d - 2.0 * t, &cross_y, true, &low_front_to_back, &ends, spec);
    let side_to_side = shape.divider(PanelKind::DividerSideToSide, w - 2.0 * t, &cross_x, false, &low_side_to_side, &ends, spec);
    let holes = Holes { t, half: slot / 2.0, play: spec.play / 2.0 };
    for panel in panels.iter_mut().filter(|p| !p.in_lid()) {
        let (slots, first) = match panel.kind() {
            PanelKind::Bottom => {
                let mut slots = holes.across(&xs, &low_front_to_back);
                slots.extend(holes.along(&ys, &low_side_to_side));
                (slots, [first(&xs, w, t, slot), first(&ys, d, t, slot)])
            }
            PanelKind::Front | PanelKind::Back => (holes.across(&xs, &ends), [first(&xs, w, t, slot), t + height]),
            PanelKind::Left | PanelKind::Right => (holes.across(&ys, &ends), [first(&ys, d, t, slot), t + height]),
            _ => continue,
        };
        panel.add_slots(&slots, spec);
        panel.set_label_room([[t, t], first]);
    }
    panels.extend(xs.iter().map(|_| front_to_back.clone()));
    panels.extend(ys.iter().map(|_| side_to_side.clone()));
    Ok(())
}

/// Where `n` dividers stand, evenly between the walls of a box `length` long outside.
fn spaced(length: f64, t: f64, n: usize) -> Vec<f64> {
    (1..=n).map(|i| t + (length - 2.0 * t) * i as f64 / (n + 1) as f64).collect()
}

/// How far from the start of a panel the first slot begins: the end of the first compartment.
fn first(at: &[f64], length: f64, t: f64, slot: f64) -> f64 {
    at.first().map_or(length - t, |x| x - slot / 2.0)
}

/// The tabs along an edge `length` long, as (start, end): in each stretch between the `cuts` (and the
/// room a slot takes round each), one tab for every two finger widths, as wide as a finger.
fn tabs(length: f64, cuts: &[f64], finger: f64, slot: f64) -> Vec<(f64, f64)> {
    let mut bounds = vec![0.0];
    for c in cuts {
        bounds.extend([c - slot / 2.0, c + slot / 2.0]);
    }
    bounds.push(length);
    let mut out = Vec::new();
    for span in bounds.chunks(2) {
        let [a, b] = [span[0], span.get(1).copied().unwrap_or(span[0])];
        let s = b - a;
        if s <= 0.0 {
            continue;
        }
        let m = ((s / (2.0 * finger)).floor() as usize).max(1);
        let width = finger.min(s * TAB_SHARE);
        out.extend((0..m).map(|j| {
            let c = a + (j as f64 + 0.5) * s / m as f64;
            (c - width / 2.0, c + width / 2.0)
        }));
    }
    out
}

/// What every divider of a box shares: how tall it is, how wide its slots are, and the board.
struct Shape {
    height: f64,
    slot: f64,
    t: f64,
}

impl Shape {
    /// A divider `length` long between the walls, with tabs into the bottom (`low`) and into the walls
    /// (`ends`), and half-lap slots where the other dividers cross it, from the top or from the bottom.
    #[allow(clippy::too_many_arguments, reason = "the divider's every part, each named")]
    fn divider(
        &self,
        kind: PanelKind,
        length: f64,
        crossings: &[f64],
        from_top: bool,
        low: &[(f64, f64)],
        ends: &[(f64, f64)],
        spec: &BoxSpec,
    ) -> Panel {
        let (t, height) = (self.t, self.height);
        let (half, mid) = (self.slot / 2.0, height / 2.0);
        // The bottom edge, left to right: its tabs and, from the bottom, its slots, in their order.
        let mut along: Vec<(f64, [P; 4])> = low.iter().map(|&(a, b)| (a, [[a, 0.0], [a, -t], [b, -t], [b, 0.0]])).collect();
        if !from_top {
            along.extend(crossings.iter().map(|&c| (c, [[c - half, 0.0], [c - half, mid], [c + half, mid], [c + half, 0.0]])));
        }
        along.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut pts: Vec<P> = vec![[0.0, 0.0]];
        pts.extend(along.into_iter().flat_map(|(_, four)| four));
        pts.push([length, 0.0]);
        // Up the far end, its tabs into the wall.
        pts.extend(ends.iter().flat_map(|&(a, b)| [[length, a], [length + t, a], [length + t, b], [length, b]]));
        pts.push([length, height]);
        // Back along the top, right to left, with its slots from the top.
        if from_top {
            pts.extend(crossings.iter().rev().flat_map(|&c| [[c + half, height], [c + half, mid], [c - half, mid], [c - half, height]]));
        }
        pts.push([0.0, height]);
        // Down the near end.
        pts.extend(ends.iter().rev().flat_map(|&(a, b)| [[0.0, b], [-t, b], [-t, a], [0.0, a]]));
        let outline: Vec<P> = pts.into_iter().map(|p| [p[0] + t, p[1] + t]).collect();
        let mut panel = Panel::shaped(kind, &outline, [length + 2.0 * t, height + t], spec);
        let end = crossings.first().map_or(length, |c| c - half);
        panel.set_label_room([[t, t], [t + end, t + height]]);
        panel
    }
}

/// The slots in the bottom and the walls that the dividers' tabs go through.
struct Holes {
    t: f64,
    /// Half a slot's width.
    half: f64,
    /// Half the play: what a slot has more than its tab at each end.
    play: f64,
}

impl Holes {
    /// For dividers standing at `at` along the panel's width, their tabs along its height.
    fn across(&self, at: &[f64], tabs: &[(f64, f64)]) -> Vec<[P; 2]> {
        at.iter()
            .flat_map(|x| tabs.iter().map(move |(a, b)| [[x - self.half, self.t + a - self.play], [x + self.half, self.t + b + self.play]]))
            .collect()
    }

    /// For dividers standing at `at` along the panel's height, their tabs along its width.
    fn along(&self, at: &[f64], tabs: &[(f64, f64)]) -> Vec<[P; 2]> {
        at.iter()
            .flat_map(|y| tabs.iter().map(move |(a, b)| [[self.t + a - self.play, y - self.half], [self.t + b + self.play, y + self.half]]))
            .collect()
    }
}
