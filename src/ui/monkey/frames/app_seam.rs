//! The only place where the recording touches `App`: what it reads of it (`read`), how it sets it
//! up (`set_up`), and where things are on its drawing. When `App`'s fields are renamed or moved,
//! this file is the one to follow.

use super::print::project_print;
use crate::geom::{circle, rect, Path};
use crate::project::constraints::Kind;
use crate::project::{Elem, Prim};
use crate::ui::app::{App, LeftForm, Persona, Quality3d, RightMode, Tiling, Xform};
use crate::ui::drawing::types::Drag;
use crate::ui::states::open_state;
use egui::{Pos2, Rect};

/// How a run starts.
#[derive(Clone, Copy)]
pub(super) struct Start {
    /// A screen of src/ui/states/, or one of those of `set_up`.
    pub(super) screen: &'static str,
    pub(super) persona: Persona,
    /// Toolpaths are worked out away from the window, as in the real program.
    pub(super) background: bool,
    /// ... but one a frame, as in a browser.
    pub(super) one_thread: bool,
}

impl Start {
    pub(super) const fn on(screen: &'static str) -> Start {
        Start { screen, persona: Persona::Both, background: false, one_thread: false }
    }

    pub(super) const fn with(self, persona: Persona) -> Start {
        Start { persona, ..self }
    }

    pub(super) const fn in_background(self, one_thread: bool) -> Start {
        Start { background: true, one_thread, ..self }
    }
}

/// What a frame leaves behind, by name.
pub(super) fn read(a: &App) -> Vec<(&'static str, String)> {
    let left = match &a.drawing.in_hand.form {
        LeftForm::None => "none".to_string(),
        LeftForm::Job { first, .. } => if *first { "Job(new)" } else { "Job" }.to_string(),
        LeftForm::Draw(f) => format!("Draw({:?}{})", f.kind, if f.editing.is_some() { " editing" } else { "" }),
        LeftForm::Xform(f) => format!("Xform({:?})", f.kind),
        LeftForm::Shape(_) => "Shape".to_string(),
        LeftForm::Trace(_) => "Trace".to_string(),
        LeftForm::Relief(_) => "Relief".to_string(),
    };
    let right = match &a.machining.right {
        RightMode::List => "List".to_string(),
        RightMode::Op { op, editing, error, .. } => format!("Op({:?} {editing:?}{})", op.kind, error.as_ref().map_or("", |_| " refused")),
        RightMode::Preview => "Preview".to_string(),
        RightMode::Material(_) => "Material".to_string(),
        RightMode::Save => "Save".to_string(),
        RightMode::Machines => "Machines".to_string(),
    };
    let open = |open: bool| if open { "" } else { " shut" };
    let view = match a.layout.tiled {
        None => "",
        Some(Tiling::SideBySide) => " side by side",
        Some(Tiling::Stacked) => " stacked",
    };
    vec![
        ("screen", format!("{:?} {:?}", a.layout.screen, a.layout.persona)),
        ("left", format!("{left}{}", open(a.layout.left_open))),
        ("right", format!("{right}{}", open(a.machining.right_open))),
        ("tab", format!("{:?}", a.layout.left_tab)),
        ("tool", format!("{:?}", a.drawing.in_hand.tool)),
        ("view", format!("{}{view}", if a.layout.view3d { "3D" } else { "2D" })),
        ("shapes", format!("{:?}", a.work.selection.shapes)),
        ("toolpath", a.work.selection.toolpath.map_or("none".into(), |i| i.to_string())),
        ("component", a.work.selection.component.map_or("none".into(), |i| i.to_string())),
        ("handles", format!("{:?}", a.work.selection.handles_on.as_ref().map(Vec::len))),
        ("dragging", (!matches!(a.drawing.view2d.drag, Drag::None)).to_string()),
        ("leaving", format!("{:?}", a.files.leave)),
        ("copied", a.clipboard.held().to_string()),
        ("behind", a.machining.stale.behind.len().to_string()),
        ("working", a.machining.recalc.is_some().to_string()),
        ("picked", a.drawing.rules.picks.len().to_string()),
        ("rule", format!("{:?}", a.drawing.rules.selected)),
        ("issues", a.drawing.check.found().len().to_string()),
        ("envelope", a.drawing.distort.envelope.is_some().to_string()),
        ("soon", format!("{:?}", a.shape_forms.busy_apply)),
        ("model", if a.work.model_dirty { "old" } else { "made" }.to_string()),
        (
            "carved",
            format!("{} at {} {}", a.model3d.view.carve.sim.is_some(), a.model3d.view.carve.anim.at, a.model3d.view.carve.anim.step),
        ),
        ("from", format!("{:.0?} to {:.0?}", a.drawing.view2d.camera.to_screen([0.0, 0.0]), a.drawing.view2d.camera.to_screen([1.0, 1.0]))),
        ("status", format!("{:?}", a.work.notices.status)),
        ("message", format!("{:?}", a.work.notices.message)),
        ("undo", format!("{}/{}", a.work.undo.len(), a.work.redo.len())),
        ("dirty", a.work.dirty.to_string()),
        ("project", project_print(&a.work.doc)),
    ]
}

