//! What a box is asked to be: its sizes, its board, its fingers and its cutter.

use super::edge::{self, Corner, Edge, EdgeSide};
use super::nut::{Nut, TSlot};
use super::panel::{Panel, PanelKind};

/// Whether the box's sizes are those of its inside or of its outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Measured {
    Inside,
    Outside,
}

/// The top of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lid {
    /// A top panel jointed like the others.
    Closed,
    /// No top: the sides end straight.
    Open,
    /// The sides end straight, and a loose lid sits on them: a flat panel the size of the box, with a
    /// plug glued under it that fits inside the box and holds it in place.
    SetOn,
    /// The sides end straight, and a shallow box turned over fits over their top.
    SlipOn,
}

/// A box to make, in the job's unit.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxSpec {
    /// Width (X), depth (Y) and height (Z).
    pub size: [f64; 3],
    pub measured: Measured,
    pub lid: Lid,
    /// The board's thickness: how deep the fingers go.
    pub thickness: f64,
    /// How many fingers and gaps share each edge along the width, the depth and the height: odd, at
    /// least three (another number is taken as the next one that is).
    pub fingers: [usize; 3],
    /// The play left between a finger and its gap, so the panels go together.
    pub play: f64,
    /// The play left on each side between a lid and the box: a set-on lid's plug and the inside of
    /// the box, or a slip-on lid's inside and the outside of the box.
    pub lid_play: f64,
    /// How tall a slip-on lid is, outside.
    pub lid_height: f64,
    /// How many dividers stand inside: from the front to the back, and from side to side.
    pub dividers: [usize; 2],
    /// The cutter's diameter: inside corners are cleared for it, and no gap is narrower than it.
    pub cutter: f64,
    /// A hand hole through the left and right panels, near their top: its width and height.
    pub handles: Option<[f64; 2]>,
    /// The diameter of a screw hole in the middle of every finger, through it into the end of the
    /// panel it meets; none without.
    pub screws: Option<f64>,
    /// With screw holes, a bolt and its nut in each instead of a wood screw: the nut held in a T-shaped
    /// slot in the panel the bolt goes into.
    pub nuts: Option<Nut>,
}

/// Why a box can't be made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoxProblem {
    /// A size or the thickness is zero, less, or not a number.
    NotASize,
    /// The box is no bigger than two thicknesses of board on one side.
    TooSmall,
    /// The gaps between fingers would be narrower than the cutter: the narrowest gap.
    GapsTooNarrow(f64),
    /// The slots that hold the dividers would be narrower than the cutter: how wide they are.
    SlotsTooNarrow(f64),
    /// The hand holes don't fit in the left and right panels, or aren't taller than the cutter.
    HandlesDontFit,
    /// The hand holes would cross the slots of the dividers going from side to side.
    HandlesOverSlots,
    /// The bolts are too short to reach past the finger to their nut: how long they must be at least.
    BoltsTooShort(f64),
    /// The bolts are so long their slots would go past the middle of a panel.
    BoltsTooLong,
    /// The bolts' channel or the nuts' pocket would be narrower than the cutter: the narrower of them.
    NutSlotsTooNarrow(f64),
    /// The nuts are wider than two fingers: their pockets would meet.
    NutsTooWide,
    /// The screw holes are as wide as the board or the narrowest finger, or wider: the widest that fits.
    ScrewsTooBig(f64),
}

impl BoxSpec {
    /// The outside sizes: width, depth, height.
    pub fn outside(&self) -> [f64; 3] {
        let [w, d, h] = self.size;
        let t = self.thickness;
        match self.measured {
            Measured::Outside => [w, d, h],
            // A set-on lid sits on top: the height is that of the box under it.
            Measured::Inside => [w + 2.0 * t, d + 2.0 * t, h + if self.lid == Lid::Closed { 2.0 * t } else { t }],
        }
    }

