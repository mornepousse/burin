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
    /// The back and the sides go up past the front, with a groove near their top on their inside face;
    /// a flat lid slides in the grooves, over the front.
    Sliding,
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
    /// Through tenons instead of fingers between the walls and the bottom (and the top): the walls'
    /// tenons go through mortises in them, and they reach this far past the walls all round.
    pub tenons: Option<f64>,
    /// Mitred walls instead of fingers: their upright edges cut at 45° with a V-bit, the bottom in a
    /// groove. Fingers, screws, nuts, tenons and dividers are then left out.
    pub mitred: bool,
    /// Every inside corner cleared by a dog-bone for the cutter; without, left sharp, for a laser or a corner
    /// squared by hand. A box saved before the choice was there has them.
    #[serde(default = "cleared_corners")]
    pub reliefs: bool,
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
    /// The grooves a sliding lid or a mitred box's bottom runs in would be narrower than the cutter:
    /// how wide they are.
    GroovesTooNarrow(f64),
    /// A mitred box is open, or has a set-on lid: its walls can't hold a closed top, a slip-on lid or a
    /// sliding one.
    MitredLid,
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
            Measured::Inside => {
                let over = match self.lid {
                    Lid::Closed => 2.0 * t,
                    // The bottom, the sliding lid with its play, and the wood above its groove.
                    Lid::Sliding => 3.0 * t + self.play,
                    // The bottom in its groove, a board's thickness of wood under it.
                    Lid::Open | Lid::SetOn if self.mitred => 2.0 * t,
                    Lid::Open | Lid::SetOn | Lid::SlipOn => t,
                };
                [w + 2.0 * t, d + 2.0 * t, h + over]
            }
        }
    }

    /// The panels of the box, each from its own origin, or why it can't be made.
    pub fn panels(&self) -> Result<Vec<Panel>, BoxProblem> {
        let outside = self.checked_outside()?;
        if self.mitred {
            return self.mitred_panels(outside);
        }
        // One count of fingers for each direction, shared by the two panels along each edge.
        let edges = [0, 1, 2].map(|k| Edge::counted(outside[k], self.thickness, self.fingers[k]));
        self.check_fingers(edges, outside)?;
        self.jointed_panels(outside, edges)
    }

    /// The outside sizes, once the typed values are known to be sizes and the box is bigger than its boards.
    fn checked_outside(&self) -> Result<[f64; 3], BoxProblem> {
        if !self.size.iter().all(|v| sane(*v)) || !sane(self.thickness) || self.screws.is_some_and(|d| !sane(d)) {
            return Err(BoxProblem::NotASize);
        }
        let at_least_none = |v: f64| v.is_finite() && v >= 0.0;
        if ![self.play, self.lid_play, self.lid_height, self.cutter].into_iter().all(at_least_none) {
            return Err(BoxProblem::NotASize);
        }
        let outside = self.outside();
        if outside.iter().any(|v| *v <= 2.0 * self.thickness) {
            return Err(BoxProblem::TooSmall);
        }
        Ok(outside)
    }

    /// The panels of a box whose sides meet in mitres, with its handles and its set-on lid.
    fn mitred_panels(&self, [w, d, h]: [f64; 3]) -> Result<Vec<Panel>, BoxProblem> {
        let mut panels = super::mitred::panels(self, [w, d, h])?;
        self.add_handles([w, d, h], &mut panels)?;
        if self.lid == Lid::SetOn {
            panels.extend(self.set_on_lid([w, d])?);
        }
        Ok(panels)
    }

    /// Adds the handles' cut-outs, if the box has handles and their sizes are sizes.
    fn add_handles(&self, outside: [f64; 3], panels: &mut [Panel]) -> Result<(), BoxProblem> {
        if let Some(size) = self.handles {
            if !size.iter().all(|v| sane(*v)) {
                return Err(BoxProblem::NotASize);
            }
            super::handles::add(self, size, outside, panels)?;
        }
        Ok(())
    }

    /// Whether the fingers (and the screws and nuts that go with them) fit the cutter and each other.
    fn check_fingers(&self, edges: [Edge; 3], [w, d, h]: [f64; 3]) -> Result<(), BoxProblem> {
        let t = self.thickness;
        let narrowest = edges.iter().map(|e| e.gap(self.play)).fold(f64::MAX, f64::min);
        if narrowest < self.cutter {
            return Err(BoxProblem::GapsTooNarrow(narrowest));
        }
        if let Some(d) = self.screws {
            let room = edges.iter().map(|e| e.finger(self.play)).fold(t, f64::min);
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
            if edges.iter().any(|e| slot.nut >= e.step()) {
                return Err(BoxProblem::NutsTooWide);
            }
        }
        Ok(())
    }

    /// The panels of a box with fingers (or tenons) at its corners: plates, walls, dividers, handles and lid.
    fn jointed_panels(&self, [w, d, h]: [f64; 3], edges: [Edge; 3]) -> Result<Vec<Panel>, BoxProblem> {
        if self.tenons.is_some_and(|o| !sane(o)) {
            return Err(BoxProblem::NotASize);
        }
        let mut panels = self.plates_and_walls([w, d, h], edges)?;
        if self.dividers.iter().any(|n| *n > 0) {
            super::dividers::add(self, [w, d, h], &mut panels)?;
        }
        self.add_handles([w, d, h], &mut panels)?;
        // The plates reaching past the walls were drawn in the box's frame: from their own corner now.
        if let Some(over) = self.tenons {
            for plate in panels.iter_mut().filter(|p| matches!(p.kind(), PanelKind::Bottom | PanelKind::Top)) {
                plate.translate([over, over]);
            }
        }
        match self.lid {
            Lid::SetOn => panels.extend(self.set_on_lid([w, d])?),
            Lid::SlipOn => panels.extend(self.slip_on_lid([w, d])?),
            Lid::Sliding => self.slide_in([w, d, h], &mut panels),
            Lid::Closed | Lid::Open => {}
        }
        Ok(panels)
    }

    /// The bottom (and top, when closed) and the four walls, drawn in the box's frame.
    fn plates_and_walls(&self, [w, d, h]: [f64; 3], [x, y, z]: [Edge; 3]) -> Result<Vec<Panel>, BoxProblem> {
        let t = self.thickness;
        let closed = self.lid == Lid::Closed;
        // With tenons, the walls' edges along the bottom and the top leave the corners to the plates.
        let tenon = |e: Edge| e.side(EdgeSide::Gives).as_tenons();
        let (low_x, low_y) = if self.tenons.is_some() { (tenon(x), tenon(y)) } else { (x.side(EdgeSide::Keeps), y.side(EdgeSide::Gives)) };
        let top = |e: Edge| if closed { e } else { Edge::plain(e.length(), t) };
        // Front and back keep the ends of their edges (they own the corners), the bottom and top
        // keep the ends of the edges they share with the left and right.
        let (fz, by) = (z.side(EdgeSide::Keeps), y.side(EdgeSide::Keeps));
        let (bx, lz) = (x.side(EdgeSide::Gives), z.side(EdgeSide::Gives));
        let plates = if closed { vec![PanelKind::Bottom, PanelKind::Top] } else { vec![PanelKind::Bottom] };
        let mut panels = Vec::new();
        for kind in plates {
            panels.push(match self.tenons {
                Some(over) => super::tenons::plate(kind, [w, d], [&low_x, &low_y], over, self)?,
                None => Panel::traced(kind, [bx, by, bx, by], self),
            });
        }
        if self.lid == Lid::Sliding {
            panels.extend(self.sliding_walls([w, d, h], [low_x, fz, low_y, lz])?);
        } else {
            for kind in [PanelKind::Front, PanelKind::Back] {
                panels.push(Panel::traced(kind, [low_x, fz, top(low_x), fz], self));
            }
            for kind in [PanelKind::Left, PanelKind::Right] {
                panels.push(Panel::traced(kind, [low_y, lz, top(low_y), lz], self));
            }
        }
        Ok(panels)
    }

    /// Where a sliding lid's groove runs, from its bottom to its top: a board's thickness of wood above
    /// it, as wide as the lid with its play.
    pub(super) fn groove(&self, h: f64) -> [f64; 2] {
        let t = self.thickness;
        [h - 2.0 * t - self.play, h - t]
    }

    /// The front, back, left and right of a box `outside` with a sliding lid: the front as high as the
    /// bottom of the groove, so the lid slides over it, the others full height, the sides going on
    /// straight past the front's top. `edges` are the front's along the width and up the height, and
    /// the sides' along the depth and up the height.
    fn sliding_walls(&self, [w, d, h]: [f64; 3], [fx, fz, ly, lz]: [Edge; 4]) -> Result<[Panel; 4], BoxProblem> {
        let t = self.thickness;
        let [low, _] = self.groove(h);
        if low <= 3.0 * t {
            return Err(BoxProblem::TooSmall);
        }
        if t + self.play < self.cutter {
            return Err(BoxProblem::GroovesTooNarrow(t + self.play));
        }
        let up_front = Edge::counted(low, t, BoxSpec::fingers_near(low, t, fz.step()));
        let (front, side) = (up_front.side(EdgeSide::Keeps), up_front.side(EdgeSide::Gives).extended(h - low, 0.0));
        let (w_top, d_top) = (Edge::plain(w, t), Edge::plain(d, t));
        // A side's back is its right edge, going up; its front its left, coming down from the top.
        Ok([
            Panel::traced(PanelKind::Front, [fx, front, w_top, front], self),
            Panel::traced(PanelKind::Back, [fx, fz, w_top, fz], self),
            Panel::traced(PanelKind::Left, [ly, lz, d_top, side], self),
            Panel::traced(PanelKind::Right, [ly, lz, d_top, side], self),
        ])
    }

    /// Cuts the grooves a sliding lid runs in, on the inside of the back and the sides of a box
    /// `outside`, and adds the lid. The right side is drawn from its inside, as the others are, so
    /// every groove is on the face up when cut.
    fn slide_in(&self, [w, d, h]: [f64; 3], panels: &mut Vec<Panel>) {
        let t = self.thickness;
        let [low, high] = self.groove(h);
        // Past the open front, so the cutter clears it whole.
        let past = self.cutter.max(t);
        for panel in panels.iter_mut() {
            match panel.kind() {
                PanelKind::Left | PanelKind::Right => panel.add_groove([[-past, low], [d - t / 2.0, high]]),
                PanelKind::Back => panel.add_groove([[t / 2.0, low], [w - t / 2.0, high]]),
                _ => {}
            }
        }
        for panel in panels.iter_mut().filter(|p| p.kind() == PanelKind::Right) {
            panel.mirror();
        }
        // Into the grooves on both sides and at the back, out to the front's face.
        let size = [w - t - self.play, d - t / 2.0 - self.play / 2.0];
        let plain = [Edge::plain(size[0], t), Edge::plain(size[1], t), Edge::plain(size[0], t), Edge::plain(size[1], t)];
        panels.push(Panel::traced(PanelKind::SlidingLid, plain, self));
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
            tenons: None,
            mitred: false,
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
        if before.keeps_end() && after.keeps_start() {
            Corner::Kept
        } else {
            Corner::Cut
        }
    }
}

/// What a box saved without the choice of its corners takes: cleared by dog-bones, as boxes were then.
fn cleared_corners() -> bool {
    true
}

/// Whether a typed value is a size: a finite number above zero.
fn sane(v: f64) -> bool {
    v.is_finite() && v > 0.0
}
