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
            self.work.doc.job.set_width(600.0);
            self.work.doc.job.set_height(400.0);
            self.work.doc.job.set_thickness(18.0);
        }
        // The material of the last new job.
        if let Some(saved) = saved_new_job() {
            if saved.units != self.work.doc.job.units {
                self.work.doc.set_units(saved.units);
            }
            saved.apply(&mut self.work.doc.job);
        }
        // The heights last set, rather than the first ones again.
        crate::ui::app_state::use_remembered_heights(&mut self.work.doc);
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.drawing.in_hand.form = LeftForm::Job { backup: None, first: true };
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
        self.model3d.view.surface.job = None;
        self.work.undo.clear();
        self.work.redo.clear();
        self.work.selection.shapes.clear();
        self.work.selection.toolpath = None;
        self.work.selection.component = None;
        self.model3d.view.carve.sim = None;
        self.model3d.view.carve.undo = None;
        self.model3d.view.carve.anim = Anim::default();
        self.work.model = None;
        self.work.model_dirty = true;
        self.layout.view3d = false;
        self.machining.right = RightMode::List;
        self.layout.left_tab = LeftTab::Drawing;
        self.drawing.in_hand.form = LeftForm::None;
        self.drawing.in_hand.tool = Tool2::Select;
        // Fitted again even when the window hasn't changed size: another job opened in it.
        self.drawing.view2d.camera.auto_fit = true;
        self.drawing.view2d.camera.rect = egui::Rect::NOTHING;
        self.work.path = None;
        self.files.came_from = None;
        self.work.dirty = false;
        self.drawing.measure.line = None;
        self.drawing.distort.envelope = None;
        self.drawing.pictures.trace_preview = Arc::new(Vec::new());
        self.drawing.pictures.active = 0;
        self.model3d.view.bump_surface();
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
        self.model3d.add_component(&mut self.work, &mut self.layout, flat);
        self.work.selection.shapes = vec![disc];
        self.model3d.add_component(
            &mut self.work,
            &mut self.layout,
            ShapeForm {
                profile: Profile::Round,
                height: 0.28,
                base: 0.0,
                combine: Combine::Add,
                shaping: Default::default(),
                editing: None,
            },
        );
        self.model3d.refresh_model(&mut self.work);
        self.machining.start_op(&mut self.work, &mut self.drawing.pictures, OpKind::Finish3D);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            op.boundary = toolpath::Boundary::Material;
            op.raster = true;
        }
        self.calculate_op();
        self.work.selection.shapes = vec![word];
        self.machining.start_op(&mut self.work, &mut self.drawing.pictures, OpKind::VCarve);
        if let RightMode::Op { op, .. } = &mut self.machining.right {
            op.project = true;
        }
        self.calculate_op();
        self.work.selection.shapes = vec![border];
        self.machining.start_op(&mut self.work, &mut self.drawing.pictures, OpKind::Profile);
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
            self.model3d.refresh_model(&mut self.work);
            self.model3d.view.bump_surface();
        }
    }
}
