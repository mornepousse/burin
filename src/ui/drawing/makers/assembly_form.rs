//! The Assembly block of the Make tab: screw holes, bolts and nuts, the width of the fingers, the dog-bones in
//! the inside corners and the handles, for every model jointed with fingers. What is chosen is kept in mm,
//! whatever model is open, like the board and the cutter.

use crate::boxes::Nut;
use crate::i18n::tr;
use crate::makers::{Assembly, Handle, Maker, FIRST_BOLT_LENGTH_MM, FIRST_HAND_HOLE_MM, FIRST_NOTCH_MM, FIRST_SCREW_MM};
use crate::ui::drawing::box_maker::BOLTS_MM;
use crate::ui::theme::MUTED;
use egui::{RichText, Ui};

/// The width of a number box, in points.
const BOX_WIDTH: f32 = 56.0;
/// The finger width to start with, in boards.
const FINGER_BOARDS: f64 = 3.0;
/// The length to split pieces at when the sheet's size is not known, in mm.
const FIRST_SPLIT_MM: f64 = 600.0;

/// The handle styles, in the order of their pills.
const NO_HANDLE: usize = 0;
const HAND_HOLE: usize = 1;
const RAISED: usize = 2;
const NOTCH: usize = 3;

/// What is chosen for the Assembly, in mm.
pub(super) struct AssemblyForm {
    screws: bool,
    screw: f64,
    /// The place in [`BOLTS_MM`] of the bolts chosen, or wood screws.
    bolt: Option<usize>,
    bolt_length: f64,
    fingers: bool,
    finger: f64,
    handle: usize,
    hand_hole: [f64; 2],
    notch: [f64; 2],
    stackable: bool,
    split: bool,
    /// The length pieces are split at, in mm; none yet until the box is first ticked.
    split_length: f64,
    /// Every inside corner cleared by a dog-bone for the cutter; else left sharp.
    reliefs: bool,
}

impl Default for AssemblyForm {
    /// Glued: no screws, the models' own fingers, the corners cleared, no handle, with the sizes to start with when
    /// they are asked for.
    fn default() -> Self {
        AssemblyForm {
            screws: false,
            screw: FIRST_SCREW_MM,
            bolt: None,
            bolt_length: FIRST_BOLT_LENGTH_MM,
            fingers: false,
            finger: 0.0,
            handle: NO_HANDLE,
            hand_hole: FIRST_HAND_HOLE_MM,
            notch: FIRST_NOTCH_MM,
            stackable: false,
            split: false,
            split_length: 0.0,
            reliefs: true,
        }
    }
}

impl AssemblyForm {
    /// What is chosen, as the models take it.
    pub(super) fn assembly(&self) -> Assembly {
        let mut assembly = Assembly::glued();
        if self.screws {
            assembly = assembly.with_screws(self.screw);
        }
        if let Some((_, _, width, thickness)) = self.bolt.and_then(|k| BOLTS_MM.get(k)) {
            assembly = assembly.with_bolts(Nut { width: *width, thickness: *thickness, length: self.bolt_length });
        }
        if self.fingers {
            assembly = assembly.with_finger_width(self.finger);
        }
        let [width, height] = self.hand_hole;
        let handle = match self.handle {
            HAND_HOLE => Handle::HandHole { width, height },
            RAISED => Handle::Raised { width, height },
            NOTCH => Handle::Notch { width: self.notch[0], depth: self.notch[1] },
            _ => Handle::None,
        };
        if self.stackable {
            assembly = assembly.with_stackable(true);
        }
        if self.split {
            assembly = assembly.with_split_longer_than(self.split_length);
        }
        assembly.with_handle(handle).with_reliefs(self.reliefs)
    }

    /// Starts from what a model is first made with: its stacking and its handle, with their sizes; the rest stays
    /// as chosen.
    pub(super) fn begin_with(&mut self, start: &Assembly) {
        self.stackable |= start.stackable();
        match start.handle() {
            Handle::None => {}
            Handle::HandHole { width, height } => (self.handle, self.hand_hole) = (HAND_HOLE, [width, height]),
            Handle::Raised { width, height } => (self.handle, self.hand_hole) = (RAISED, [width, height]),
            Handle::Notch { width, depth } => (self.handle, self.notch) = (NOTCH, [width, depth]),
        }
    }

    /// The block, for a model jointed in this way: `to_mm` mm to a unit of the job, `thickness` the board's in mm,
    /// `cutter` the cutter's, and `sheet` the longer side of the job's sheet in mm.
    pub(super) fn show(&mut self, ui: &mut Ui, maker: &Maker, to_mm: f64, unit: &str, [thickness, cutter, sheet]: [f64; 3]) {
        crate::ui::small_caps(ui, tr("Assembly"));
        self.screw_rows(ui, to_mm, unit, cutter);
        self.finger_row(ui, to_mm, unit, thickness);
        self.reliefs_row(ui);
        if maker.stackable {
            self.stackable_row(ui);
        }
        self.split_row(ui, to_mm, unit, sheet);
        if maker.joints.has_handles() {
            self.handle_rows(ui, to_mm, unit);
        }
    }

