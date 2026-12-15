//! What's selected, at a glance and to the number: where it is, how big, on which layer, in a small
//! card at the top right of the 2D view, as drawing programs such as Affinity show it. Typing a new
//! value moves or resizes the selection at once. Burin's own.

use super::turnedbox::box_turned;
use crate::i18n::tr;
use crate::project::TurnedBox;
use crate::ui::app::*;
use crate::ui::theme;
use egui::{pos2, RichText};

/// The card's width, in points.
const CARD_WIDTH: f32 = 214.0;
/// The most a column of the card's boxes may take, in points: room for a box of 56 that has grown
/// to show its whole number, which a grid would otherwise squeeze to the width of its first frame.
/// The columns of letters (X, Y, W, H) take only their letter, so both boxes of a row fit the card.
const BOX_ROOM: f32 = 80.0;

/// What the selection's card shows and lets change.
struct CardValues {
    /// The bottom left corner of the selection, from the job's zero.
    place: [f64; 2],
    /// Its width and height, as typed.
    size: [f64; 2],
    /// Its width and height before anything was typed.
    size_before: [f64; 2],
    keep_ratio: bool,
    /// The rotation centre, from the job's zero.
    pivot: [f64; 2],
    /// Whether the rotation centre is away from the middle of the selection.
    moved_centre: bool,
    keep_centre: bool,
    /// The layer the selected shapes share, or the one chosen for them.
    layer: Option<usize>,
}

/// What was typed or clicked in the selection's card.
#[derive(Default)]
struct CardChanges {
    moved: bool,
    sized: bool,
    /// The rotation centre's place was typed.
    centre: bool,
    /// The rotation centre goes back to the middle.
    to_middle: bool,
}

impl WindowLayout {
    /// Where the windows that open at the top right of the drawing go: just left of this card, so
    /// it stays in sight beside them (their right edge, top).
    pub(in crate::ui) fn beside_card(&self, ctx: &egui::Context) -> egui::Pos2 {
        let view = self.view_rect;
        if view.is_positive() && view.is_finite() && view.width() > 2.0 * CARD_WIDTH {
            pos2(view.right() - CARD_WIDTH - 20.0, view.top() + 10.0)
        } else {
            ctx.content_rect().right_top() + egui::vec2(-CARD_WIDTH - 40.0, 90.0)
        }
    }
}

impl ShapeForms {
    pub(in crate::ui) fn inspector(&mut self, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
        if layout.screen != Screen::Work
            || !layout.drawing_here()
            || layout.persona == Persona::Machining
            || work.selection.shapes.is_empty()
            || layout.view_rect.width() < 2.0 * CARD_WIDTH
        {
            self.inspector_editing = false;
            return;
        }
        let Some((lo, hi)) = work.moving_bbox() else { return };
        let unit = work.doc.job.unit();
        let at = pos2(layout.view_rect.right() - CARD_WIDTH - 10.0, layout.view_rect.top() + if layout.view3d { 138.0 } else { 10.0 });
        // Places counted from the job's zero, as on the rulers.
        let zero = work.doc.job.origin();
        // The size is a turned shape's own, unless it brings the rest of a piece along.
        let alone = work.moving_ids().len() == work.selection.shapes.len();
        let sides = box_turned(work).filter(|_| alone).unwrap_or(TurnedBox { angle: 0.0, lo, hi });
        let (long, tall) = (sides.hi[0] - sides.lo[0], sides.hi[1] - sides.lo[1]);
        let layers: Vec<String> = work.doc.layers.iter().map(|l| l.name.clone()).collect();
        let shared_layer = shared_layer(work);
        let mut card = self.card_values(work, (lo, hi), zero, [long, tall], shared_layer);
        let mut typed = CardChanges::default();
        let count = work.selection.shapes.len();
        egui::Area::new(egui::Id::unique("inspector")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
            let frame = egui::Frame::new().fill(theme::CARD()).stroke(egui::Stroke::new(1.0, theme::LINE())).corner_radius(10.0);
            frame.inner_margin(egui::Margin::same(10)).show(ui, |ui| typed = inspector_card(ui, count, unit, &mut card, &layers));
        });
        self.inspector_keep_ratio = card.keep_ratio;
        work.selection.keep_rotate_centre = card.keep_centre;
        if typed.centre {
            work.selection.set_rotation_centre(Some([card.pivot[0] + zero[0], card.pivot[1] + zero[1]]));
        }
        if typed.to_middle {
            work.selection.set_rotation_centre(None);
        }
        let changed = typed.moved || typed.sized || card.layer != shared_layer;
        if changed && !self.inspector_editing {
            // One step to undo for the whole edit, however many keys it took.
            work.checkpoint();
            self.inspector_editing = true;
        } else if !changed && !ctx.egui_wants_keyboard_input() {
            self.inspector_editing = false;
        }
        if typed.moved {
            work.translate_selected(card.place[0] + zero[0] - lo[0], card.place[1] + zero[1] - lo[1]);
            work.dirty = true;
        }
        if typed.sized {
            size_from_card(work, &sides, card.size_before, card.size);
        }
        if let Some(l) = card.layer.filter(|l| Some(*l) != shared_layer) {
            selection_to_layer(work, l);
        }
    }

    /// What the card shows of a selection in the box `lo` to `hi`, its own sides `size` long.
    fn card_values(
        &self,
        work: &Work,
        (lo, hi): ([f64; 2], [f64; 2]),
        zero: [f64; 2],
        [long, tall]: [f64; 2],
        shared_layer: Option<usize>,
    ) -> CardValues {
        // The rotation centre: where it is (from the job's zero), whether it's kept, and back to the middle.
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let centre = work.rotation_centre().unwrap_or(middle);
        CardValues {
            place: [lo[0] - zero[0], lo[1] - zero[1]],
            size: [long, tall],
            size_before: [long, tall],
            keep_ratio: self.inspector_keep_ratio,
            pivot: [centre[0] - zero[0], centre[1] - zero[1]],
            moved_centre: (centre[0] - middle[0]).hypot(centre[1] - middle[1]) > crate::geom::SAME,
            keep_centre: work.selection.keep_rotate_centre,
            layer: shared_layer,
        }
    }
}

