//! Clicks and drags through the real interface. The helpers they share live here; the tests
//! themselves, one file per subject, in ui_tests/.

use crate::cam::toolpath::{self, blank_op, default_tools, Move, OpKind, Side};
use crate::import::crv3d::tests::{material, sample_with_toolpath};
use crate::project::{Datum, Job, Prim, Units};
use crate::ui::app::{App, LeftForm, RightMode, Screen, Xform};
use crate::ui::side_panels::PanelSide;
use egui::{vec2, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::io::Write;

#[path = "../../crates/burin-files/tests/damage/mod.rs"]
mod damage;
mod drawing;
mod files;
mod interface;
mod preview3d;
mod sheets;
mod toolpaths;

/// The test's language goes back to English when it ends, whatever happens.
struct InFrench;

impl InFrench {
    fn start() -> InFrench {
        crate::set_language(crate::i18n::Lang::from_code("fr").unwrap());
        InFrench
    }
}

impl Drop for InFrench {
    fn drop(&mut self) {
        crate::set_language(crate::i18n::Lang::english());
    }
}

#[derive(Debug)]
struct DroppedForTest(std::path::PathBuf);

impl egui::DroppedFile for DroppedForTest {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn harness() -> Harness<'static, App> {
    let h = Harness::builder()
        .with_size(vec2(1910.0, 1040.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    h
}

/// A new job with nothing in it and no form open, for tests that need no window.
pub(super) fn new_job() -> App {
    let mut a = App::for_tests();
    a.new_file();
    a.drawing.in_hand.form = LeftForm::None;
    a
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn drag(h: &mut Harness<'static, App>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    let mid = from + (to - from) * 0.5;
    h.hover_at(mid);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
}

/// Presses and releases at a point.
fn click_at(h: &mut Harness<'static, App>, at: Pos2) {
    h.hover_at(at);
    h.run();
    h.drag_at(at);
    h.drop_at(at);
    h.run();
}

/// Lines that cross one tall line, ready to be trimmed from the Trim form.
fn trim_setup() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let line = |p: [f64; 2], q: [f64; 2]| crate::geom::Path::open(vec![p, q]);
    for y in [3.0, 5.0, 7.0] {
        h.state_mut().work.doc.add_vector(vec![line([1.0, y], [9.0, y])], Prim::Free);
    }
    h.state_mut().work.doc.add_vector(vec![line([5.0, 1.0], [5.0, 9.0])], Prim::Free);
    h.run();
    click(&mut h, "Trim lines");
    h
}

fn right_ends(h: &Harness<'static, App>) -> Vec<f64> {
    h.state().work.doc.vectors[..3].iter().map(|v| v.paths.iter().flat_map(|p| p.pts.iter().map(|q| q[0])).fold(0.0, f64::max)).collect()
}

/// A started job with one square, nothing else open.
fn job_with_square(at: [f64; 2]) -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect(at, 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h
}

/// A 2 by 2 square at the middle of the job, and a long line above it.
fn box_setup() -> (Harness<'static, App>, u64, u64) {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.selection.shapes.clear();
    let square = h.state().work.doc.vectors[0].id;
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 8.0], [9.0, 8.0]])], Prim::Free);
    h.run();
    (h, square, line)
}

fn box_drag(h: &mut Harness<'static, App>, from: [f64; 2], to: [f64; 2]) {
    let (a, b) = (h.state().drawing.view2d.camera.to_screen(from), h.state().drawing.view2d.camera.to_screen(to));
    drag(h, a, b);
}

/// A started job with one shape selected.
fn job_with_shape(prim: Prim) -> (Harness<'static, App>, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    (h, id)
}

/// A job with a 4 by 2 rectangle, nothing selected.
fn sketch_rect() -> (Harness<'static, App>, u64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().drawing.view2d.snap_shapes = false;
    let prim = Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.run();
    (h, id)
}

fn is_square(a: &App, id: u64) -> bool {
    let v = a.work.doc.vectors.iter().find(|v| v.id == id).unwrap();
    crate::geom::is_rectangle(&v.paths[0])
}

/// A project with a toolpath, opened: the sheet's top left corner is the file's zero.
fn opened_with_toolpath(dir_name: &str) -> App {
    let dir = std::env::temp_dir().join(format!("burin-{dir_name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.crv3d");
    std::fs::write(&file, sample_with_toolpath(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3))).unwrap();
    let mut a = App::for_tests();
    a.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    a
}

