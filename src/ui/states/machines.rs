//! The screens of tools, machines, post processors, templates and the command palette.

use super::samples;
use crate::cam;
use crate::ui::*;
use app::{LeftForm, RightMode};

/// The text of a small post processor, as its file holds it, for the screen that lists them.
const SAMPLE_POST_PROCESSOR: &str = "POST_NAME = \"Router G-code (mm) (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nSUBSTITUTE = \"([91])[93]\"\nVAR X_POSITION = [X|C| X|1.3]\nbegin HEADER\n\"G21 [UNKNOWN_FIELD]\"\nbegin RAPID_MOVE\n\"G0[X]\"\nbegin FEED_MOVE\n\"G1[X]\"\n";

pub(super) fn tools(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.machining.tool_list.open_tool_list(&app.work.doc, Some(0));
    // A link in the first tool's notes, shown under them.
    if let Some(tools) = app.machining.tool_list.edit.as_mut() {
        if let Some(t) = tools.get_mut(app.machining.tool_list.index) {
            t.notes = "Bought at https://example.com/end-mills".into();
        }
    }
}

/// The models to start from.
pub(super) fn plaque(app: &mut App) {
    app.load_starter(starters::Starter::Plaque);
}

pub(super) fn coaster(app: &mut App) {
    app.load_starter(starters::Starter::Coaster);
}

pub(super) fn box_screen(app: &mut App) {
    app.load_starter(starters::Starter::BoxPanels);
}

/// The command search open, a word typed.
pub(super) fn palette(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.help.palette.open = true;
    app.help.palette.query = "po".into();
}

pub(super) fn toolgroups(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.machining.tool_list.open_tool_list(&app.work.doc, Some(0));
    app.machining.tool_list.groups_edit = vec!["Roughing/Big".into(), "Finishing".into()];
    if let Some(tools) = app.machining.tool_list.edit.as_mut() {
        tools[2].group = "Roughing/Big".into();
        tools[1].group = "Roughing".into();
    }
    app.machining.tool_list.group_picked = Some("Roughing/Big".into());
}

pub(super) fn modeling(app: &mut App) {
    circle_beside_panel(app);
    app.layout.left_tab = app::LeftTab::Modeling;
}

pub(super) fn clipart(app: &mut App) {
    circle_beside_panel(app);
    app.layout.left_tab = app::LeftTab::Clipart;
}

pub(super) fn layers(app: &mut App) {
    circle_beside_panel(app);
    app.layout.left_tab = app::LeftTab::Layers;
}

pub(super) fn material(app: &mut App) {
    circle_beside_panel(app);
    app.machining.right = RightMode::Material(Box::new(app.work.doc.clone()));
}

pub(super) fn pocket(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Pocket);
}

pub(super) fn vcarve(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::VCarve);
}

/// A V-carve with a flat bottom and a flat cutter to clear it, the flats gone over in rows.
pub(super) fn vcarveflats(app: &mut App) {
    vcarve(app);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.flat_depth = 0.1;
        let mut flat = op.tool.clone();
        flat.angle = 0.0;
        op.clearance_tool = Some(flat);
        op.raster = true;
        op.raster_angle = 30.0;
    }
}

/// The toolpath of a texture, on a circle.
pub(super) fn texturecut(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Texture);
}

pub(super) fn rough(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Rough3D);
}

pub(super) fn finish(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Finish3D);
}

pub(super) fn drill(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Drill);
}

pub(super) fn engrave(app: &mut App) {
    circle_beside_panel(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Engrave);
}

pub(super) fn save(app: &mut App) {
    circle_beside_panel(app);
    app.machining.right = RightMode::Save;
}

/// The Machining workspace with its list of operations.
pub(super) fn machining(app: &mut App) {
    circle_beside_panel(app);
    app.layout.set_persona(&mut app.drawing, &mut app.machining, app::Persona::Machining);
}

/// A selected circle on a new job, the right panel open.
fn circle_beside_panel(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.machining.right_open = true;
}

pub(super) fn posts(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.calculate_op();
    app.layout.view3d = false;
    app.machining.right_open = true;
    app.machining.right = RightMode::Save;
    app.machining.machine_files.posts.loaded.push(cam::postp::PostDef::parse(SAMPLE_POST_PROCESSOR, &|_| None).unwrap());
    app.machining.machine_files.posts.index = cam::toolpath::POSTS.len();
}

/// The CNC machines tab: two machines, the first in use, its form open.
pub(super) fn machines(app: &mut App) {
    two_machines(app);
}

pub(super) fn savemachine(app: &mut App) {
    two_machines(app);
    app.machining.right = RightMode::Save;
}

pub(super) fn machinesetup(app: &mut App) {
    two_machines(app);
    app.machining.machine_files.machines.open_machine_setup();
}

pub(super) fn machinesetup2(app: &mut App) {
    two_machines(app);
    app.machining.machine_files.machines.open_machine_setup();
    let model = cam::machine_models::MODELS.iter().find(|m| m.model == "Desktop router 6040");
    let machine = model.map(toolpaths::machinesetup::profile_of);
    app.machining.machine_files.machines.setup = Some(toolpaths::machinesetup::MachineSetup { machine, ..Default::default() });
}

/// The sample project in the Machining workspace, the CNC machines tab open on two machines.
fn two_machines(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.layout.set_persona(&mut app.drawing, &mut app.machining, app::Persona::Machining);
    app.machining.right_open = true;
    app.machining.right = RightMode::Machines;
    let mut m = crate::project::MachineProfile::new("Atelier 600", &app.machining.machine_files.posts.name(1));
    m.travel = [600.0, 400.0, 90.0];
    m.notes = "Broche 2,2 kW".into();
    let mut small = crate::project::MachineProfile::new("3018", &app.machining.machine_files.posts.name(0));
    (small.travel, small.rapid, small.max_feed, small.accel, small.spindle) = ([300.0, 180.0, 45.0], 1500.0, 1000.0, 200.0, [0.0, 10000.0]);
    app.machining.machine_files.machines.list = vec![m, small];
    // Set here rather than with use_machine, which would keep them on this computer.
    (app.machining.machine_files.machines.chosen, app.machining.machine_files.machines.edit, app.machining.machine_files.posts.index) =
        (Some(0), Some(0), 1);
}

/// The machine file form with a post processor that comes with Burin.
pub(super) fn postlib(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.layout.set_persona(&mut app.drawing, &mut app.machining, app::Persona::Machining);
    app.machining.right_open = true;
    app.machining.right = RightMode::Save;
    app.machining.machine_files.posts.index = (0..app.machining.machine_files.posts.count())
        .find(|i| app.machining.machine_files.posts.name(*i) == "LinuxCNC (*.ngc)")
        .unwrap_or(0);
}
