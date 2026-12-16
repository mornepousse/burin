//! The screens of toolpath settings and their lists.

use super::samples;
use crate::project::Prim;
use crate::ui::drawing::bulk;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::toolpaths::tpgroups;
use crate::ui::toolpaths::tpgroups::optimized;
use crate::ui::*;
use crate::{cam, geom, model3d};
use app::{LeftForm, RightMode};

/// How one screen of the profile form's advanced settings differs from the others.
#[derive(Default)]
struct ProfileScreen {
    /// The tab of the form that shows.
    tab: usize,
    /// Cut deeper than the material.
    through: bool,
    ramp: bool,
    lead: bool,
}

pub(super) fn adaptive(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // An L-shaped pocket cleared adaptively with a quarter inch cutter.
    let shape = geom::Path::closed(vec![[2.0, 2.0], [8.0, 2.0], [8.0, 4.5], [4.5, 4.5], [4.5, 8.0], [2.0, 8.0]]);
    app.work.doc.add_vector(vec![shape.clone()], Prim::Free);
    let machine = app.work.doc.machine_on_job();
    let size = cam::toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness());
    let tool = cam::toolpath::default_tools()
        .into_iter()
        .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
        .expect("an end mill in inches");
    let mut op = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Adaptive Pocket".into(), tool, 0.25, vec![shape]);
    op.adaptive = true;
    op.ramp = true;
    op.ramp_kind = cam::toolpath::RampKind::Spiral;
    let moves = cam::toolpath::generate(&op, machine, &size, None).expect("the demo's toolpath");
    let made = app.machining.keep_calculated(&mut app.work, vec![(op, std::sync::Arc::new(moves))], None);
    app.show_worked_out(made);
    app.work.notices.message = None;
    app.work.selection.shapes.clear();
}

pub(super) fn restpocket(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // A room with a narrow slot: a 1 inch tool clears the room, a 1/8 inch one the rest.
    let shape = geom::Path::closed(vec![[2.0, 2.0], [7.0, 2.0], [7.0, 6.0], [4.8, 6.0], [4.8, 8.5], [4.2, 8.5], [4.2, 6.0], [2.0, 6.0]]);
    app.work.doc.add_vector(vec![shape.clone()], Prim::Free);
    let machine = app.work.doc.machine_on_job();
    let size = cam::toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness());
    let mut small = cam::toolpath::default_tools()
        .into_iter()
        .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
        .expect("an end mill in inches");
    small.dia = 0.125;
    small.name = "End Mill (1/8 inch)".into();
    let mut big = small.clone();
    big.dia = 1.0;
    big.name = "End Mill (1 inch)".into();
    let mut clear = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket [Clear]".into(), big.clone(), 0.25, vec![shape.clone()]);
    clear.clearance_tool = None;
    let mut rest = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket".into(), small, 0.25, vec![shape]);
    rest.clearance_tool = Some(big);
    rest.rest_only = true;
    let a = cam::toolpath::generate(&clear, machine, &size, None).expect("the demo's toolpath");
    let b = cam::toolpath::generate(&rest, machine, &size, None).expect("the demo's toolpath");
    let made = app.machining.keep_calculated(&mut app.work, vec![(clear, std::sync::Arc::new(a)), (rest, std::sync::Arc::new(b))], None);
    app.show_worked_out(made);
    app.work.notices.message = None;
    app.layout.view3d = true;
    app.preview(vec![0, 1]);
    app.model3d.view.finish_preview(&app.work.doc);
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 0f32.to_radians(), tilt: 70f32.to_radians(), zoom: 1.6, pan: egui::Vec2::ZERO, flat: false };
}

