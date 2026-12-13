//! V-carve inlays, as the person asked: from the selected closed shapes, both halves at once. The
//! pocket is a V-carve of the shapes with a flat bottom. The plug is a V-carve of the shapes turned
//! over (mirrored) inside a frame around them, started lower by the glue gap, on a sheet of its
//! own: cut from another board, turned over and glued into the pocket.

use crate::cam::toolpath::{self, OpKind};
use crate::geom::{Path, P};
use crate::i18n::tr;
use crate::model3d::relief::ToolKind;
use crate::project::{Doc, Prim, Units};
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme::MUTED;
use crate::ui::toolpaths::templates::ToolpathToolsState;
use egui::RichText;

#[derive(Clone, Debug)]
pub(crate) struct InlayForm {
    /// How deep the pocket's flat bottom is.
    pub pocket_depth: f64,
    /// The plug's start depth: what is left between the plug and the pocket's bottom for glue.
    pub gap: f64,
    /// How far the frame around the plug's shapes reaches beyond them.
    pub margin: f64,
    /// The V-bit, its place in the tool list.
    pub tool: usize,
    /// The plug on a sheet of its own (its own board), rather than on this one.
    own_sheet: bool,
}

impl InlayForm {
    fn new(doc: &Doc) -> Self {
        let mm = doc.job.units == Units::Mm;
        let tool = doc.tools.iter().position(|t| t.kind == ToolKind::VBit).unwrap_or(0);
        InlayForm {
            pocket_depth: if mm { 5.0 } else { 0.2 },
            gap: if mm { 2.5 } else { 0.1 },
            margin: if mm { 10.0 } else { 0.4 },
            tool,
            own_sheet: true,
        }
    }
}

impl ToolpathToolsState {
    pub(crate) fn open_inlay(&mut self, doc: &Doc) {
        self.inlay = Some(InlayForm::new(doc));
    }
}

impl App {
    /// Makes the two toolpaths. The pocket goes on this sheet; the plug's shapes and toolpath on a
    /// new sheet, or here.
    pub(crate) fn make_inlay(&mut self, form: &InlayForm) -> Result<(), String> {
        let (chosen, shapes) = inlay_shapes(&self.work);
        if shapes.is_empty() {
            return Err(tr("Select the closed shapes to inlay first.").into());
        }
        let metric = self.work.doc.job.units == Units::Mm;
        let tool = self
            .work
            .doc
            .tools
            .get(form.tool)
            .filter(|t| t.kind == ToolKind::VBit)
            .map(|t| t.in_units(metric))
            .ok_or_else(|| tr("An inlay is carved with a V-bit: choose one."))?;
        if form.pocket_depth <= 0.0 || form.gap < 0.0 || form.gap >= form.pocket_depth {
            return Err(tr("The glue gap has to be less than the pocket's depth, and the depth more than 0.").into());
        }
        self.work.checkpoint();
        let base = self.work.doc.toolpaths.iter().filter(|t| t.op.name.starts_with(tr("Inlay"))).count() / 2 + 1;
        self.make_inlay_pocket(form, tool.clone(), base, chosen, &shapes)?;
        self.make_inlay_plug(form, tool, base, &shapes)?;
        self.work.notices.status = if form.own_sheet {
            tr("Inlay made: the pocket on this sheet, the plug on a new one, turned over.").into()
        } else {
            tr("Inlay made: the pocket and, beside it, the plug turned over.").into()
        };
        Ok(())
    }

    /// The pocket the plug goes into.
    fn make_inlay_pocket(
        &mut self,
        form: &InlayForm,
        tool: toolpath::Tool,
        base: usize,
        chosen: Vec<u64>,
        shapes: &[Path],
    ) -> Result<(), String> {
        // The pocket: the shapes as drawn, a flat bottom at its depth, the V-bit clearing it.
        let mut pocket = toolpath::blank_op(OpKind::VCarve, tf!("Inlay {} pocket", base), tool, form.pocket_depth, shapes.to_vec());
        (pocket.start_depth, pocket.flat_depth, pocket.clear_flat, pocket.source) = (0.0, form.pocket_depth, true, chosen);
        let size = toolpath::JobSize::new(self.work.doc.job.width(), self.work.doc.job.height(), self.work.doc.job.thickness());
        let pocket_moves = toolpath::generate(&pocket, self.work.doc.machine_on_job(), &size, None)?;
        let made = self.machining.keep_calculated(&mut self.work, vec![(pocket, std::sync::Arc::new(pocket_moves))], None);
        self.show_worked_out(made);
        Ok(())
    }

