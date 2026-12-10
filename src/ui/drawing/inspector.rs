//! What's selected, at a glance and to the number: where it is, how big, on which layer, in a small
//! card at the top right of the 2D view, as drawing programs such as Affinity show it. Typing a new
//! value moves or resizes the selection at once. Burin's own.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::turnedbox::TurnedBox;
use crate::ui::theme;
use egui::{pos2, RichText};

/// The card's width, in points.
const CARD_WIDTH: f32 = 214.0;

impl App {
    /// Where the windows that open at the top right of the drawing go: just left of this card, so
    /// it stays in sight beside them (their right edge, top).
    pub(crate) fn beside_card(&self, ctx: &egui::Context) -> egui::Pos2 {
        let view = self.view_rect;
        if view.is_positive() && view.is_finite() && view.width() > 2.0 * CARD_WIDTH {
            pos2(view.right() - CARD_WIDTH - 20.0, view.top() + 10.0)
        } else {
            ctx.content_rect().right_top() + egui::vec2(-CARD_WIDTH - 40.0, 90.0)
        }
    }

    pub(crate) fn inspector(&mut self, ctx: &egui::Context) {
        if self.screen != Screen::Work
            || !self.drawing_here()
            || self.persona == Persona::Machining
            || self.selected.is_empty()
            || self.view_rect.width() < 2.0 * CARD_WIDTH
        {
            self.inspector_editing = false;
            return;
        }
        let Some((lo, hi)) = self.moving_bbox() else { return };
        let unit = self.doc.job.unit();
        let at = pos2(self.view_rect.right() - CARD_WIDTH - 10.0, self.view_rect.top() + if self.view3d { 138.0 } else { 10.0 });
        // Places counted from the job's zero, as on the rulers.
        let zero = self.doc.job.origin();
        // The size is a turned shape's own, unless it brings the rest of a piece along.
        let alone = self.moving_ids().len() == self.selected.len();
        let sides = self.box_turned().filter(|_| alone).unwrap_or(TurnedBox { angle: 0.0, lo, hi });
        let (long, tall) = (sides.hi[0] - sides.lo[0], sides.hi[1] - sides.lo[1]);
        let (mut x, mut y, mut w, mut h) = (lo[0] - zero[0], lo[1] - zero[1], long, tall);
        let layers: Vec<String> = self.doc.layers.iter().map(|l| l.name.clone()).collect();
        let shared_layer = {
            let mut found = self.chosen_vectors().map(|v| v.layer);
            let first = found.next();
            first.filter(|f| found.all(|l| l == *f))
        };
        let mut layer = shared_layer;
        let mut keep_ratio = self.inspector_keep_ratio;
        let (mut moved, mut sized) = (false, false);
        // The rotation centre: where it is (from the job's zero), whether it's kept, and back to the middle.
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let centre = self.rotation_centre().unwrap_or(middle);
        let moved_centre = (centre[0] - middle[0]).hypot(centre[1] - middle[1]) > crate::geom::SAME;
        let mut pivot = [centre[0] - zero[0], centre[1] - zero[1]];
        let (mut centre_typed, mut to_middle) = (false, false);
        let mut keep_centre = self.keep_rotate_centre;
        egui::Area::new(egui::Id::unique("inspector")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
            egui::Frame::new().fill(theme::CARD()).stroke(egui::Stroke::new(1.0, theme::LINE())).corner_radius(10.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
                ui.set_width(CARD_WIDTH - 20.0);
                ui.set_max_width(CARD_WIDTH - 20.0);
                let count = self.selected.len();
                let title = if count == 1 { tr("Selected shape").to_string() } else { tf!("{} shapes selected", count) };
                ui.label(RichText::new(title).strong().color(theme::HUE_BLUE()));
                ui.add_space(2.0);
                egui::Grid::new("inspector-grid").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
                    ui.label("X");
                    moved |= crate::ui::number(ui, &mut x, 56.0);
                    ui.label("Y");
                    moved |= crate::ui::number(ui, &mut y, 56.0);
                    ui.end_row();
                    ui.label(tr("W"));
                    sized |= crate::ui::number(ui, &mut w, 56.0);
                    ui.label(tr("H"));
                    let h_before = h;
                    if crate::ui::number(ui, &mut h, 56.0) {
                        sized = true;
                        if keep_ratio && h_before > crate::geom::SAME {
                            w = long * h / h_before;
                        }
                    } else if sized && keep_ratio && long > crate::geom::SAME {
                        h = tall * w / long;
                    }
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut keep_ratio, tr("Keep proportions"));
                    ui.label(RichText::new(unit).size(11.0).color(theme::MUTED()));
                });
                ui.separator();
                let title = if moved_centre { tr("Rotation centre (moved)") } else { tr("Rotation centre") };
                ui.label(RichText::new(title).size(12.0).color(theme::MUTED()));
                egui::Grid::new("inspector-centre").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
                    ui.label("X");
                    centre_typed |= crate::ui::number(ui, &mut pivot[0], 56.0);
                    ui.label("Y");
                    centre_typed |= crate::ui::number(ui, &mut pivot[1], 56.0);
                    ui.end_row();
                });
                // One under the other: side by side they'd make the card wider than its place.
                ui.toggle_value(&mut keep_centre, tr("Keep the rotation centre")).on_hover_text(tr("Once moved, the rotation centre stays where it was put when the shape is clicked again, until put back in the middle. Each shape keeps its own."));
                if ui.add_enabled(moved_centre, egui::Button::new(tr("To the middle"))).on_hover_text(tr("Put the rotation centre back in the middle of the selection.")).clicked() {
                    to_middle = true;
                }
                if layers.len() > 1 {
                    let shown = layer.and_then(|l| layers.get(l).cloned()).unwrap_or_else(|| tr("Several layers").to_string());
                    egui::ComboBox::from_id_salt("inspector-layer").selected_text(shown).width(CARD_WIDTH - 40.0).show_ui(ui, |ui| {
                        for (i, name) in layers.iter().enumerate() {
                            ui.selectable_value(&mut layer, Some(i), name);
                        }
                    });
                }
            });
        });
        self.inspector_keep_ratio = keep_ratio;
        self.keep_rotate_centre = keep_centre;
        if centre_typed {
            self.set_rotation_centre(Some([pivot[0] + zero[0], pivot[1] + zero[1]]));
        }
        if to_middle {
            self.set_rotation_centre(None);
        }
        let changed = moved || sized || layer != shared_layer;
        if changed && !self.inspector_editing {
            // One step to undo for the whole edit, however many keys it took.
            self.checkpoint();
            self.inspector_editing = true;
        } else if !changed && !ctx.egui_wants_keyboard_input() {
            self.inspector_editing = false;
        }
        if moved {
            self.translate_selected(x + zero[0] - lo[0], y + zero[1] - lo[1]);
            self.dirty = true;
        }
        if sized {
            let sx = if long > crate::geom::SAME && w > crate::geom::SAME { w / long } else { 1.0 };
            let sy = if tall > crate::geom::SAME && h > crate::geom::SAME { h / tall } else { 1.0 };
            let at = sides.lo;
            self.map_moving(sides.along(|p| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy]));
            self.dirty = true;
        }
        if let Some(l) = layer.filter(|l| Some(*l) != shared_layer) {
            let ids = self.selected.clone();
            for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
                v.layer = l;
            }
            self.dirty = true;
        }
    }
}
