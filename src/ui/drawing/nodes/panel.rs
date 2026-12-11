//! The panel of the node tool.

use super::{becomes, joints};
use crate::bezier::Kind;
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::drawing::curvefit::CurveFitState;
use crate::ui::drawing::nodes::curves::{convert_to_curves, convertible_to_curves, toggle_closed_curves};
use crate::ui::drawing::nodes::joining::break_at_picked_node;
use crate::ui::drawing::nodes::picks::live_picked_nodes;
use crate::ui::drawing::nodes::{delete_picked_nodes, picked_kind, set_picked_kind};
use crate::ui::icons::Icon;
use egui::{vec2, Align2, FontId, Sense, Stroke, StrokeKind, Ui};

impl DrawingBoard {
    pub(in crate::ui) fn nodes_panel(&mut self, work: &mut Work, fit: &CurveFitState, ui: &mut Ui) {
        nodes_panel_head(ui);
        ui.add_space(6.0);
        let picked = live_picked_nodes(work).len();
        point_kind_tiles(work, ui, picked);
        ui.add_space(6.0);
        points_of_line_help(ui);
        node_buttons(work, ui, picked);
        ui.add_space(6.0);
        self.part_buttons(work, fit, ui);
        ui.add_space(6.0);
        self.join_ends_buttons(work, ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.leave_nodes(work);
            }
        });
    }

    /// The buttons that change the part of a line between picked points.
    fn part_buttons(&mut self, work: &mut Work, fit: &CurveFitState, ui: &mut Ui) {
        ui.label(egui::RichText::new(tr("Between the picked points")).strong());
        ui.label(
            egui::RichText::new(tr("Pick the two ends of a part of the line (the second with Shift), or draw a box around its points."))
                .size(12.0)
                .color(crate::ui::theme::MUTED()),
        );
        let can = self.can_change_part(work);
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for (into, icon, name) in becomes() {
                if crate::ui::worded_button(ui, can, icon, name).clicked() {
                    chosen = Some(into);
                }
            }
        });
        if let Some(into) = chosen {
            self.change_parts(work, fit, into);
        }
    }

    /// The buttons that join two picked ends of lines, one for each way of joining.
    fn join_ends_buttons(&mut self, work: &mut Work, ui: &mut Ui) {
        ui.label(egui::RichText::new(tr("Two ends of lines")).strong());
        let ends = self.ends_to_join(work).is_some();
        let mut joint = None;
        ui.horizontal_wrapped(|ui| {
            for (how, icon, name) in joints() {
                if crate::ui::worded_button(ui, ends, icon, name)
                    .on_hover_text(tr("Pick the two ends first: click one, then the other with Shift."))
                    .on_disabled_hover_text(tr("Pick the two ends first: click one, then the other with Shift."))
                    .clicked()
                {
                    joint = Some(how);
                }
            }
        });
        if let Some(how) = joint {
            self.join_ends(work, how);
        }
    }
}

/// The three kinds of point as tiles, the picked points' kind lit; a click gives them that kind.
fn point_kind_tiles(work: &mut Work, ui: &mut Ui, picked: usize) {
    ui.label(egui::RichText::new(tr("Kind of point")).strong());
    let current = picked_kind(work);
    let mut chosen = None;
    // The three side by side, whatever the panel's width.
    let wide = ((ui.available_width() - 12.0) / 3.0).clamp(40.0, 78.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (kind, icon, name, tip) in [
            (Kind::Sharp, Icon::NodeSharp, tr("Sharp point"), tr("A corner: the lines meet straight at the point.")),
            (Kind::Smooth, Icon::NodeSmooth, tr("Smooth point"), tr("The line goes through without a bend: its handles stay in line.")),
            (Kind::Smart, Icon::NodeSmart, tr("Smart point"), tr("Smooth, its handles set by themselves from the points beside it.")),
        ] {
            if kind_tile(ui, wide, icon, name, tip, picked > 0, current == Some(kind)).clicked() {
                chosen = Some(kind);
            }
        }
    });
    if let Some(kind) = chosen {
        set_picked_kind(work, kind);
    }
    let note = match picked {
        0 => tr("No point picked.").to_string(),
        n => tn!(n, "{n} point picked.", "{n} points picked."),
    };
    ui.label(egui::RichText::new(note).size(12.0).color(crate::ui::theme::MUTED()));
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(tr(
            "Alt while dragging a handle breaks the point into a corner. A double click on a point turns it smooth or sharp.",
        ))
        .size(12.0)
        .color(crate::ui::theme::MUTED()),
    );
}