/// Three clearing steps in a room with two slots: a 1 inch tool clears the room, a 3/8 inch
/// one the wide slot, the 1/8 inch toolpath tool the narrow one; the form lists them.
pub(super) fn pocketchain(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let shape = room_with_two_slots();
    app.work.doc.add_vector(vec![shape.clone()], Prim::Free);
    let machine = app.work.doc.machine_on_job();
    let size = cam::toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness());
    let mut own = pocket_with_two_clearing_tools(shape);
    let mut ops = clearing_steps(&own);
    own.rest_only = true;
    ops.push(own.clone());
    let made: Vec<(cam::toolpath::Op, std::sync::Arc<Vec<cam::toolpath::Move>>)> = ops
        .into_iter()
        .map(|o| {
            let m = cam::toolpath::generate(&o, machine, &size, None).expect("the demo's toolpath");
            (o, std::sync::Arc::new(m))
        })
        .collect();
    let made = app.machining.keep_calculated(&mut app.work, made, None);
    app.show_worked_out(made);
    app.work.notices.message = None;
    app.layout.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.model3d.view.finish_preview(&app.work.doc);
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 0f32.to_radians(), tilt: 70f32.to_radians(), zoom: 1.6, pan: egui::Vec2::ZERO, flat: false };
    app.machining.show_advanced = true;
    app.machining.right = RightMode::Op { op: Box::new(own), editing: Some(2), tab: 0, error: None };
}

/// A room with a wide slot and a narrow one going up from it.
fn room_with_two_slots() -> geom::Path {
    geom::Path::closed(vec![
        [2.0, 2.0],
        [7.0, 2.0],
        [7.0, 6.0],
        [6.0, 6.0],
        [6.0, 8.5],
        [5.5, 8.5],
        [5.5, 6.0],
        [3.6, 6.0],
        [3.6, 8.5],
        [3.4, 8.5],
        [3.4, 6.0],
        [2.0, 6.0],
    ])
}

/// A pocket of this shape cut with a 1/8 inch end mill, cleared first by a 1 inch one, then a
/// 3/8 inch one.
fn pocket_with_two_clearing_tools(shape: geom::Path) -> cam::toolpath::Op {
    let mut small = cam::toolpath::default_tools()
        .into_iter()
        .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
        .expect("an end mill in inches");
    small.dia = 0.125;
    small.name = "End Mill (1/8 inch)".into();
    let (mut big, mut mid) = (small.clone(), small.clone());
    (big.dia, big.name, mid.dia, mid.name) = (1.0, "End Mill (1 inch)".into(), 0.375, "End Mill (3/8 inch)".into());
    let mut own = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket".into(), small, 0.25, vec![shape]);
    own.clearance_tool = Some(big.clone());
    own.more_clearance = vec![mid.clone()];
    own
}

/// One toolpath for each clearing tool of this pocket, each after the first cutting only what
/// the one before left.
fn clearing_steps(own: &cam::toolpath::Op) -> Vec<cam::toolpath::Op> {
    let chain = own.clearing_chain();
    chain
        .iter()
        .enumerate()
        .map(|(k, t)| {
            let mut o = own.clone();
            (o.clearance_tool, o.more_clearance, o.tool, o.name) =
                (None, Vec::new(), t.clone(), format!("Pocket [Clear {}: {}]", k + 1, t.name));
            if k > 0 {
                (o.rest_only, o.clearance_tool) = (true, Some(chain[k - 1].clone()));
            }
            o
        })
        .collect()
}

