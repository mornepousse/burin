//! Models to start from on the start screen: a name plaque, a coaster and a small box, each drawn
//! and with its toolpaths worked out, in millimetres, ready to change. Burin's own.

use crate::cam::toolpath::OpKind;
use crate::fonts::TextStyle;
use crate::geom::{self, Path};
use crate::project::{Doc, Prim, Units};
use crate::ui::app::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Starter {
    Plaque,
    Coaster,
    BoxPanels,
}

impl Starter {
    pub(super) const ALL: [Starter; 3] = [Starter::Plaque, Starter::Coaster, Starter::BoxPanels];

    pub(super) fn name(self) -> &'static str {
        match self {
            Starter::Plaque => crate::i18n::tr("Name plaque"),
            Starter::Coaster => crate::i18n::tr("Coaster"),
            Starter::BoxPanels => crate::i18n::tr("Small box"),
        }
    }
}

impl App {
    /// A fresh job in millimetres of this size.
    fn starter_job(&mut self, w: f64, h: f64, thickness: f64) {
        self.work.doc = Doc::default();
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.work.doc.set_units(Units::Mm);
        crate::ui::app_state::use_remembered_heights(&mut self.work.doc);
        self.work.doc.job.set_width(w);
        self.work.doc.job.set_height(h);
        self.work.doc.job.set_thickness(thickness);
    }