/// The buttons that delete the picked points, cut at one, close or open the line, and turn a shape into a curve.
fn node_buttons(work: &mut Work, ui: &mut Ui, picked: usize) {
    ui.horizontal_wrapped(|ui| {
        if crate::ui::worded_button(ui, picked > 0, Icon::Delete, tr("Delete the picked points")).clicked() {
            delete_picked_nodes(work);
        }
        if crate::ui::worded_button(ui, picked == 1, Icon::Trim, tr("Cut at the point"))
            .on_hover_text(tr("A closed line opens at the picked point; an open one becomes two."))
            .clicked()
        {
            break_at_picked_node(work);
        }
        let curves = work
            .chosen_vectors()
            .filter_map(|v| if let Prim::Bezier { closed, .. } = &v.prim { Some(*closed) } else { None })
            .collect::<Vec<_>>();
        let label = if !curves.is_empty() && curves.iter().all(|c| *c) { tr("Open the line") } else { tr("Close the line") };
        if crate::ui::worded_button(ui, !curves.is_empty(), Icon::Close, label).clicked() {
            toggle_closed_curves(work);
        }
        let convertible = !convertible_to_curves(work).is_empty();
        if crate::ui::worded_button(ui, convertible, Icon::Curve, tr("Make it a curve with points"))
            .on_hover_text(tr("A rectangle, a circle or a line becomes a curve with points, to move, add or take away."))
            .clicked()
        {
            convert_to_curves(work);
        }
    });
}

/// The head of the node tool's panel: its icon and name, and how points are picked.
fn nodes_panel_head(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, Icon::Nodes, true);
        crate::ui::bold_sized(ui, tr("Edit points"), 15.0, crate::ui::theme::TEXT());
    });
    ui.label(
        egui::RichText::new(tr("Click a point to pick it (Shift for more), then drag it or its handles.")).color(crate::ui::theme::MUTED()),
    );
}

/// How points are added, taken away, picked together and moved, in words.
fn points_of_line_help(ui: &mut Ui) {
    ui.label(egui::RichText::new(tr("Points of the line")).strong());
    ui.label(
        egui::RichText::new(tr("A double click on the line adds a point there. Delete takes the picked points away."))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
    );
    ui.label(
        egui::RichText::new(tr("A box drawn from an empty place picks the points inside it; the arrow keys move the picked points."))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
    );
    ui.label(
        egui::RichText::new(tr("Drag a stretch of the line to move it whole; hold Alt to bend it."))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
    );
}

/// A button showing a kind of point: its picture above its name, lit when it's the picked points' kind.
fn kind_tile(ui: &mut Ui, wide: f32, icon: Icon, name: &str, tip: &str, enabled: bool, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(wide, 58.0), if enabled { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let fill = if active {
        crate::ui::theme::ACCENT_SOFT()
    } else if enabled && resp.hovered() {
        crate::ui::theme::BUTTON_HOVER()
    } else {
        crate::ui::theme::BUTTON()
    };
    p.rect_filled(rect, 7.0, fill);
    if active {
        p.rect_stroke(rect, 7.0, Stroke::new(1.2, crate::ui::theme::ACCENT), StrokeKind::Inside);
    }
    let pic = egui::Rect::from_center_size(rect.center_top() + vec2(0.0, 20.0), vec2(28.0, 28.0));
    crate::ui::icons::paint(p, pic, icon, enabled);
    let colour = if enabled { crate::ui::theme::TEXT() } else { crate::ui::theme::MUTED() };
    p.text(rect.center_bottom() - vec2(0.0, 10.0), Align2::CENTER_CENTER, name, FontId::proportional(12.0), colour);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, name));
    resp.on_hover_text(tip)
}