    /// The panels of the box, each from its own origin, or why it can't be made.
    pub fn panels(&self) -> Result<Vec<Panel>, BoxProblem> {
        let sane = |v: f64| v.is_finite() && v > 0.0;
        if !self.size.iter().all(|v| sane(*v)) || !sane(self.thickness) || self.screws.is_some_and(|d| !sane(d)) {
            return Err(BoxProblem::NotASize);
        }
        let at_least_none = |v: f64| v.is_finite() && v >= 0.0;
        if ![self.play, self.lid_play, self.lid_height, self.cutter].into_iter().all(at_least_none) {
            return Err(BoxProblem::NotASize);
        }
        let [w, d, h] = self.outside();
        let t = self.thickness;
        if [w, d, h].iter().any(|v| *v <= 2.0 * t) {
            return Err(BoxProblem::TooSmall);
        }
        // One count of fingers for each direction, shared by the two panels along each edge.
        let [x, y, z] = [0, 1, 2].map(|k| Edge::counted([w, d, h][k], t, self.fingers[k]));
        let narrowest = [x, y, z].iter().map(|e| e.gap(self.play)).fold(f64::MAX, f64::min);
        if narrowest < self.cutter {
            return Err(BoxProblem::GapsTooNarrow(narrowest));
        }
        if let Some(d) = self.screws {
            let room = [x, y, z].iter().map(|e| e.finger(self.play)).fold(t, f64::min);
            if d >= room {
                return Err(BoxProblem::ScrewsTooBig(room));
            }
        }
        if let Some(slot) = self.nut_slot() {
            let nut = self.nuts.unwrap_or(Nut { width: 0.0, thickness: 0.0, length: 0.0 });
            if ![nut.width, nut.thickness, nut.length].into_iter().all(sane) {
                return Err(BoxProblem::NotASize);
            }
            if slot.pocket[0] <= 0.0 {
                return Err(BoxProblem::BoltsTooShort(nut.length - slot.pocket[0]));
            }
            if slot.reach + t >= ([w, d, h].into_iter().fold(f64::MAX, f64::min) - 2.0 * t) / 2.0 {
                return Err(BoxProblem::BoltsTooLong);
            }
            let narrowest = (2.0 * slot.channel).min(slot.pocket[1] - slot.pocket[0]);
            if narrowest < self.cutter {
                return Err(BoxProblem::NutSlotsTooNarrow(narrowest));
            }
            if [x, y, z].iter().any(|e| slot.nut >= e.step()) {
                return Err(BoxProblem::NutsTooWide);
            }
        }
        let closed = self.lid == Lid::Closed;
        let top = |e: Edge| if closed { e } else { Edge::plain(e.length(), t) };
        // Front and back keep the ends of their edges (they own the corners), the bottom and top
        // keep the ends of the edges they share with the left and right.
        let (fx, fz, by) = (x.side(EdgeSide::Keeps), z.side(EdgeSide::Keeps), y.side(EdgeSide::Keeps));
        let (bx, lz, ly) = (x.side(EdgeSide::Gives), z.side(EdgeSide::Gives), y.side(EdgeSide::Gives));
        let mut panels = vec![Panel::traced(PanelKind::Bottom, [bx, by, bx, by], self)];
        if closed {
            panels.push(Panel::traced(PanelKind::Top, [bx, by, bx, by], self));
        }
        for kind in [PanelKind::Front, PanelKind::Back] {
            panels.push(Panel::traced(kind, [fx, fz, top(fx), fz], self));
        }
        for kind in [PanelKind::Left, PanelKind::Right] {
            panels.push(Panel::traced(kind, [ly, lz, top(ly), lz], self));
        }
        if self.dividers.iter().any(|n| *n > 0) {
            super::dividers::add(self, [w, d, h], &mut panels)?;
        }
        if let Some(size) = self.handles {
            if !size.iter().all(|v| sane(*v)) {
                return Err(BoxProblem::NotASize);
            }
            super::handles::add(self, size, [w, d, h], &mut panels)?;
        }
        match self.lid {
            Lid::SetOn => panels.extend(self.set_on_lid([w, d])?),
            Lid::SlipOn => panels.extend(self.slip_on_lid([w, d])?),
            Lid::Closed | Lid::Open => {}
        }
        Ok(panels)
    }

    /// A set-on lid for a box `outside` wide and deep: the lid, and the plug under it.
    fn set_on_lid(&self, outside: [f64; 2]) -> Result<[Panel; 2], BoxProblem> {
        let t = self.thickness;
        let plug = outside.map(|v| v - 2.0 * t - 2.0 * self.lid_play);
        if plug.iter().any(|v| *v <= 0.0) {
            return Err(BoxProblem::TooSmall);
        }
        let plain = |[w, d]: [f64; 2]| [Edge::plain(w, t), Edge::plain(d, t), Edge::plain(w, t), Edge::plain(d, t)];
        Ok([Panel::traced(PanelKind::Lid, plain(outside), self), Panel::traced(PanelKind::LidPlug, plain(plug), self)])
    }

    /// A slip-on lid for a box `outside` wide and deep: an open box as tall as the lid, whose inside is
    /// the box's outside with the lid's play all round, its bottom the lid's top.
    fn slip_on_lid(&self, outside: [f64; 2]) -> Result<Vec<Panel>, BoxProblem> {
        let t = self.thickness;
        let room = 2.0 * (t + self.lid_play);
        // Fingers on its short sides as near as can be as wide as those on the box's.
        let step = (self.outside()[2] - 2.0 * t) / edge::odd(self.fingers[2]) as f64;
        let lid = BoxSpec {
            size: [outside[0] + room, outside[1] + room, self.lid_height],
            measured: Measured::Outside,
            lid: Lid::Open,
            dividers: [0, 0],
            handles: None,
            fingers: [self.fingers[0], self.fingers[1], BoxSpec::fingers_near(self.lid_height, t, step)],
            ..*self
        };
        Ok(lid.panels()?.into_iter().map(Panel::of_lid).collect())
    }

    /// How many fingers an edge `length` long between boards `t` thick takes to have them as near
    /// `width` wide as can be.
    pub fn fingers_near(length: f64, t: f64, width: f64) -> usize {
        if width.is_nan() || width <= 0.0 {
            return 3;
        }
        edge::odd(((length - 2.0 * t) / width).round().max(1.0) as usize)
    }

    /// The finger counts, along the width, the depth and the height, that make fingers as near
    /// `width` wide as can be.
    pub fn fingers_for(&self, width: f64) -> [usize; 3] {
        self.outside().map(|l| BoxSpec::fingers_near(l, self.thickness, width))
    }

    /// The T-shaped slot each nut goes in, when there are bolts and nuts.
    pub(super) fn nut_slot(&self) -> Option<TSlot> {
        let (bolt, nut) = (self.screws?, self.nuts?);
        Some(TSlot::new(&nut, bolt, self.thickness, self.play.max(0.0)))
    }

    /// How wide the fingers up the height are, before play.
    pub(super) fn finger_up(&self) -> f64 {
        Edge::counted(self.outside()[2], self.thickness, self.fingers[2]).step()
    }

    /// Whether a panel's corner is kept: when both edges meeting there keep their ends.
    pub(super) fn corner(before: &Edge, after: &Edge) -> Corner {
        if before.keeps_ends() && after.keeps_ends() {
            Corner::Kept
        } else {
            Corner::Cut
        }
    }
}