    /// Works out a toolpath of this kind for these shapes, with cut-out tabs when asked.
    fn starter_toolpath(&mut self, shapes: Vec<u64>, kind: OpKind, depth: Option<f64>, tabs: bool) {
        self.work.selection.shapes = shapes;
        self.machining.start_op(&mut self.work, &mut self.drawing.pictures, kind);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            if let Some(d) = depth {
                op.cut_depth = d;
            }
            op.tabs = tabs;
        }
        self.calculate_op();
    }

    pub(super) fn load_starter(&mut self, which: Starter) {
        match which {
            Starter::Plaque => self.plaque_starter(),
            Starter::Coaster => self.coaster_starter(),
            Starter::BoxPanels => self.box_starter(),
        }
        self.work.selection.shapes.clear();
        self.work.selection.toolpath = Some(0);
        // Opened on its drawing, its toolpaths listed.
        self.machining.right = RightMode::List;
        self.layout.view3d = false;
        // A new start: nothing of the project before can be undone or redone into it.
        self.work.undo.clear();
        self.work.redo.clear();
        self.work.dirty = false;
        self.drawing.view2d.camera.auto_fit = true;
    }

    /// A name plaque: a word and a border carved with a V bit, then cut out.
    fn plaque_starter(&mut self) {
        self.starter_job(200.0, 80.0, 12.0);
        let outline = self.work.doc.add_vector(
            vec![Path::closed(geom::rect([100.0, 40.0], 192.0, 72.0, 10.0))],
            Prim::Rect { c: [100.0, 40.0], w: 192.0, h: 72.0, corner: 10.0 },
        );
        let border = self.work.doc.add_vector(
            vec![Path::closed(geom::rect([100.0, 40.0], 176.0, 56.0, 6.0))],
            Prim::Rect { c: [100.0, 40.0], w: 176.0, h: 56.0, corner: 6.0 },
        );
        // The word in the middle of the plaque: measured where it would start, then written there.
        let style: TextStyle = Default::default();
        let trial = Prim::Text { at: [0.0, 0.0], height: 28.0, text: "Burin".into(), style: style.clone() };
        let at =
            geom::bbox(trial.paths().iter()).map_or([40.0, 26.0], |(lo, hi)| [100.0 - (lo[0] + hi[0]) / 2.0, 40.0 - (lo[1] + hi[1]) / 2.0]);
        let text = Prim::Text { at, height: 28.0, text: "Burin".into(), style };
        let word = self.work.doc.add_vector(text.paths(), text);
        self.starter_toolpath(vec![border, word], OpKind::VCarve, None, false);
        self.starter_toolpath(vec![outline], OpKind::Profile, Some(12.5), true);
    }

    /// A coaster: a round dish pocketed, then cut out.
    fn coaster_starter(&mut self) {
        self.starter_job(100.0, 100.0, 8.0);
        let rim = self.work.doc.add_vector(vec![Path::closed(geom::circle([50.0, 50.0], 46.0))], Prim::Circle { c: [50.0, 50.0], r: 46.0 });
        let dish =
            self.work.doc.add_vector(vec![Path::closed(geom::circle([50.0, 50.0], 38.0))], Prim::Circle { c: [50.0, 50.0], r: 38.0 });
        self.starter_toolpath(vec![dish], OpKind::Pocket, Some(2.0), false);
        self.starter_toolpath(vec![rim], OpKind::Profile, Some(8.5), true);
    }

    /// The five panels of a small box, cut out of one board.
    fn box_starter(&mut self) {
        self.starter_job(300.0, 200.0, 6.0);
        // The bottom, two sides and two ends, laid out 12 mm apart: room for the cutter between.
        let panels = [
            ([75.0, 145.0], 130.0, 90.0),
            ([217.0, 165.0], 130.0, 50.0),
            ([217.0, 103.0], 130.0, 50.0),
            ([55.0, 40.0], 90.0, 50.0),
            ([157.0, 40.0], 90.0, 50.0),
        ];
        let ids: Vec<u64> = panels
            .iter()
            .map(|(c, w, h)| {
                self.work.doc.add_vector(vec![Path::closed(geom::rect(*c, *w, *h, 0.0))], Prim::Rect { c: *c, w: *w, h: *h, corner: 0.0 })
            })
            .collect();
        self.starter_toolpath(ids, OpKind::Profile, Some(6.5), true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_starter_has_its_shapes_and_toolpaths_ready() {
        for which in Starter::ALL {
            let mut app = App::for_tests();
            app.load_starter(which);
            assert_eq!(app.work.doc.job.units, Units::Mm, "{which:?}");
            assert!(!app.work.doc.vectors.is_empty(), "{which:?}");
            assert!(
                !app.work.doc.toolpaths.is_empty() && app.work.doc.toolpaths.iter().all(|t| !t.moves().is_empty()),
                "{which:?}: {:?}",
                app.work.doc.toolpaths.iter().map(|t| (t.op.name.clone(), t.moves().len())).collect::<Vec<_>>()
            );
            assert!(app.work.doc.follow_tasks().is_empty(), "{which:?}: no toolpath is behind its shapes");
            // Shapes side by side leave room between them for the widest cutter, so no two pieces
            // come out joined; shapes inside others (letters on a plaque) aren't side by side.
            let widest = app.work.doc.toolpaths.iter().map(|t| t.op.tool.dia).fold(0.0, f64::max);
            let boxes: Vec<_> = app.work.doc.vectors.iter().filter_map(|v| geom::bbox(v.paths.iter())).collect();
            for (i, a) in boxes.iter().enumerate() {
                for b in &boxes[i + 1..] {
                    let inside = |a: &(geom::P, geom::P), b: &(geom::P, geom::P)| {
                        a.0[0] <= b.0[0] && a.0[1] <= b.0[1] && a.1[0] >= b.1[0] && a.1[1] >= b.1[1]
                    };
                    let apart = (b.0[0] - a.1[0]).max(a.0[0] - b.1[0]).max(b.0[1] - a.1[1]).max(a.0[1] - b.1[1]);
                    assert!(
                        inside(a, b) || inside(b, a) || apart > widest,
                        "{which:?}: {a:?} and {b:?} are {apart} apart, the cutter {widest} wide"
                    );
                }
            }
            // Everything on the material.
            let (lo, hi) = geom::bbox(app.work.doc.vectors.iter().flat_map(|v| v.paths.iter())).unwrap();
            assert!(
                lo[0] >= 0.0 && lo[1] >= 0.0 && hi[0] <= app.work.doc.job.width() && hi[1] <= app.work.doc.job.height(),
                "{which:?}: {lo:?} {hi:?}"
            );
        }
    }
}