fn profile_on(h: &mut Harness<'static, App>, depth: f64) {
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = depth;
    }
    h.run();
}

fn square_with_profile() -> Harness<'static, App> {
    let mut h = job_with_square([3.0, 3.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Calculate");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    h
}

fn cut_right_edge(h: &Harness<'static, App>) -> f64 {
    h.state().work.doc.toolpaths[0].moves.iter().filter(|m| !m.rapid).map(|m| m.p[0]).fold(f64::MIN, f64::max)
}

fn profile_of_square() -> (Harness<'static, App>, u64) {
    let mut h = square_with_profile();
    let id = h.state().work.doc.vectors[0].id;
    h.state_mut().work.selection.toolpath = Some(0);
    h.run();
    (h, id)
}

fn square_left(h: &Harness<'static, App>) -> f64 {
    h.state().work.doc.vectors[0].paths[0].pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min)
}

/// Lets the work away from the window finish, as frames go by.
fn wait_for_recalc(h: &mut Harness<'static, App>) {
    for _ in 0..4000 {
        h.step();
        if h.state().machining.recalc.is_none() {
            h.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the work never finished");
}

/// Work that is under way and goes no further until the sender says so.
fn hold_recalc(
    h: &mut Harness<'static, App>,
    finish: crate::ui::toolpaths::recalc::Finish,
) -> std::sync::mpsc::Sender<crate::ui::toolpaths::recalc::Message> {
    let (send, messages) = std::sync::mpsc::channel();
    h.state_mut().machining.recalc = Some(crate::ui::toolpaths::recalc::Running {
        total: 3,
        results: Vec::new(),
        current: "Contour 1".into(),
        messages,
        stop: Default::default(),
        started: std::time::Instant::now() - std::time::Duration::from_secs(2),
        finish: Some(finish),
        step: None,
        shown: 0,
    });
    send
}

fn deep_profile() -> Harness<'static, App> {
    let mut h = job_with_square([3.0, 3.0]);
    let thick = h.state().work.doc.job.thickness;
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = thick + 0.03;
    }
    h.run();
    click(&mut h, "Calculate");
    click(&mut h, "Calculate Anyway");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    assert!(h.state().work.notices.message.is_none(), "already asked when it was calculated");
    h
}

fn carved_square() -> Harness<'static, App> {
    let mut h = square_with_profile();
    h.state_mut().work.doc.toolpaths[0].visible = false;
    h.state_mut().machining.right = RightMode::Preview;
    h.state_mut().layout.view3d = true;
    h.state_mut().preview(vec![0]);
    h.state_mut().finish_preview();
    h.state_mut().model3d.view.surface.in_background = true;
    h
}

fn wait_for_picture(h: &mut Harness<'static, App>) {
    h.step();
    for _ in 0..4000 {
        h.step();
        if h.state().model3d.view.surface.job.is_none() {
            h.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the picture never came");
}

/// A job of 13 thick with a square, in millimetres; and a contour to the given depth.
fn job_on_board(board: f64, depth: f64) -> Harness<'static, App> {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.set_units(Units::Mm);
    h.state_mut().work.doc.job.width = 600.0;
    h.state_mut().work.doc.job.height = 400.0;
    h.state_mut().work.doc.job.thickness = 13.0;
    h.state_mut().work.doc.job.spoil_board = board;
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = depth;
    }
    h.run();
    h
}

/// How long each tab is in the carve along the middle of the cut, and how many there are.
fn tabs_in_the_carve(app: &App) -> (f64, usize) {
    let sim = app.model3d.view.carve.sim.as_ref().unwrap();
    let height = |x: f64, y: f64| {
        let (i, j) = ((x / sim.grid.cell).round() as usize, (y / sim.grid.cell).round() as usize);
        sim.grid.data[j * sim.grid.nx + i] as f64
    };
    let moves = toolpath::working_moves(&app.work.doc.toolpaths[0].moves);
    let bottom = moves.iter().position(|m| m.p[2] < -11.9).unwrap();
    let (mut standing, mut count, mut inside) = (0.0, 0, false);
    for w in moves[bottom..].windows(2).take_while(|w| !w[1].rapid) {
        let length = (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
        let steps = (length / 0.02).ceil() as usize;
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let there = height(w[0].p[0] + (w[1].p[0] - w[0].p[0]) * t, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * t) > -11.5;
            if there {
                standing += length / steps as f64;
            }
            count += usize::from(there && !inside);
            inside = there;
        }
    }
    (standing / count.max(1) as f64, count)
}