pub(super) fn profile(app: &mut App) {
    circle_alone(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
}

/// Holes of two sizes and a plate, the groups list open in the toolpath's form.
pub(super) fn op_shapes(app: &mut App) {
    circle_alone(app);
    for (i, c) in [[100.0, 100.0], [200.0, 100.0], [300.0, 100.0], [100.0, 300.0], [200.0, 300.0]].into_iter().enumerate() {
        let r = if i < 3 { 4.0 } else { 6.0 };
        app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    }
    let first = app.work.doc.vectors[app.work.doc.vectors.len() - 5].id();
    app.work.selection.shapes = vec![first];
    bulk::select_similar(&mut app.work, 0.01);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
}

/// A selected circle on a new job, no form on the left.
fn circle_alone(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
}

pub(super) fn screen_3d(app: &mut App) {
    circle_profiled(app);
}

pub(super) fn cut(app: &mut App) {
    circle_profiled(app);
    app.preview(vec![0]);
    app.model3d.view.finish_preview(&app.work.doc);
    app.work.doc.toolpaths[0].visible = false;
}

/// A circle on a new job with its profile toolpath calculated.
fn circle_profiled(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.calculate_op();
}

pub(super) fn allowance(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.machining.right_open = true;
    samples::circle(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    // BURIN_ALLOWANCE and BURIN_SIDE (inside, on) show the other cases.
    let wanted = std::env::var("BURIN_ALLOWANCE").ok().and_then(|v| v.parse::<f64>().ok());
    let side = std::env::var("BURIN_SIDE").unwrap_or_default();
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.allowance = wanted.unwrap_or(if app.work.doc.job.units == crate::project::Units::Mm { 0.3 } else { 0.01 });
        op.side = match side.as_str() {
            "inside" => cam::toolpath::Side::Inside,
            "on" => cam::toolpath::Side::On,
            _ => op.side,
        };
    }
}

pub(super) fn progress(app: &mut App) {
    app.new_file();
    app.confirm_job();
    samples::circle(app);
    let (send, messages) = std::sync::mpsc::channel::<toolpaths::recalc::Message>();
    let names = ["Outline 1", "Pocket 2", "Drilling 3"];
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(120));
        drop(send);
    });
    app.machining.recalc = Some(toolpaths::recalc::Running {
        total: names.len(),
        results: Vec::new(),
        current: names[1].into(),
        messages,
        stop: Default::default(),
        started: crate::platform::Instant::now() - std::time::Duration::from_secs(3),
        finish: None,
        step: None,
        shown: 0,
    });
}

pub(super) fn toolrates(app: &mut App) {
    app.new_file();
    app.confirm_job();
    samples::circle(app);
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.machining.tp_list.edit_passes = true;
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.tool.per_second = true;
    }
}

pub(super) fn ramp(app: &mut App) {
    advanced_profile(app, &ProfileScreen { ramp: true, ..Default::default() });
}

pub(super) fn leads(app: &mut App) {
    advanced_profile(app, &ProfileScreen { tab: 1, lead: true, ..Default::default() });
}

pub(super) fn order(app: &mut App) {
    advanced_profile(app, &ProfileScreen { tab: 2, ..Default::default() });
}

pub(super) fn startat(app: &mut App) {
    advanced_profile(app, &ProfileScreen { tab: 3, ..Default::default() });
}

pub(super) fn corners(app: &mut App) {
    advanced_profile(app, &ProfileScreen { tab: 4, ..Default::default() });
}

/// Tabs put by hand on the drawing, the pose going on: the orange box in the form, the banner
/// across the drawing.
pub(super) fn handtabs(app: &mut App) {
    advanced_profile(app, &ProfileScreen { tab: 99, ..Default::default() });
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.tabs = true;
        // Two tabs put on the sample circle (centre 4.3034, 5.9983, radius 1.2).
        op.tab_spots = vec![[5.5034, 5.9983], [3.1034, 5.9983]];
        op.tabs_by_hand = true;
    }
    app.machining.tp_list.placing_tabs = true;
}

pub(super) fn passes(app: &mut App) {
    advanced_profile(app, &ProfileScreen::default());
    if let RightMode::Op { op, .. } = app.machining.right.clone() {
        let mut o = (*op).clone();
        o.cut_depth = 1.0;
        o.tool.pass_depth = 0.25;
        app.machining.right = RightMode::Op { op: Box::new(o.clone()), editing: None, tab: 0, error: None };
        app.machining.tp_list.open_passes(&o);
    }
}