    /// The dog-bones in the inside corners, or sharp corners.
    fn reliefs_row(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.reliefs, tr("Corner reliefs (dog-bones)")).on_hover_text(tr(
            "A round cutter can't cut a square inside corner: a dog-bone goes past it, so the finger that goes in fits to the end. Untick for a laser, or to square the corners by hand.",
        ));
    }

    /// Feet under the walls and recesses in their tops, so an identical model sits on this one.
    fn stackable_row(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.stackable, tr("Stackable")).on_hover_text(tr(
            "Feet under the walls and matching recesses in their tops: an identical model put on this one sits in them and can't slide.",
        ));
    }

    /// Pieces longer than a length cut across into parts joined by dovetails.
    fn split_row(&mut self, ui: &mut Ui, to_mm: f64, unit: &str, sheet: f64) {
        let was = self.split;
        ui.checkbox(&mut self.split, tr("Split pieces longer than")).on_hover_text(tr(
            "A piece longer than this is cut across its length into parts joined by a row of dovetails, to fit a smaller sheet. The cut goes where the piece is straight.",
        ));
        if self.split && !was && self.split_length <= 0.0 {
            self.split_length = if sheet > 0.0 { sheet } else { FIRST_SPLIT_MM };
        }
        if self.split {
            // On a line of its own: beside the label it would run out of the tab.
            ui.horizontal(|ui| {
                length_box(ui, &mut self.split_length, to_mm);
                ui.label(unit);
            });
        }
    }

    /// Screw holes in the fingers, and how wide; wood screws, or bolts of a metric size and how long.
    fn screw_rows(&mut self, ui: &mut Ui, to_mm: f64, unit: &str, cutter: f64) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.screws, tr("Screw holes"))
                .on_hover_text(tr("A hole in the middle of every finger, through it into the end of the panel it meets."));
            if self.screws {
                ui.label(tr("Diameter"));
                length_box(ui, &mut self.screw, to_mm);
                ui.label(unit);
            }
        });
        if !self.screws {
            return;
        }
        let mut names = vec![tr("Wood screws")];
        names.extend(BOLTS_MM.iter().map(|(name, ..)| *name));
        if let Some(k) = crate::ui::pills(ui, &names, self.bolt.map_or(0, |b| b + 1)) {
            self.bolt = k.checked_sub(1);
            // Wood screws start again at the first size; bolts take the hole of their size.
            self.screw = self.bolt.and_then(|b| BOLTS_MM.get(b)).map_or(FIRST_SCREW_MM, |(_, hole, ..)| *hole);
        }
        if self.bolt.is_some() {
            ui.horizontal(|ui| {
                ui.label(tr("Bolt length"))
                    .on_hover_text(tr("Under its head. Its nut sits in a T-shaped slot cut into the panel it goes into."));
                length_box(ui, &mut self.bolt_length, to_mm);
                ui.label(unit);
            });
        }
        if self.screw <= cutter {
            let note = tr("Narrower than the cutter: they go on a layer of their own, to drill.");
            ui.label(RichText::new(note).size(11.5).color(MUTED()));
        }
    }

    /// The width the fingers are wanted, instead of each model's own count.
    fn finger_row(&mut self, ui: &mut Ui, to_mm: f64, unit: &str, thickness: f64) {
        ui.horizontal(|ui| {
            let was = self.fingers;
            ui.checkbox(&mut self.fingers, tr("Finger width")).on_hover_text(tr(
                "Fingers about this wide, as near as the edges let them be. The counts of fingers in the settings are not used then.",
            ));
            if self.fingers && !was && self.finger <= 0.0 {
                self.finger = FINGER_BOARDS * thickness;
            }
            if self.fingers {
                length_box(ui, &mut self.finger, to_mm);
                ui.label(unit);
            }
        });
    }

    /// The style of the handles on the walls that take them, and its sizes.
    fn handle_rows(&mut self, ui: &mut Ui, to_mm: f64, unit: &str) {
        ui.label(RichText::new(tr("Handles")).strong()).on_hover_text(tr("On the walls of the model that take them."));
        let names = [tr("No handle"), tr("Hand hole"), tr("Raised handle"), tr("Finger notch")];
        if let Some(k) = crate::ui::pills(ui, &names, self.handle) {
            self.handle = k;
        }
        match self.handle {
            HAND_HOLE | RAISED => {
                let tip = if self.handle == HAND_HOLE {
                    tr("A hand hole, rounded at its ends, near the top of the wall.")
                } else {
                    tr("The top of the wall rises in a rounded bump with a hand hole in it; the wall stays full height elsewhere.")
                };
                ui.horizontal(|ui| {
                    ui.label(tr("Width")).on_hover_text(tip);
                    length_box(ui, &mut self.hand_hole[0], to_mm);
                    ui.label(tr("Height"));
                    length_box(ui, &mut self.hand_hole[1], to_mm);
                    ui.label(unit);
                });
            }
            NOTCH => {
                ui.horizontal(|ui| {
                    ui.label(tr("Width")).on_hover_text(tr("A half-round dip in the top of the wall, to pull or lift by."));
                    length_box(ui, &mut self.notch[0], to_mm);
                    ui.label(tr("Depth"));
                    length_box(ui, &mut self.notch[1], to_mm);
                    ui.label(unit);
                });
            }
            _ => {}
        }
        if self.handle != NO_HANDLE && self.reliefs {
            let note = tr("Every inside corner is cleared for the cutter.");
            ui.label(RichText::new(note).size(11.5).color(MUTED()));
        }
    }
}

/// Test helper: what was chosen.
#[cfg(test)]
impl AssemblyForm {
    pub(super) fn split_length_mm(&self) -> f64 {
        self.split_length
    }
}

/// A box for a length kept in mm, shown in the job's unit.
fn length_box(ui: &mut Ui, mm: &mut f64, to_mm: f64) {
    let mut shown = *mm / to_mm;
    if crate::ui::number(ui, &mut shown, BOX_WIDTH) {
        *mm = shown * to_mm;
    }
}
