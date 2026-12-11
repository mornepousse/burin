//! No-go zones: places on the machine's table (clamps, fixtures, a jig) that fast moves must go
//! round, as the person asked. Kept with the job as closed outlines in its coordinates. A fast
//! move whose way crosses one goes round it instead, at the same height, the tool's radius and a
//! gap clear of it, by the shorter side; the machine file, the time and the 3D view all show that
//! way. Cutting inside a zone is pointed out by the checks before cutting.

use crate::geom::Path;
use crate::i18n::tr;
use crate::project::toolpaths::crossing;
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::drawing::canvas::View2dState;
use egui::RichText;

/// Makes the selected closed shapes no-go zones, in place of any there were.
fn zones_from_selection(work: &mut Work) {
    let paths: Vec<Path> = work.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).collect();
    if paths.is_empty() {
        work.notices.status = tr("Select closed shapes first: the outlines of the clamps or fixtures.").into();
        return;
    }
    work.checkpoint();
    work.notices.status = tn!(paths.len(), "{} no-go zone.", "{} no-go zones.", paths.len());
    work.doc.no_go = paths;
}

impl App {
    pub(crate) fn no_go_window(&mut self, ctx: &egui::Context) {
        if !self.machining.no_go_open {
            return;
        }
        let mut open = true;
        let unit = self.work.doc.job.unit();
        dialog::tool_window_at(tr("No-go zones"), "no-go-zones", &mut open, egui::Align2::RIGHT_TOP, self.layout.beside_card(ctx)).default_width(300.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new(tr("Places on the table the machine must keep away from on its fast moves: clamps, fixtures, a jig. Fast moves go round them, the tool's radius and the gap clear.")).size(12.0).color(crate::ui::theme::MUTED()));
            let n = self.work.doc.no_go.len();
            ui.label(RichText::new(if n == 0 { tr("No zone yet.").to_string() } else { tn!(n, "{} zone.", "{} zones.", n) }).strong());
            if crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Select, tr("Use the selected closed shapes")).clicked() {
                zones_from_selection(&mut self.work);
            }
            let mut gap = self.work.doc.no_go_gap;
            if crate::ui::labelled(ui, tr("Gap"), 60.0, &mut gap, 60.0, unit) {
                self.work.checkpoint();
                self.work.doc.no_go_gap = gap.max(0.0);
            }
            if n > 0 && crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Trash, tr("Remove the zones")).clicked() {
                self.work.checkpoint();
                self.work.doc.no_go.clear();
            }
            ui.label(RichText::new(tr("Shown in red on the drawing. Cutting inside one is pointed out before saving.")).size(11.5).color(crate::ui::theme::MUTED()));
        });
        self.machining.no_go_open = open;
    }
}

impl View2dState {
    /// The zones on the 2D drawing: a red outline and a light fill.
    pub(crate) fn paint_zones(&self, doc: &Doc, painter: &egui::Painter) {
        let red = egui::Color32::from_rgb(220, 60, 60);
        for z in &doc.no_go {
            let pts: Vec<egui::Pos2> = z.pts.iter().map(|p| self.to_screen(*p)).collect();
            if pts.len() < 3 {
                continue;
            }
            let mut ring = pts.clone();
            ring.push(pts[0]);
            painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, red)));
            // Hatched rather than filled: a concave outline can't be filled as one shape.
            let (lo, hi) = pts.iter().fold((pts[0], pts[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let mut x = lo.x - (hi.y - lo.y);
            while x < hi.x {
                let (a, b) = (egui::pos2(x, hi.y), egui::pos2(x + (hi.y - lo.y), lo.y));
                // The bits of the hatch line inside the zone.
                let mut ts: Vec<f32> = (0..pts.len())
                    .filter_map(|i| {
                        let (c, d) = (pts[i], pts[(i + 1) % pts.len()]);
                        crossing([a.x as f64, a.y as f64], [b.x as f64, b.y as f64], [c.x as f64, c.y as f64], [d.x as f64, d.y as f64])
                            .map(|t| t as f32)
                    })
                    .collect();
                ts.sort_by(f32::total_cmp);
                for pair in ts.as_chunks::<2>().0 {
                    painter.line_segment([a + (b - a) * pair[0], a + (b - a) * pair[1]], egui::Stroke::new(1.0, red.gamma_multiply(0.6)));
                }
                x += 8.0;
            }
        }
    }
}
