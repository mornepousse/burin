//! What the Make tab keeps while Burin is open: the family open, the model chosen, the values set
//! for each model, the board, cutter and play, and the pieces they make.

use super::assembly_form::AssemblyForm;
use super::preview;
use super::types::Made;
use crate::cam::toolpath::OpKind;
use crate::geom::Path;
use crate::makers::{self, within, Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Values, BOARD_MM, CUTTER_MM, PLAY_MM};
use crate::project::{Doc, Units};
use std::collections::{BTreeMap, HashMap};

/// The play left in joints to start with, in mm: what a router usually needs for a snug fit.
const FIRST_PLAY_MM: f64 = 0.1;

/// The Make tab's state. Lengths are kept in mm, as the models count; the tab shows them in the
/// job's unit.
pub(in crate::ui) struct MakersState {
    /// The family whose models are shown.
    family: Family,
    /// The key of the model chosen, if any: always one of the family open.
    chosen: Option<&'static str>,
    /// The family's list shows only the chosen model's row, so its settings come right under it.
    folded: bool,
    /// The values set for each model chosen so far, kept while Burin is open.
    values: BTreeMap<&'static str, Values>,
    /// The board's thickness, when set here; else the job's.
    thickness: Option<f64>,
    /// The cutter's diameter, when set here; else that of a new profile's tool.
    cutter: Option<f64>,
    /// The play left in joints.
    play: f64,
    /// Every inside corner cleared by a dog-bone for the cutter, for every model; else left sharp.
    reliefs: bool,
    /// How the pieces of a model jointed with fingers are put together: screws, bolts, finger width, handles.
    assembly: AssemblyForm,
    /// Write each piece's name on it.
    labels: bool,
    /// Each model's pieces at their start, packed square: its row's picture, worked out once.
    thumbnails: HashMap<&'static str, Vec<Path>>,
    /// The chosen model's pieces, and what they were made from.
    made: Option<Made>,
}

impl Default for MakersState {
    fn default() -> Self {
        MakersState {
            family: Family::Boxes,
            chosen: None,
            folded: false,
            values: BTreeMap::new(),
            thickness: None,
            cutter: None,
            play: FIRST_PLAY_MM,
            reliefs: true,
            assembly: AssemblyForm::default(),
            labels: true,
            thumbnails: HashMap::new(),
            made: None,
        }
    }
}

impl MakersState {
    pub(in crate::ui) fn family(&self) -> Family {
        self.family
    }

    /// Shows the models of `family`; a model chosen in another family is let go, so its settings don't stay under
    /// a list it is not in.
    pub(in crate::ui) fn open_family(&mut self, family: Family) {
        self.family = family;
        if self.chosen().is_some_and(|m| m.family != family) {
            self.chosen = None;
            self.folded = false;
        }
    }

