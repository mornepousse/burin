//! The side panels: dragged wider or narrower by their edge, and the drawing tools in little room.

use super::*;
use crate::ui::app::{LeftTab, Persona};

/// Every tool of the drawing panel, by its name.
const DRAWING_TOOLS: [&str; 14] = [
    "Draw circle",
    "Draw ellipse",
    "Draw rectangle",
    "Draw polygon",
    "Draw star",
    "Draw lines",
    "Draw arc",
    "Draw curve",
    "Draw spiral",
    "Pencil: draw by hand",
    "Draw text",
    "Text on a curve",
    "Measure distance",
    "Dimensions",
];

/// A started job with only the drawing's panel showing.
fn drawing_panel() -> Harness<'static, App> {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().set_persona(Persona::Design);
    h.run();
    h
}

/// The edge of a panel: where it stands across the window.
fn edge(h: &Harness<'static, App>, side: PanelSide) -> Pos2 {
    h.get_by_label(side.edge_name()).rect().center()
}

/// Drags a panel's edge by `by` points across.
fn drag_edge(h: &mut Harness<'static, App>, side: PanelSide, by: f32) {
    let from = edge(h, side);
    drag(h, from, from + vec2(by, 0.0));
}

fn width(h: &Harness<'static, App>, side: PanelSide) -> f32 {
    h.state().panel_width(side, 1910.0)
}

#[test]
fn a_panel_is_dragged_by_its_edge_and_a_double_click_gives_its_usual_width_back() {
    let mut h = drawing_panel();
    let (usual, right) = (width(&h, PanelSide::Left), width(&h, PanelSide::Right));
    drag_edge(&mut h, PanelSide::Left, 60.0);
    assert!((width(&h, PanelSide::Left) - usual - 60.0).abs() < 1.0);
    assert!(h.state().work.selection.shapes.len() == 1, "the drawing under the edge isn't touched");
    // Far past either end, it stops where it still works.
    drag_edge(&mut h, PanelSide::Left, 1500.0);
    let widest = width(&h, PanelSide::Left);
    assert!(widest > usual + 100.0 && widest < 700.0, "{widest}");
    drag_edge(&mut h, PanelSide::Left, -1500.0);
    let narrowest = width(&h, PanelSide::Left);
    assert!((60.0..100.0).contains(&narrowest), "{narrowest}");
    assert_eq!(width(&h, PanelSide::Right), right, "the other panel keeps its own");
    let at = edge(&h, PanelSide::Left);
    // The test's clock takes big steps: a double click has to be allowed more time here.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    click_at(&mut h, at);
    click_at(&mut h, at);
    assert_eq!(width(&h, PanelSide::Left), usual);
}

#[test]
fn the_toolpath_panel_is_dragged_at_either_side_of_the_window() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().machining.right_open = true;
    h.run();
    let usual = width(&h, PanelSide::Right);
    // At the right, dragged to the left it gets wider.
    drag_edge(&mut h, PanelSide::Right, -40.0);
    assert!((width(&h, PanelSide::Right) - usual - 40.0).abs() < 1.0);
    // At the left in Machining, to the right.
    h.state_mut().set_persona(Persona::Machining);
    h.run();
    drag_edge(&mut h, PanelSide::Right, 40.0);
    assert!((width(&h, PanelSide::Right) - usual - 80.0).abs() < 1.0);
}

#[test]
fn the_widths_left_are_found_again() {
    let mut h = drawing_panel();
    drag_edge(&mut h, PanelSide::Left, -100.0);
    let left = width(&h, PanelSide::Left);
    let kept = h.state().layout.side_panels.to_text();
    assert_eq!(crate::ui::side_panels::SidePanels::from_text(&kept).chosen(PanelSide::Left), left);
    // Kept by hand, or by a later Burin: what isn't there is the usual width, what makes no sense stays usable.
    let odd = crate::ui::side_panels::SidePanels::from_text(r#"{"left": -5.0, "top": 3}"#);
    h.state_mut().layout.side_panels = odd;
    h.run();
    assert!(width(&h, PanelSide::Left) > 60.0);
    assert_eq!(width(&h, PanelSide::Right), 306.0);
}

#[test]
fn every_drawing_tool_is_reached_in_the_narrowest_panel() {
    let mut h = drawing_panel();
    drag_edge(&mut h, PanelSide::Left, -1500.0);
    let panel = crate::ui::RAIL_W..=edge(&h, PanelSide::Left).x;
    for tool in DRAWING_TOOLS.into_iter().chain(["Move", "Mirror", "Weld shapes", "Trim lines", "Offset", "Smart dimension", "Rules"]) {
        let r = h.get_by_label(tool).rect();
        assert!(panel.contains(&r.left()) && panel.contains(&r.right()), "{tool} at {r:?}");
        assert!(r.bottom() < 1018.0, "{tool} is under the window's foot");
    }
    // The sections still fold away, and their tools still start.
    click(&mut h, "Shapes");
    assert!(h.query_by_label("Draw circle").is_none());
    click(&mut h, "Shapes");
    click(&mut h, "Draw circle");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Draw(_)));
}

/// In a panel left narrow for the icons, a form gets the room it needs, and gives it back.
#[test]
fn a_narrow_panel_widens_for_a_form_and_goes_back_after() {
    let mut h = drawing_panel();
    drag_edge(&mut h, PanelSide::Left, -1500.0);
    let narrow = width(&h, PanelSide::Left);
    click(&mut h, "Draw rectangle");
    assert!(width(&h, PanelSide::Left) >= 200.0, "the form has room");
    click(&mut h, "Close");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert_eq!(width(&h, PanelSide::Left), narrow);
    click(&mut h, "Measure distance");
    assert!(width(&h, PanelSide::Left) >= 200.0, "so does a tool with a panel of its own");
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Select;
    h.state_mut().layout.left_tab = LeftTab::Layers;
    h.run();
    assert!(width(&h, PanelSide::Left) >= 200.0, "and another tab");
    h.state_mut().layout.left_tab = LeftTab::Drawing;
    h.run();
    assert_eq!(width(&h, PanelSide::Left), narrow);
}

/// Dragged narrow or wide, nothing the panels show runs out of them, in French.
#[test]
fn forms_stay_inside_panels_of_any_width() {
    let _french = InFrench::start();
    let mut out = Vec::new();
    for widths in [(0.0, 0.0), (520.0, 520.0)] {
        for state in
            ["drawing", "circle", "code", "sketch", "modeling", "clipart", "layers", "job", "pocket", "save", "machines", "material"]
        {
            out.extend(out_of_place_at(state, Some(widths)));
        }
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}