/// Three shapes: a part's outline and hole in a piece, and something beside them.
fn sheet_with_a_piece() -> (Harness<'static, App>, u64, u64, u64) {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().work.doc.vectors[0].id;
    let c = [3.0, 3.0];
    let hole =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    let c = [8.0, 8.0];
    let beside =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.run();
    click(&mut h, "Make Piece");
    (h, outline, hole, beside)
}

fn left_of(h: &Harness<'static, App>, id: u64) -> f64 {
    crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id == id).unwrap().paths).unwrap().0[0]
}

/// What runs out of a side panel or the window on a screen of the program, not counting the menu bar
/// and rulers, which go across the panels' edges anyway.
fn out_of_place(state: &str) -> Vec<String> {
    out_of_place_at(state, None)
}

/// The same, the two panels left that wide.
fn out_of_place_at(state: &str, widths: Option<(f32, f32)>) -> Vec<String> {
    let mut h = harness();
    if let Some((left, right)) = widths {
        h.state_mut().layout.side_panels.choose(PanelSide::Left, left);
        h.state_mut().layout.side_panels.choose(PanelSide::Right, right);
    }
    crate::ui::states::open_state(h.state_mut(), state);
    for _ in 0..4 {
        h.step();
    }
    // Where the panels end: at their edges, which may be dragged.
    let w = 1910.0;
    let edges = [PanelSide::Left, PanelSide::Right].map(|s| s.edge_name());
    let ends: Vec<f64> = edges.iter().filter_map(|e| Some(h.query_by_label(e)?.rect().center().x as f64)).collect();
    let mut found = Vec::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        let Some(b) = node.bounding_box() else { continue };
        if node.label().is_some_and(|l| edges.contains(&l.as_str())) {
            continue;
        }
        if b.y0 > 34.0 && b.x1 - b.x0 < 1000.0 && (b.x1 > w + 1.0 || ends.iter().any(|e| b.x0 < e - 1.0 && b.x1 > e + 1.0)) {
            found.push(format!("{state}: {:?} {:?} {:.0}..{:.0}", node.label(), node.value(), b.x0, b.x1));
        }
    }
    found
}

fn box_of(h: &Harness<'static, App>, id: u64) -> ([f64; 2], [f64; 2]) {
    crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id == id).unwrap().paths).unwrap()
}

/// A sheet with the piece, its hole drilled and its outline cut.
fn cut_piece() -> (Harness<'static, App>, u64, u64, u64) {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().start_op(toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().work.selection.shapes = vec![outline];
    h.state_mut().start_op(toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().layout.view3d = false;
    h.state_mut().work.selection.shapes.clear();
    h.run();
    (h, outline, hole, beside)
}

/// Two toolpaths with the same tool: a pocket inside a square, and the square's outline; another
/// square further on with the same again, so the file has two parts.
fn two_parts_in_two_toolpaths(h: &mut Harness<'static, App>) {
    let square = |x: f64, y: f64, size: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, y, 0.2], rapid: true, join: false }, Move { p: [x, y, z], rapid: false, join: false }];
        for p in [[x + size, y], [x + size, y + size], [x, y + size], [x, y]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, y, 0.8], rapid: true, join: false });
        m
    };
    let home = Move { p: [0.0, 0.0, 0.8], rapid: true, join: false };
    let path = |parts: Vec<Vec<Move>>| {
        let mut m = vec![home];
        m.extend(parts.into_iter().flatten());
        m.push(home);
        std::sync::Arc::new(m)
    };
    let tool = toolpath::default_tools().remove(0);
    let inner = path(vec![square(2.0, 2.0, 1.0, -0.1), square(7.0, 2.0, 1.0, -0.1)]);
    let outer = path(vec![square(1.0, 1.0, 3.0, -0.5), square(6.0, 1.0, 3.0, -0.5)]);
    for (name, moves) in [("Holes", inner), ("Outlines", outer)] {
        let op = toolpath::blank_op(OpKind::Profile, name.into(), tool.clone(), 0.5, Vec::new());
        h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves,
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        });
    }
}

