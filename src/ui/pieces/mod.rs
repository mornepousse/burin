//! Pieces as things of their own: named and listed, with what cuts them, and cut one at a time.

use crate::cam::toolpath::{self, JobSize};
use crate::i18n::tr;
use crate::project::{Doc, Toolpath};
use crate::ui::app::*;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::icon_button;
use crate::ui::icons::Icon;
use egui::{RichText, TextEdit, Ui};
use std::sync::Arc;

mod file_names;
#[cfg(test)]
mod output_choice_tests;
mod output_choices;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unused_path_tests;

pub(super) use file_names::{file_stem_of, report_written, unused_path, with_extension};
pub(super) use output_choices::{load_one_file, save_one_file, OutputChoices};

impl Machining {
    /// Recalculates what cuts this piece and is out of date. A toolpath shared with other pieces
    /// is worked out for all of them, as it's one toolpath.
    fn recalculate_piece(&mut self, work: &mut Work, model3d: &mut Model3d, shapes: &[u64]) {
        if self.recalc.is_some() {
            return;
        }
        model3d.refresh_model(work);
        let wanted = work.doc.toolpaths_cutting(shapes);
        let tasks: Vec<_> = work.doc.follow_tasks().into_iter().filter(|(i, _)| wanted.contains(i)).collect();
        let background = self.background_recalc;
        let queued = tasks.iter().map(|(_, op)| op.name.clone()).collect();
        let finish = crate::ui::toolpaths::recalc::Finish::All { unchanged: 0, no_shapes: 0, warn: true, queued };
        // Toolpaths already in the list: the view stays where it is.
        let _ = self.run_tasks(work, model3d, tasks, finish, background);
    }

    /// Below the layers: each piece, with what cuts it.
    pub(super) fn pieces_section(&mut self, work: &mut Work, model3d: &mut Model3d, ui: &mut Ui) {
        ui.add_space(8.0);
        ui.separator();
        crate::ui::bold(ui, tr("Pieces"));
        let rows = work.doc.pieces().rows();
        if rows.is_empty() {
            ui.label(
                RichText::new(tr("None yet. Select shapes, then use Make Piece in Edit Shapes."))
                    .size(11.5)
                    .color(crate::ui::theme::MUTED()),
            );
            return;
        }
        for row in rows {
            let whole = row.shapes.iter().all(|id| work.selection.shapes.contains(id));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if icon_button(ui, Icon::SelectPiece, &tf!("Select {}", row.name), true, whole).clicked() {
                    work.selection.shapes = row.shapes.clone();
                    work.selection.handles_on = None;
                }
                let mut name = row.name.clone();
                let room = (ui.available_width() - 62.0).max(50.0);
                if ui.add(TextEdit::singleline(&mut name).desired_width(room)).changed() {
                    work.doc.piece_names.insert(row.id, name);
                }
                if icon_button(ui, Icon::SaveTp, &tf!("Save the toolpaths of {}", row.name), true, false).clicked() {
                    self.machine_files.save_piece = Some(row.id);
                    self.right = RightMode::Save;
                    self.right_open = true;
                }
                if icon_button(ui, Icon::ReleasePiece, &tf!("Release {}", row.name), true, false).clicked() {
                    work.selection.shapes = row.shapes.clone();
                    groups::release_piece(work);
                }
            });
            let cutting = work.doc.toolpaths_cutting(&row.shapes);
            let names: Vec<&str> = cutting.iter().map(|i| work.doc.toolpaths[*i].op.name.as_str()).collect();
            let text = if names.is_empty() {
                tn!(row.shapes.len(), "{} shape. No toolpath yet.", "{} shapes. No toolpath yet.", row.shapes.len())
            } else {
                tn!(row.shapes.len(), "{} shape. Toolpaths: {}", "{} shapes. Toolpaths: {}", row.shapes.len(), names.join(", "))
            };
            ui.add(egui::Label::new(RichText::new(text).size(11.5).color(crate::ui::theme::MUTED())).wrap());
            if !self.stale.all && cutting.iter().any(|i| self.stale.behind.contains(i)) {
                let response = ui.button(tf!("Recalculate for {}", row.name)).on_hover_text(tr("Only the toolpaths that cut this piece and are out of date. A toolpath shared with other pieces is worked out for all of them."));
                if response.clicked() {
                    self.recalculate_piece(work, model3d, &row.shapes);
                }
            }
        }
    }
}