    /// The model chosen, if any.
    pub(in crate::ui) fn chosen(&self) -> Option<&'static Maker> {
        self.chosen.and_then(makers::find)
    }

    /// Chooses a model: its values as they were left, or at their start the first time, when the Assembly also takes
    /// what the model starts with. The list folds to its row.
    pub(in crate::ui) fn choose(&mut self, maker: &'static Maker) {
        self.chosen = Some(maker.key);
        self.folded = true;
        if self.values.contains_key(maker.key) {
            return;
        }
        self.values.insert(maker.key, Values::starting(maker.settings));
        // The first time, the Assembly takes what the model starts with, when it is not glued.
        if maker.assembly != Assembly::glued() {
            self.assembly.begin_with(&maker.assembly);
        }
    }

    /// Whether the list shows only the chosen model.
    pub(super) fn folded(&self) -> bool {
        self.folded && self.chosen.is_some()
    }

    /// Shows every model of the family again, the chosen one still chosen.
    pub(super) fn unfold(&mut self) {
        self.folded = false;
    }

    /// The chosen model's values, to change.
    pub(super) fn values_mut(&mut self) -> Option<&mut Values> {
        self.values.get_mut(self.chosen?)
    }

    /// The board, the cutter, the play and the assembly, in mm: those set here, else the job's thickness and the
    /// tool a new profile would take.
    pub(super) fn common(&self, doc: &Doc) -> Common {
        let to_mm = mm_per_unit(doc);
        let thickness = self.thickness.unwrap_or_else(|| doc.job.thickness() * to_mm);
        let cutter = self.cutter.unwrap_or_else(|| doc.toolpaths.new_op(OpKind::Profile, &doc.tools, &doc.job).tool.in_units(true).dia);
        Common::new(thickness, cutter, self.play).with_assembly(self.assembly())
    }

    /// How the pieces are put together: glued for a model not jointed with fingers, whatever was chosen for another.
    /// The corners are cleared or left sharp for every model.
    fn assembly(&self) -> Assembly {
        let put_together = match self.chosen() {
            Some(maker) if maker.joints.has_fingers() => self.assembly.assembly(),
            _ => Assembly::glued(),
        };
        put_together.with_reliefs(self.reliefs)
    }

    /// The box that clears the inside corners with dog-bones, to change.
    pub(super) fn reliefs_mut(&mut self) -> &mut bool {
        &mut self.reliefs
    }

    /// The Assembly block, when the model chosen is jointed with fingers.
    pub(super) fn show_assembly(&mut self, ui: &mut egui::Ui, doc: &Doc) {
        let Some(maker) = self.chosen().filter(|m| m.joints != Joints::None) else { return };
        let common = self.common(doc);
        let to_mm = mm_per_unit(doc);
        let sheet = doc.job.width().max(doc.job.height()) * to_mm;
        self.assembly.show(ui, maker, to_mm, doc.job.unit(), [common.thickness(), common.cutter(), sheet], self.reliefs);
    }

    /// The board's thickness, in mm, brought within the boards a model takes.
    pub(in crate::ui) fn set_thickness(&mut self, mm: f64) {
        self.thickness = Some(within(mm, BOARD_MM));
    }

    /// The cutter's diameter, in mm, brought within the cutters a model takes.
    pub(in crate::ui) fn set_cutter(&mut self, mm: f64) {
        self.cutter = Some(within(mm, CUTTER_MM));
    }

    /// The play of the joints, in mm, brought within what a joint takes.
    pub(in crate::ui) fn set_play(&mut self, mm: f64) {
        self.play = within(mm, PLAY_MM);
    }

    /// Whether each piece gets its name written on it, to change.
    pub(super) fn labels_mut(&mut self) -> &mut bool {
        &mut self.labels
    }

    pub(super) fn labels(&self) -> bool {
        self.labels
    }

    /// The chosen model's pieces, or why it can't make them: worked out again only when the model,
    /// its values or the board, cutter and play have changed since.
    pub(super) fn pieces(&mut self, doc: &Doc) -> Option<&Result<Vec<Piece>, MakerProblem>> {
        let maker = self.chosen()?;
        let values = self.values.get(maker.key)?;
        let common = self.common(doc);
        let same = self.made.as_ref().is_some_and(|m| m.key == maker.key && m.values == *values && m.common == common);
        if !same {
            let pieces = maker.pieces(values, &common);
            let lines = pieces.as_ref().map_or_else(|_| Vec::new(), |p| preview::drawn(p, preview::PREVIEW_ASPECT));
            self.made = Some(Made { key: maker.key, values: values.clone(), common, pieces, lines });
        }
        self.made.as_ref().map(|m| &m.pieces)
    }

    /// The pieces last worked out, drawn as lines.
    pub(super) fn lines(&self) -> &[Path] {
        self.made.as_ref().map_or(&[], |m| &m.lines)
    }

    /// The model's pieces at their start, packed square, for its row: worked out the first time.
    pub(super) fn thumbnail(&mut self, maker: &'static Maker, doc: &Doc) -> &[Path] {
        // As the model starts, whatever was chosen for the model open.
        let common = self.common(doc).with_assembly(maker.assembly);
        self.thumbnails.entry(maker.key).or_insert_with(|| {
            let pieces = (maker.build)(&Values::starting(maker.settings), &common).unwrap_or_default();
            preview::drawn(&pieces, preview::PICTURE_ASPECT)
        })
    }
}

/// Test helpers: set a value as typed, count the holes the preview shows.
#[cfg(test)]
impl MakersState {
    /// Sets the chosen model's value of `key`, in mm for a length.
    pub(in crate::ui) fn set_value(&mut self, key: &str, v: f64) {
        let Some(maker) = self.chosen() else { return };
        let Some(setting) = maker.settings.iter().find(|s| s.key() == key) else { return };
        if let Some(values) = self.values_mut() {
            values.set(setting, v);
        }
    }

    /// The names of the pieces last worked out, and how long and how tall each is, in mm.
    pub(in crate::ui) fn preview_pieces(&self) -> Vec<(&'static str, [f64; 2])> {
        let Some(Made { pieces: Ok(pieces), .. }) = &self.made else { return Vec::new() };
        pieces.iter().map(|p| (p.name(), p.size())).collect()
    }

    /// The length pieces are split at when the box is ticked, in mm.
    pub(in crate::ui) fn split_length_mm(&self) -> f64 {
        self.assembly.split_length_mm()
    }

    /// The chosen model's value of `key`, in mm for a length.
    pub(in crate::ui) fn value(&self, key: &str) -> f64 {
        self.chosen.and_then(|k| self.values.get(k)).map_or(f64::NAN, |values| values.get(key))
    }

    /// The points of the outlines of the pieces last worked out.
    pub(in crate::ui) fn preview_points(&self) -> usize {
        let Some(Made { pieces: Ok(pieces), .. }) = &self.made else { return 0 };
        pieces.iter().map(|p| p.outline().len()).sum()
    }

    /// The holes, drilled or cut, in the pieces last worked out.
    pub(in crate::ui) fn preview_holes(&self) -> usize {
        let Some(Made { pieces: Ok(pieces), .. }) = &self.made else { return 0 };
        pieces.iter().map(|p| (p.drills().len() + p.cuts().len()) * p.count()).sum()
    }
}

/// How many mm one of the job's units is.
pub(super) fn mm_per_unit(doc: &Doc) -> f64 {
    if doc.job.units == Units::Mm {
        1.0
    } else {
        crate::formula::MM_PER_INCH
    }
}