fn merged_depths(h: &Harness<'static, App>) -> Vec<(f64, f64)> {
    // Where each cut goes in: its first move down, in order.
    let moves = &h.state().work.doc.toolpaths.last().unwrap().moves;
    moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| (w[1].p[0], w[1].p[2])).collect()
}

fn a_layer_and_a_toolpath(h: &mut Harness<'static, App>) -> usize {
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Outlines"));
    let on = h.state().work.doc.layers.len() - 1;
    let id = h.state().work.doc.vectors[0].id;
    h.state_mut().work.doc.vectors[0].layer = on;
    let paths = h.state().work.doc.vectors[0].paths.clone();
    let mut op = toolpath::blank_op(OpKind::Profile, "Around".into(), toolpath::default_tools().remove(0), 0.25, paths);
    op.source = vec![id];
    let doc = &h.state().work.doc;
    let (machine, job) = (doc.machine_on_job(), toolpath::JobSize::new(doc.job.width, doc.job.height, doc.job.thickness));
    let moves = toolpath::generate(&op, machine, &job, None).unwrap();
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
        group: None,
        op,
        visible: true,
        color: [0, 0, 0],
        moves: std::sync::Arc::new(moves),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 0,
    });
    h.state_mut().work.selection.toolpath = Some(0);
    on
}

/// A job kept on this computer only, by its name in the folder essais/ (which stays out of the
/// repository); a folder of them too. Where it is missing, says so and gives `None`, so that a
/// test which then checks nothing isn't taken for one that checked.
pub(super) fn local_job(name: &str) -> Option<std::path::PathBuf> {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("essais").join(name);
    if file.exists() {
        return Some(file);
    }
    // Written straight to stderr: what a passing test says with eprintln! is hidden.
    let _ = writeln!(std::io::stderr(), "skipped for lack of local jobs: essais/{name} is not on this computer");
    None
}

fn scratch_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("burin-ui-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn a_saved_crash(dir: &std::path::Path) {
    let report = crate::ui::crash::Report {
        format: "burin-crash/1".into(),
        kind: "panic".into(),
        message: "index out of bounds".into(),
        location: "src/a.rs:1:2".into(),
        version: "1".into(),
        system: "test".into(),
        signature: "abc".into(),
        recent_actions: vec!["Save".into()],
        ..Default::default()
    };
    crate::ui::crash::save_in(&dir.join("crashes"), report, 1794041400);
}

/// A 20 mm square cut out by a profile right through, with a pocket 3 mm deep and a hole drilled
/// through, as a project to export parts from.
fn part_with_pocket_and_hole() -> App {
    let mut a = App::for_tests();
    a.work.doc.job.width = 100.0;
    a.work.doc.job.height = 100.0;
    a.work.doc.job.thickness = 10.0;
    a.work.doc.job.units = crate::project::Units::Mm;
    let square = crate::geom::Path::closed(crate::geom::rect([50.0, 50.0], 20.0, 20.0, 0.0));
    let id = a.work.doc.add_vector(vec![square.clone()], Prim::Free);
    a.work.doc.vectors.iter_mut().find(|v| v.id == id).unwrap().piece = Some(77);
    a.work.doc.piece_names.insert(77, "Couvercle".into());
    let tool = default_tools().into_iter().find(|t| t.kind == crate::model3d::relief::ToolKind::EndMill && t.metric).unwrap();
    let mut cut = blank_op(OpKind::Profile, "Contour".into(), tool.clone(), 10.0, vec![square]);
    cut.side = Side::Outside;
    let pocket = blank_op(
        OpKind::Pocket,
        "Poche".into(),
        tool.clone(),
        3.0,
        vec![crate::geom::Path::closed(crate::geom::rect([46.0, 50.0], 6.0, 6.0, 0.0))],
    );
    let drill = blank_op(OpKind::Drill, "Trou".into(), tool, 10.0, vec![crate::geom::Path::closed(crate::geom::circle([55.0, 55.0], 1.0))]);
    for op in [cut, pocket, drill] {
        a.work.doc.toolpaths.push(crate::project::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves: Default::default(),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        });
    }
    a
}

/// A right click as the mouse makes it: pressed and let go where the pointer is.
fn right_click_at(h: &mut Harness<'static, App>, at: Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        h.run();
    }
}
