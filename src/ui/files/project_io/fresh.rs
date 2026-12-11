//! Starting afresh: a new project, the state the window goes back to, and the sample project.

use crate::cam::toolpath::{self, OpKind};
use crate::geom::{self, Path};
use crate::model3d::relief::{Combine, Profile};
use crate::project::{Doc, Prim, Units};
use crate::ui::app::*;
use std::sync::Arc;

impl App {
    pub(crate) fn new_file(&mut self) {
        self.work.doc = Doc::default();
        // This computer's own tool list, when one is kept.
        if let Some((tools, groups)) = saved_tools() {
            (self.work.doc.tools, self.work.doc.tool_groups) = (tools, groups);
        }
        if self.files.metric_by_default {
            self.work.doc.set_units(Units::Mm);
            (self.work.doc.job.width, self.work.doc.job.height, self.work.doc.job.thickness) = (600.0, 400.0, 18.0);
        }
        // The material of the last new job.
        if let Some(saved) = saved_new_job() {
            if saved.units != self.work.doc.job.units {
                self.work.doc.set_units(saved.units);
            }
            saved.apply(&mut self.work.doc.job);
        }
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.drawing.left = LeftForm::Job { backup: None, first: true };
        self.work.notices.status = crate::i18n::tr("Ready").into();
    }

    pub(crate) fn reset_state(&mut self) {
        self.work.selection.handles_on = None;
        self.work.selection.adjust_piece = false;
        self.shape_windows.missing_fonts = None;
        self.machining.stale.ask = false;
        self.machining.stale.all = false;
        self.machining.recalc = None;
        self.files.import_notice.clear();
        self.model3d.surface.job = None;
        self.work.undo.clear();
        self.work.redo.clear();
        self.work.selection.shapes.clear();
        self.work.selection.toolpath = None;
        self.work.selection.component = None;
        self.model3d.carve.sim = None;
        self.model3d.carve.undo = None;
        self.model3d.carve.anim = Anim::default();
        self.work.model = None;
        self.work.model_dirty = true;
        self.layout.view3d = false;
        self.machining.right = RightMode::List;
        self.layout.left_tab = LeftTab::Drawing;
        self.drawing.left = LeftForm::None;
        self.drawing.tool = Tool2::Select;
        // Fitted again even when the window hasn't changed size: another job opened in it.
        self.drawing.view2d.auto_fit = true;
        self.drawing.view2d.rect = egui::Rect::NOTHING;
        self.work.path = None;
        self.work.dirty = false;
        self.drawing.measure.line = None;
        self.drawing.envelope = None;
        self.drawing.pictures.trace_preview = Arc::new(Vec::new());
        self.drawing.pictures.active = 0;
        self.bump_surface();
    }

    /// The 3D view's choices that are kept between sessions.
    pub(crate) fn view_prefs(&self) -> crate::ui::model::viewprefs::ViewPrefs {
        crate::ui::model::viewprefs::ViewPrefs {
            draw_origin: self.layout.shown.origin,
            draw_block: self.layout.shown.block,
            shaded_background: self.layout.shown.shaded_background,
            flat: self.layout.shown.flat,
            drawing3d: self.layout.shown.drawing3d,
            live_help: self.layout.shown.live_help,
        }
    }

    pub(crate) fn bump_surface(&mut self) {
        self.model3d.surface.rev += 1;
    }

    /// A small finished project: a plaque with raised shapes, ready to preview.
    pub(crate) fn load_sample(&mut self) {
        self.work.doc = Doc::default();
        self.reset_state();
        self.layout.screen = Screen::Work;
        let border = self.work.doc.add_vector(
            vec![Path::closed(geom::rect([5.0, 5.0], 9.0, 9.0, 0.6))],
            Prim::Rect { c: [5.0, 5.0], w: 9.0, h: 9.0, corner: 0.6 },
        );
        let disc = self.work.doc.add_vector(vec![Path::closed(geom::circle([5.0, 6.0], 2.2))], Prim::Circle { c: [5.0, 6.0], r: 2.2 });
        let text = Prim::Text { at: [2.2, 1.6], height: 1.1, text: "Burin".into(), style: Default::default() };
        let word = self.work.doc.add_vector(text.paths(), text);
        let flat =
            ShapeForm { profile: Profile::Flat, height: 0.1, base: 0.0, combine: Combine::Add, shaping: Default::default(), editing: None };
        self.work.selection.shapes = vec![border];
        self.add_component(flat);
        self.work.selection.shapes = vec![disc];
        self.add_component(ShapeForm {
            profile: Profile::Round,
            height: 0.28,
            base: 0.0,
            combine: Combine::Add,
            shaping: Default::default(),
            editing: None,
        });
        self.refresh_model();
        self.start_op(OpKind::Finish3D);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            op.boundary = toolpath::Boundary::Material;
            op.raster = true;
        }
        self.calculate_op();
        self.work.selection.shapes = vec![word];
        self.start_op(OpKind::VCarve);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            op.project = true;
        }
        self.calculate_op();
        self.work.selection.shapes = vec![border];
        self.start_op(OpKind::Profile);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            op.tabs = true;
        }
        self.calculate_op();
        self.work.selection.shapes.clear();
        self.work.selection.toolpath = Some(0);
        // A new start: nothing of the project before can be undone or redone into it.
        self.work.undo.clear();
        self.work.redo.clear();
        self.work.dirty = false;
        if self.files.metric_by_default {
            self.work.doc.set_units(Units::Mm);
            self.refresh_model();
            self.bump_surface();
        }
    }
}