impl MachineFiles {
    /// These toolpaths worked out again for only this piece's shapes. Nothing in the project changes.
    pub(super) fn piece_toolpaths(
        &self,
        work: &mut Work,
        model3d: &mut Model3d,
        piece: u64,
        only: Option<usize>,
    ) -> Result<Vec<Toolpath>, String> {
        let shapes: Vec<u64> = work.doc.vectors.iter().filter(|v| v.piece == Some(piece)).map(|v| v.id).collect();
        let lines = work.doc.vectors.current_paths();
        let chosen: Vec<&Toolpath> = work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && work.doc.side().has_toolpath(t), |o| o == *i) && !t.op.merged)
            .map(|(_, t)| t)
            .collect();
        let mut ops = Vec::new();
        for t in chosen {
            let mine: Vec<u64> = t.op.source.iter().copied().filter(|id| shapes.contains(id)).collect();
            if mine.is_empty() {
                continue;
            }
            let mut op = t.op.clone();
            op.paths = mine.iter().filter_map(|id| lines.get(id)).flatten().cloned().collect();
            op.source = mine;
            ops.push((op, t.color));
        }
        if ops.is_empty() {
            return Err(tr("No toolpath to be saved cuts this piece.").into());
        }
        if ops.iter().any(|(op, _)| op.kind.uses_model() || op.project) {
            model3d.refresh_model(work);
        }
        let machine = work.doc.machine_on_job();
        let job = JobSize::new(work.doc.job.width, work.doc.job.height, work.doc.job.thickness);
        let mut made = Vec::with_capacity(ops.len());
        for (op, color) in ops {
            match toolpath::generate(&op, machine, &job, work.model.as_ref()) {
                Ok(moves) if moves.is_empty() => return Err(tf!("These toolpaths have no moves, so there's nothing to write for them:\n\n{}\n\nUse Recalculate, or edit them to choose their shapes again, then save.", op.name)),
                Ok(moves) => made.push(Toolpath { group: None, op, visible: true, color, moves: Arc::new(moves), kept_moves: None, kept_steps: None, face: work.doc.active_face, sheet: work.doc.active_sheet }),
                Err(why) => return Err(tf!("{}: {}", op.name, why)),
            }
        }
        if let Some(problem) = self.posts.tool_change_problem(&made.iter().map(|t| &t.op.tool).collect::<Vec<_>>()) {
            return Err(problem);
        }
        Ok(made)
    }

    /// The machine file for one piece.
    #[cfg(test)]
    pub(super) fn piece_gcode(
        &self,
        work: &mut Work,
        model3d: &mut Model3d,
        piece: u64,
        only: Option<usize>,
        file_name: &str,
    ) -> Result<String, String> {
        let made = self.piece_toolpaths(work, model3d, piece, only)?;
        let refs: Vec<&Toolpath> = made.iter().collect();
        self.gcode_from(&work.doc, &refs, file_name).ok_or_else(|| tr("No toolpath to be saved cuts this piece.").to_string())
    }

    pub(super) fn save_piece_dialog(&self, work: &mut Work, model3d: &mut Model3d, piece: u64, only: Option<usize>) {
        let made = match self.piece_toolpaths(work, model3d, piece, only) {
            Ok(made) => made,
            Err(why) => {
                work.notices.message = Some(why);
                return;
            }
        };
        let ext = self.posts.extension(self.posts.index);
        let name = format!("{}.{ext}", file_stem_of(&work.doc.pieces().name(piece)));
        let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Machine file"), &[ext.as_str()]).set_file_name(name).save_file()
        else {
            return;
        };
        let path = with_extension(path, &ext);
        let stem = path.file_stem().map_or_else(|| "piece".to_string(), |s| s.to_string_lossy().to_string());
        let refs: Vec<&Toolpath> = made.iter().collect();
        let Some(text) = self.gcode_from(&work.doc, &refs, &stem) else { return };
        let bytes = self.posts.file_bytes(text);
        let written = crate::platform::write(&path, bytes);
        report_written(&mut work.notices, &path, written);
    }

    /// In the save form: all the pieces, or only one.
    pub(super) fn piece_chooser(&mut self, doc: &Doc, ui: &mut Ui) {
        let rows = doc.pieces().rows();
        self.save_piece = self.save_piece.filter(|p| rows.iter().any(|r| r.id == *p));
        if rows.is_empty() {
            return;
        }
        crate::ui::bold(ui, tr("Pieces to cut"));
        let shown =
            self.save_piece.and_then(|p| rows.iter().find(|r| r.id == p)).map_or_else(|| tr("All pieces").to_string(), |r| r.name.clone());
        egui::ComboBox::from_id_salt("save_piece").selected_text(shown).width(ui.available_width() - 16.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut self.save_piece, None, tr("All pieces"));
            for row in &rows {
                ui.selectable_value(&mut self.save_piece, Some(row.id), row.name.clone());
            }
        });
        if self.save_piece.is_some() {
            ui.label(
                RichText::new(tr(
                    "Worked out again for this piece alone as the file is saved. The toolpaths in the project stay as they are.",
                ))
                .size(11.5)
                .color(crate::ui::theme::MUTED()),
            );
        }
    }
}