pub(super) fn selector(app: &mut App) {
    advanced_profile(app, &ProfileScreen::default());
    if let RightMode::Op { op, .. } = app.machining.right.clone() {
        app.machining.tp_list.open_selector(&app.work.doc, &op);
    }
}

pub(super) fn through(app: &mut App) {
    advanced_profile(app, &ProfileScreen { through: true, ..Default::default() });
    if matches!(app.machining.right, RightMode::Op { .. }) {
        let made = app.machining.confirm_depth_then_calculate(&mut app.work, &mut app.model3d);
        app.show_worked_out(made);
    }
}

/// The profile form with its advanced settings, open on a circle.
fn advanced_profile(app: &mut App, screen: &ProfileScreen) {
    app.new_file();
    app.confirm_job();
    samples::circle(app);
    app.machining.right_open = true;
    app.machining.show_advanced = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    if let RightMode::Op { tab, op, .. } = &mut app.machining.right {
        *tab = screen.tab;
        if screen.through {
            op.cut_depth = 10.0;
        }
        op.ramp = screen.ramp;
        op.lead = screen.lead;
        op.ramp_kind = cam::toolpath::RampKind::Smooth;
    }
}

/// The list of pieces beside a piece that's cut.
pub(super) fn pieces(app: &mut App) {
    drilled_piece(app, false);
}

/// The form to save a piece alone.
pub(super) fn savepiece(app: &mut App) {
    drilled_piece(app, true);
}

/// A piece whose holes are drilled, the list of pieces open; `saving` opens the form that saves it alone.
fn drilled_piece(app: &mut App, saving: bool) {
    super::sheets::piece(app);
    app.work.selection.shapes = app.work.doc.pieces().rows()[0].shapes.iter().copied().skip(1).collect();
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Drill);
    app.calculate_op();
    app.layout.view3d = false;
    app.layout.left_tab = app::LeftTab::Layers;
    app.machining.right = if saving { app::RightMode::Save } else { app::RightMode::List };
    app.machining.right_open = true;
    app.machining.machine_files.save_piece = saving.then(|| app.work.doc.pieces().rows()[0].id);
    app.work.selection.shapes.clear();
}

pub(super) fn checks(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.toolpaths[2].op.tool.flute_length = 0.05;
    app.work.doc.toolpaths[2].op.tool.feed = 0.0;
    // A tool of its own, not the list's.
    app.work.doc.toolpaths[2].op.tool.id = 0;
    app.machining.checks.open = true;
    app.machining.checks.for_save = Some(None);
}

pub(super) fn joins(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let r = app.work.doc.add_vector(vec![geom::Path::closed(vec![[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]])], Prim::Free);
    app.work.selection.shapes = vec![r];
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Pocket);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.raster = true;
        op.cut_depth = 0.1;
        op.profile_pass = cam::toolpath::ProfilePass::None;
    }
    app.calculate_op();
    app.work.selection.shapes.clear();
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 20f32.to_radians(), tilt: 50f32.to_radians(), zoom: 6.0, pan: egui::vec2(-900.0, 300.0), flat: false };
}

pub(super) fn missinglayers(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    let mut op = app.work.doc.toolpaths[0].op.clone();
    op.name = "Rough cut".into();
    op.selector = None;
    op.paths.clear();
    op.source.clear();
    app.machining.tp_tools.template_waiting = Some(toolpaths::templates::Waiting {
        items: vec![toolpaths::templates::Item { op, layer: Some("Outlines".into()), selector_layers: Vec::new() }],
        missing: vec!["Outlines".into()],
    });
}