    /// The plug, with its shapes drawn beside the pocket or on a sheet of its own.
    fn make_inlay_plug(&mut self, form: &InlayForm, tool: toolpath::Tool, base: usize, shapes: &[Path]) -> Result<(), String> {
        // The plug: turned over, inside a frame, started lower by the glue gap and as deep again.
        let turned = mirrored(shapes);
        let (lo, hi) = crate::geom::bbox(&turned).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
        let frame = Path::closed(crate::geom::rect(
            [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
            hi[0] - lo[0] + 2.0 * form.margin,
            hi[1] - lo[1] + 2.0 * form.margin,
            0.0,
        ));
        if form.own_sheet {
            self.drawing.view2d.add_sheet(&mut self.work, &mut self.model3d);
        }
        let frame_id = self.work.doc.add_vector(vec![frame.clone()], Prim::Free);
        let turned_ids: Vec<u64> = turned.iter().map(|p| self.work.doc.add_vector(vec![p.clone()], Prim::Free)).collect();
        let mut plug_paths = vec![frame];
        plug_paths.extend(turned);
        let mut plug = toolpath::blank_op(OpKind::VCarve, tf!("Inlay {} plug", base), tool, form.pocket_depth, plug_paths);
        (plug.start_depth, plug.flat_depth, plug.clear_flat) = (form.gap, form.pocket_depth, true);
        plug.source = std::iter::once(frame_id).chain(turned_ids).collect();
        let size = toolpath::JobSize::new(self.work.doc.job.width(), self.work.doc.job.height(), self.work.doc.job.thickness());
        let plug_moves = toolpath::generate(&plug, self.work.doc.machine_on_job(), &size, None)?;
        let made = self.machining.keep_calculated(&mut self.work, vec![(plug, std::sync::Arc::new(plug_moves))], None);
        self.show_worked_out(made);
        Ok(())
    }

    pub(crate) fn inlay_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.machining.tp_tools.inlay.clone() else { return };
        let unit = self.work.doc.job.unit();
        let mut open = true;
        let mut make = false;
        dialog::tool_window_at(tr("V-Carve Inlay"), "vcarve-inlay", &mut open, egui::Align2::RIGHT_TOP, self.layout.beside_card(ctx)).default_width(310.0).show_fitting(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new(tr("Both halves of an inlay from the selected closed shapes: the pocket, and the plug turned over to cut from another board and glue in.")).size(12.0).color(MUTED()));
            let vbits: Vec<(usize, String)> = self.work.doc.tools.iter().enumerate().filter(|(_, t)| t.kind == ToolKind::VBit).map(|(i, t)| (i, t.label())).collect();
            let shown = vbits.iter().find(|(i, _)| *i == form.tool).map_or_else(|| tr("Choose a V-bit").to_string(), |(_, n)| n.clone());
            egui::ComboBox::from_id_salt("inlay-vbit").selected_text(shown).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
                for (i, name) in &vbits {
                    ui.selectable_value(&mut form.tool, *i, name);
                }
            });
            crate::ui::labelled(ui, tr("Pocket depth"), 110.0, &mut form.pocket_depth, 60.0, unit);
            crate::ui::labelled(ui, tr("Glue gap"), 110.0, &mut form.gap, 60.0, unit);
            crate::ui::labelled(ui, tr("Frame around"), 110.0, &mut form.margin, 60.0, unit);
            ui.label(RichText::new(tf!("The plug starts {} {} down, so that much is left under it for glue, and goes as deep as the pocket below that.", toolpath::trim(form.gap), unit)).size(11.5).color(MUTED()));
            ui.checkbox(&mut form.own_sheet, tr("The plug on a sheet of its own"));
            ui.add_space(4.0);
            if crate::ui::primary(ui, tr("Make the pocket and the plug"), 230.0).clicked() {
                make = true;
            }
        });
        form.pocket_depth = form.pocket_depth.max(0.0);
        form.gap = form.gap.max(0.0);
        form.margin = form.margin.max(0.0);
        if make {
            match self.make_inlay(&form) {
                Ok(()) => {
                    self.machining.tp_tools.inlay = None;
                    return;
                }
                Err(e) => self.work.notices.message = Some(e),
            }
        }
        self.machining.tp_tools.inlay = if open { Some(form) } else { None };
    }
}

/// The shapes turned over side to side about the middle of their box, each still a closed loop.
fn mirrored(paths: &[Path]) -> Vec<Path> {
    let Some((lo, hi)) = crate::geom::bbox(paths) else { return Vec::new() };
    let middle = (lo[0] + hi[0]) / 2.0;
    paths
        .iter()
        .map(|p| {
            let mut pts: Vec<P> = p.pts.iter().map(|q| [2.0 * middle - q[0], q[1]]).collect();
            // Turned over, a loop runs the other way round: put it back.
            pts.reverse();
            Path { pts, closed: p.closed }
        })
        .collect()
}

/// The closed shapes among those selected: their ids and their outlines.
fn inlay_shapes(work: &Work) -> (Vec<u64>, Vec<Path>) {
    let chosen: Vec<u64> = work
        .selection
        .shapes
        .iter()
        .copied()
        .filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id && v.paths.iter().any(|p| p.closed)))
        .collect();
    let shapes: Vec<Path> = work
        .doc
        .vectors
        .iter()
        .filter(|v| chosen.contains(&v.id()))
        .flat_map(|v| v.paths.iter().filter(|p| p.closed && p.pts.len() >= 3).cloned())
        .collect();
    (chosen, shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plug_is_the_shapes_turned_over_running_the_same_way_round() {
        let l = Path::closed(vec![[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [1.0, 1.0], [1.0, 4.0], [0.0, 4.0]]);
        let turned = mirrored(std::slice::from_ref(&l));
        assert_eq!(crate::geom::bbox(&turned), crate::geom::bbox(std::slice::from_ref(&l)), "in the same place");
        assert_eq!(crate::geom::signed_area(&turned[0].pts).signum(), crate::geom::signed_area(&l.pts).signum());
        // The L's upright is now on the right.
        assert!(turned[0].pts.iter().any(|p| (p[0] - 3.0).abs() < 1e-12 && (p[1] - 4.0).abs() < 1e-12));
    }
}