/// The layer all the selected shapes are on, when they share one.
fn shared_layer(work: &Work) -> Option<usize> {
    let mut found = work.chosen_vectors().map(|v| v.layer);
    let first = found.next();
    first.filter(|f| found.all(|l| l == *f))
}

/// Gives the selection the size typed in the card, from its own box's corner.
fn size_from_card(work: &mut Work, sides: &TurnedBox, [long, tall]: [f64; 2], [w, h]: [f64; 2]) {
    let sx = if long > crate::geom::SAME && w > crate::geom::SAME { w / long } else { 1.0 };
    let sy = if tall > crate::geom::SAME && h > crate::geom::SAME { h / tall } else { 1.0 };
    let at = sides.lo;
    work.map_moving(sides.along(|p| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy]));
    work.dirty = true;
}

/// Puts the selected shapes on the layer chosen in the card.
fn selection_to_layer(work: &mut Work, l: usize) {
    let ids = work.selection.shapes.clone();
    for v in work.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id())) {
        v.layer = l;
    }
    work.dirty = true;
}

/// The selection's card: its place and size, its rotation centre, and its layer. Says what was typed or clicked.
fn inspector_card(ui: &mut egui::Ui, count: usize, unit: &str, card: &mut CardValues, layers: &[String]) -> CardChanges {
    let mut typed = CardChanges::default();
    ui.set_width(CARD_WIDTH - 20.0);
    ui.set_max_width(CARD_WIDTH - 20.0);
    let title = if count == 1 { tr("Selected shape").to_string() } else { tf!("{} shapes selected", count) };
    ui.label(RichText::new(title).strong().color(theme::HUE_BLUE()));
    ui.add_space(2.0);
    (typed.moved, typed.sized) = card_place_and_size(ui, card);
    ui.horizontal(|ui| {
        ui.checkbox(&mut card.keep_ratio, tr("Keep proportions"));
        ui.label(RichText::new(unit).size(11.0).color(theme::MUTED()));
    });
    ui.separator();
    (typed.centre, typed.to_middle) = card_rotation_centre(ui, card);
    if layers.len() > 1 {
        let shown = card.layer.and_then(|l| layers.get(l).cloned()).unwrap_or_else(|| tr("Several layers").to_string());
        egui::ComboBox::from_id_salt("inspector-layer").selected_text(shown).width(CARD_WIDTH - 40.0).show_ui(ui, |ui| {
            for (i, name) in layers.iter().enumerate() {
                ui.selectable_value(&mut card.layer, Some(i), name);
            }
        });
    }
    typed
}

/// The boxes of the selection's place and size. Says whether the place was typed, and whether the size was.
fn card_place_and_size(ui: &mut egui::Ui, card: &mut CardValues) -> (bool, bool) {
    let (mut moved, mut sized) = (false, false);
    let [long, tall] = card.size_before;
    let keep_ratio = card.keep_ratio;
    let ([x, y], [w, h]) = (&mut card.place, &mut card.size);
    egui::Grid::new("inspector-grid").num_columns(4).spacing([6.0, 4.0]).min_col_width(0.0).max_col_width(BOX_ROOM).show(ui, |ui| {
        ui.label("X");
        moved |= crate::ui::number(ui, x, 56.0);
        ui.label("Y");
        moved |= crate::ui::number(ui, y, 56.0);
        ui.end_row();
        ui.label(tr("W"));
        sized |= crate::ui::number(ui, w, 56.0);
        ui.label(tr("H"));
        let h_before = *h;
        if crate::ui::number(ui, h, 56.0) {
            sized = true;
            if keep_ratio && h_before > crate::geom::SAME {
                *w = long * *h / h_before;
            }
        } else if sized && keep_ratio && long > crate::geom::SAME {
            *h = tall * *w / long;
        }
        ui.end_row();
    });
    (moved, sized)
}

/// The rotation centre in the card: where it is, whether it's kept, and the button that puts it
/// back in the middle. Says whether its place was typed, and whether the button was clicked.
fn card_rotation_centre(ui: &mut egui::Ui, card: &mut CardValues) -> (bool, bool) {
    let (mut centre_typed, mut to_middle) = (false, false);
    let title = if card.moved_centre { tr("Rotation centre (moved)") } else { tr("Rotation centre") };
    ui.label(RichText::new(title).size(12.0).color(theme::MUTED()));
    egui::Grid::new("inspector-centre").num_columns(4).spacing([6.0, 4.0]).min_col_width(0.0).max_col_width(BOX_ROOM).show(ui, |ui| {
        ui.label("X");
        centre_typed |= crate::ui::number(ui, &mut card.pivot[0], 56.0);
        ui.label("Y");
        centre_typed |= crate::ui::number(ui, &mut card.pivot[1], 56.0);
        ui.end_row();
    });
    // One under the other: side by side they'd make the card wider than its place.
    ui.checkbox(&mut card.keep_centre, tr("Keep the rotation centre")).on_hover_text(tr("Once moved, the rotation centre stays where it was put when the shape is clicked again, until put back in the middle. Each shape keeps its own."));
    if ui
        .add_enabled(card.moved_centre, egui::Button::new(tr("To the middle")))
        .on_hover_text(tr("Put the rotation centre back in the middle of the selection."))
        .clicked()
    {
        to_middle = true;
    }
    (centre_typed, to_middle)
}