/// Puts the program where a run starts.
pub(super) fn set_up(a: &mut App, start: Start) {
    *a = App::for_tests();
    match start.screen {
        "start" => {}
        "shapes" => shapes(a),
        "dimension refused" => dimension_refused(a),
        "rule chosen" => {
            measured_line(a, "{a}", false);
            a.start_xform(Xform::Constraints);
            a.drawing.rules.selected = Some(0);
        }
        "copies refused" => copies_refused(a, "{a}"),
        "copies of a broken sum" => copies_refused(a, "4/({a}-5)"),
        "sample" => {
            open_state(a, "");
            a.load_sample();
            (a.machining.right, a.layout.view3d) = (RightMode::List, false);
        }
        name => open_state(a, name),
    }
    // The 3D pictures aren't recorded: quick ones will do.
    a.model3d.view.surface.quality = Quality3d::Light;
    a.layout.persona = start.persona;
    a.machining.right_open |= matches!(start.screen, "shapes" | "sample");
    a.machining.background_recalc = start.background;
    a.machining.one_thread = start.one_thread;
}

/// Where a point of the job is on the screen.
pub(super) fn on_screen(a: &App, at: [f64; 2]) -> Pos2 {
    a.drawing.view2d.camera.to_screen(at)
}

/// Where the drawing is on the screen.
pub(super) fn drawing(a: &App) -> Rect {
    a.drawing.view2d.camera.rect
}

/// Whether toolpaths are being worked out.
pub(super) fn busy(a: &App) -> bool {
    a.machining.recalc.is_some()
}

/// A job of 10 by 10 inches with a few shapes, the first two selected.
fn shapes(a: &mut App) {
    open_state(a, "");
    a.new_file();
    a.drawing.in_hand.form = LeftForm::None;
    a.drawing.view2d.snap = false;
    let round = |c, r| (vec![Path::closed(circle(c, r))], Prim::Circle { c, r });
    let mut ids = Vec::new();
    for (paths, prim) in [
        (vec![Path::closed(rect([3.0, 3.0], 2.0, 1.5, 0.0))], Prim::Rect { c: [3.0, 3.0], w: 2.0, h: 1.5, corner: 0.0 }),
        round([7.0, 3.0], 0.8),
        round([3.0, 7.0], 0.5),
        (vec![Path::open(vec![[5.0, 5.0], [9.0, 5.0]])], Prim::Free),
        (vec![Path::open(vec![[7.0, 4.5], [7.0, 8.0], [9.0, 8.0]])], Prim::Free),
    ] {
        ids.push(a.work.doc.add_vector(paths, prim));
    }
    a.work.selection.shapes = ids[..2].to_vec();
}

/// A line whose length is the sum `sum` of the variable `a` (4), both its ends held when `held`:
/// no other length can be met then.
fn measured_line(a: &mut App, sum: &str, held: bool) -> u64 {
    open_state(a, "");
    a.new_file();
    a.drawing.in_hand.form = LeftForm::None;
    let _ = a.set_variables(vec![crate::formula::Variable { name: "a".into(), value: 4.0 }]);
    let v = a.work.doc.add_vector(vec![Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    a.add_constraint(Kind::Distance, vec![Elem::Seg { v, path: 0, seg: 0 }]);
    if let Some(c) = a.work.doc.constraints.last_mut() {
        c.formula = sum.into();
    }
    if held {
        a.add_constraint(Kind::Fixed, vec![Elem::Node { v, path: 0, node: 0 }]);
        a.add_constraint(Kind::Fixed, vec![Elem::Node { v, path: 0, node: 1 }]);
    }
    a.work.selection.shapes = vec![v];
    v
}

/// The variables' window, about to ask for a length that can't be: it undoes what it began.
fn dimension_refused(a: &mut App) {
    measured_line(a, "{a}", true);
    let as_they_are = a.work.doc.variables.clone();
    a.work.doc.variables[0].value = 7.0;
    a.open_variables();
    a.work.doc.variables = as_they_are;
}

/// Copy with Variables, about to make copies whose length is that sum: it undoes what it began.
fn copies_refused(a: &mut App, sum: &str) {
    measured_line(a, sum, sum == "{a}");
    a.open_var_copy();
    if let Some(f) = a.shape_windows.var_copy.as_mut() {
        f.copies.steps = vec![("a".into(), 1.0)];
    }
}
