//! A group in the toolpath list: its header line, and the menu that puts a toolpath in a group or takes it out.

use super::TpDrop;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::toolpaths::tpgroups::optimized::set_group_optimized;
use crate::ui::toolpaths::tpgroups::{delete_toolpath_group, put_in_group, take_out_of_group, ungroup_toolpaths};
use egui::{vec2, FontId, RichText, Sense, Stroke, Ui};

impl ToolpathListState {
    /// A group's line in the toolpath list: fold arrow, show/hide all, its name (renamed in place)
    /// and how many it holds, with its menu on a right click. Says whether its toolpaths show.
    pub(in crate::ui::toolpaths) fn group_header(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, name: &str) -> bool {
        let members = work.doc.toolpath_groups().toolpaths_of(name);
        let folded = self.folded.iter().any(|f| f == name);
        let mut open = !folded;
        let row = ui
            .horizontal(|ui| {
                ui.add_space(4.0);
                let mut all = members.iter().all(|i| work.doc.toolpaths[*i].visible);
                if ui.checkbox(&mut all, "").on_hover_text(tr("Show or hide the group's toolpaths")).changed() {
                    for i in &members {
                        work.doc.toolpaths[*i].visible = all;
                    }
                }
                let arrow = fold_arrow(ui, open);
                let renaming = self.group_rename.as_ref().is_some_and(|(old, _)| old == name);
                let mut toggle = arrow.clicked();
                if renaming {
                    self.group_rename_field(work, ui, name);
                } else if self.group_name(work, model3d, ui, name, members.len()) {
                    toggle = true;
                }
                if toggle {
                    if folded {
                        self.folded.retain(|f| f != name);
                    } else {
                        self.folded.push(name.to_string());
                    }
                    open = folded;
                }
            })
            .response;
        // A toolpath dropped on the group's line goes in the group.
        if row.dnd_hover_payload::<usize>().is_some() {
            ui.painter().rect_stroke(row.rect.expand(1.0), 4.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
        }
        if let Some(src) = row.dnd_release_payload::<usize>() {
            self.drop = Some((*src, TpDrop::Group(name.to_string())));
        }
        open
    }

    /// The group's name being typed in place: kept when the field is left or Enter is pressed.
    fn group_rename_field(&mut self, work: &mut Work, ui: &mut Ui, name: &str) {
        let mut text = self.group_rename.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0));
        edit.request_focus();
        if let Some((_, t)) = &mut self.group_rename {
            *t = text.clone();
        }
        if edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.group_rename = None;
            self.rename_toolpath_group(work, name, &text);
        }
    }

    /// The group's name, how many it holds and what there is to know about it, with its menu. Says
    /// whether a click asks to fold or unfold it.
    fn group_name(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, name: &str, members: usize) -> bool {
        let mut toggle = false;
        let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(13.5), theme::TEXT());
        let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click());
        ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, theme::TEXT());
        ui.label(RichText::new(format!("({})", members)).size(12.0).color(theme::MUTED()));
        crate::ui::label_widget(&resp, name);
        if resp.double_clicked() {
            self.group_rename = Some((name.to_string(), name.to_string()));
        } else if resp.clicked() {
            toggle = true;
        }
        let tools = work.doc.toolpath_groups().toolpaths_of(name);
        let mixed = tools.windows(2).any(|w| !work.doc.toolpaths[w[0]].op.tool.same_cutter(&work.doc.toolpaths[w[1]].op.tool));
        if mixed {
            ui.label(RichText::new(tr("several tools")).size(11.5).color(theme::WARNING))
                .on_hover_text(tr("A group should hold toolpaths with the same tool only: take out those with another tool."));
        }
        if work.doc.toolpath_groups().is_optimized(name) {
            ui.label(RichText::new(tr("optimised")).size(11.5).color(theme::ACCENT)).on_hover_text(tr("In the machine file this group is cut tool by tool, and with each tool part by part: a part's cuts in the list's order, then the nearest part."));
        }
        resp.context_menu(|ui| self.group_menu(work, model3d, ui, name));
        toggle
    }

    /// The group's right-click menu.
    fn group_menu(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui, name: &str) {
        ui.set_min_width(260.0);
        let mut on = work.doc.toolpath_groups().is_optimized(name);
        if ui.checkbox(&mut on, tr("Optimise the order")).on_hover_text(tr("In the machine file this group is cut tool by tool, and with each tool part by part: a part's cuts in the list's order, then the nearest part.")).changed() {
            set_group_optimized(work, name, on);
        }
        ui.separator();
        if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename group")).clicked() {
            self.group_rename = Some((name.to_string(), name.to_string()));
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Ungroup, tr("Ungroup")).clicked() {
            ungroup_toolpaths(work, name);
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Trash, tr("Delete the group and its toolpaths")).clicked() {
            delete_toolpath_group(work, model3d, name);
            ui.close();
        }
    }
}

impl App {
    /// The right-click menu of a toolpath in the list: groups to put it in, or take it out.
    pub(in crate::ui::toolpaths) fn toolpath_group_menu(&mut self, ui: &mut Ui, i: usize) {
        ui.set_min_width(220.0);
        let current = self.work.doc.toolpaths.get(i).and_then(|t| t.group.clone());
        if crate::ui::worded_button(ui, true, Icon::TpGroup, tr("Put in a new group")).clicked() {
            put_in_group(&mut self.work, i, None);
            ui.close();
        }
        for g in self.work.doc.toolpath_groups().names().into_iter().filter(|g| Some(g) != current.as_ref()) {
            // Only the groups with this toolpath's tool can take it.
            let fits = self.work.doc.toolpath_groups().fits(i, &g);
            let resp = crate::ui::worded_button(ui, fits, Icon::TpGroup, &tf!("Move to {}", g));
            if !fits {
                resp.on_hover_text(tr("Its toolpaths use another tool."));
            } else if resp.clicked() {
                put_in_group(&mut self.work, i, Some(g));
                ui.close();
            }
        }
        if current.is_some() && crate::ui::worded_button(ui, true, Icon::Ungroup, tr("Take out of the group")).clicked() {
            take_out_of_group(&mut self.work, i);
            ui.close();
        }
        // To the other face of a two-sided job.
        if self.work.doc.job.two_sided {
            ui.separator();
            if crate::ui::worded_button(ui, true, Icon::SideBottom, tr("Move to the other face")).clicked() {
                self.move_toolpath_to_other_face(i);
                ui.close();
            }
        }
        // To another sheet, with its moves.
        let here = self.work.doc.toolpaths.get(i).map_or(0, |t| t.sheet as usize);
        if self.work.doc.sheets().count() > 1 {
            ui.separator();
            for k in (0..self.work.doc.sheets().count()).filter(|k| *k != here) {
                if crate::ui::worded_button(ui, true, Icon::TileSide, &tf!("Move to sheet {}", self.work.doc.sheets().name(k))).clicked() {
                    self.move_toolpath_to_sheet(i, k);
                    ui.close();
                }
            }
        }
    }
}

/// The arrow that folds a group, and the group's icon after it.
fn fold_arrow(ui: &mut Ui, open: bool) -> egui::Response {
    let (r, arrow) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::click());
    let c = r.center();
    let pts = if open {
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(pts, theme::MUTED(), Stroke::NONE));
    crate::ui::label_widget(&arrow, tr("Fold the group"));
    let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    crate::ui::icons::paint(ui.painter(), r, Icon::TpGroup, true);
    arrow
}
