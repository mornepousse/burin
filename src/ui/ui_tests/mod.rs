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

#[path = "../../../crates/burin-files/tests/damage/mod.rs"]
mod damage;
mod drawing;
mod files;
mod interface;
mod preview3d;
mod shape_setups;
mod sheets;
mod toolpath_setups;
mod toolpaths;

use shape_setups::*;
use toolpath_setups::*;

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
    // A button far down a long form is out of the window: bring it into view first, as a hand would.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(label).click();
    h.run();
}

/// The pointer over the form, just above its Calculate button, and the wheel turned down, as by hand.
fn scroll_down_form(h: &mut Harness<'static, App>) {
    let over = h.get_by_label("Calculate").rect().center() - egui::vec2(0.0, 120.0);
    h.hover_at(over);
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        // The scroll glides for a few frames.
        h.run_steps(8);
    }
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

/// A right click as the mouse makes it: pressed and let go where the pointer is.
fn right_click_at(h: &mut Harness<'static, App>, at: Pos2) {
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
        h.run();
    }
}