pub(super) fn tpgroups(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.layout.persona = app::Persona::Machining;
    app.machining.right_open = true;
    app.machining.right = RightMode::List;
    // Two copies of the first toolpath, the others hidden: a group holds one tool's toolpaths.
    let first = app.work.doc.toolpaths[0].clone();
    for (k, t) in app.work.doc.toolpaths.iter_mut().enumerate() {
        t.visible = k == 0;
    }
    let mut copy = first;
    copy.op.name = format!("{} (2)", copy.op.name);
    app.work.doc.toolpaths.insert(1, copy);
    tpgroups::group_visible_toolpaths(&mut app.work);
    if let Some(g) = app.work.doc.toolpaths.iter().find_map(|t| t.group.clone()) {
        optimized::set_group_optimized(&mut app.work, &g, true);
    }
    app.machining.time_open = std::env::var_os("BURIN_TIME").is_some();
}

pub(super) fn toolpatharray(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.machining.tp_tools.open_array_form(&app.work.doc);
}

/// 3D finishing with a larger ball nose first: its form lists the tools.
pub(super) fn finishchain(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.layout.set_persona(&mut app.drawing, &mut app.machining, app::Persona::Machining);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Finish3D);
    let big = app.work.doc.tools.iter().find(|t| t.kind == model3d::relief::ToolKind::BallNose).cloned();
    if let (RightMode::Op { op, .. }, Some(mut big)) = (&mut app.machining.right, big) {
        big.dia = op.tool.dia * 4.0;
        big.name = format!("Ball Nose ({} inch)", cam::toolpath::trim(big.dia));
        let mut mid = big.clone();
        mid.dia = op.tool.dia * 2.0;
        mid.name = format!("Ball Nose ({} inch)", cam::toolpath::trim(mid.dia));
        op.clearance_tool = Some(big);
        op.more_clearance = vec![mid];
    }
}

/// The V-carve inlay's window, the sample's circle selected.
pub(super) fn inlay(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.selection.shapes =
        app.work.doc.vectors.iter().filter(|v| matches!(v.prim(), Prim::Circle { .. })).map(|v| v.id()).take(1).collect();
    app.machining.tp_tools.open_inlay(&app.work.doc);
}

pub(super) fn merge(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.machining.tp_tools.open_merge_form(&app.work.doc);
}

pub(super) fn grouped(app: &mut App) {
    app.load_sample();
    app.work.selection.shapes = app.work.doc.vectors.iter().take(2).map(|v| v.id()).collect();
    groups::group_selected(&mut app.work, &mut app.drawing.rules);
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
}

/// A pocket cleared in rows, the second pass across and a pass round the wall: the drawing's rows,
/// the angle and the allowance.
pub(super) fn pocketraster(app: &mut App) {
    plain_op(app, cam::toolpath::OpKind::Pocket);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.raster = true;
        op.raster_angle = 30.0;
        op.raster_second = true;
        op.profile_pass = cam::toolpath::ProfilePass::Last;
        op.ramp = true;
    }
}

/// A drilling with pecks, backing up to the start, and a pause at the bottom.
pub(super) fn drillpeck(app: &mut App) {
    plain_op(app, cam::toolpath::OpKind::Drill);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.peck = true;
        op.cut_depth = 1.0;
        op.tool.pass_depth = 0.25;
        op.retract_to_start = false;
        op.retract_gap = 0.05;
        op.dwell = 0.5;
    }
}

/// An engraving filled with hatching, crossed.
pub(super) fn engravefill(app: &mut App) {
    plain_op(app, cam::toolpath::OpKind::Engrave);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.fill = true;
        op.hatch = true;
        op.cross_hatch = true;
        op.stepover = 0.05;
    }
}

/// The form of a kind of cut, started on the sample circle with every option shown.
fn plain_op(app: &mut App, kind: cam::toolpath::OpKind) {
    app.new_file();
    app.confirm_job();
    samples::circle(app);
    app.machining.right_open = true;
    app.machining.show_advanced = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, kind);
}

/// A pocket cleared adaptively: the first ring drawn as loops.
pub(super) fn pocketadaptive(app: &mut App) {
    plain_op(app, cam::toolpath::OpKind::Pocket);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.adaptive = true;
    }
}
