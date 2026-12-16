//! The window monkey: random presses, keys, typing, clicks and drags on the whole program.

use super::dice::Dice;
use super::{panic_text, shapes_are_sound};
use crate::ui::app::App;
use egui::accesskit::Role;
use egui::{vec2, Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use std::time::{Duration, Instant};

/// What the monkey must not press: it would leave the test (other programs) or only wait.
const NOT_PRESSED: &[&str] = &["Open in SolidCraft...", "Add to Applications Menu", "Remove from Applications Menu"];

/// The kinds of control the monkey presses.
const PRESSED_ROLES: &[Role] = &[
    Role::Button,
    Role::CheckBox,
    Role::RadioButton,
    Role::ComboBox,
    Role::MenuItem,
    Role::MenuItemCheckBox,
    Role::MenuItemRadio,
    Role::Tab,
    Role::Slider,
];

/// The keys the monkey presses.
pub(super) const PRESSED_KEYS: &[Key] = &[
    Key::Escape,
    Key::Enter,
    Key::Delete,
    Key::Backspace,
    Key::Tab,
    Key::Space,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::Z,
    Key::Y,
    Key::C,
    Key::V,
    Key::X,
    Key::A,
    Key::G,
    Key::U,
    Key::D,
    Key::H,
    Key::M,
    Key::R,
    Key::S,
    Key::N,
    Key::Num0,
    Key::Num1,
    Key::Num5,
    Key::Plus,
    Key::Minus,
    Key::Equals,
    Key::F1,
    Key::F2,
    Key::F3,
    Key::F5,
    Key::F9,
    Key::F11,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
];

/// What the monkey types into boxes.
pub(super) const TYPED_TEXTS: &[&str] = &[
    "0",
    "1",
    "2.5",
    "-3",
    "8*3",
    "100",
    "1e9",
    "-0",
    "abc",
    "",
    "1/0",
    "(2+3)*4",
    "999999999",
    "0.0001",
    "12,5",
    "3'",
    "π",
    "  7  ",
    "x",
    "-1e-9",
];

fn window_harness() -> Harness<'static, App> {
    let h = Harness::builder()
        .with_size(vec2(1600.0, 960.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    h
}

/// Moves the pointer to `at` and presses and releases `button` there.
fn pointer_click(h: &Harness<'static, App>, at: Pos2, button: PointerButton, modifiers: Modifiers) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed: true, modifiers });
    h.event(Event::PointerButton { pos: at, button, pressed: false, modifiers });
}

/// The controls on screen now that the monkey may press: their role, name and place.
pub(super) fn controls(h: &Harness<'static, App>) -> Vec<(Role, String, egui::Rect)> {
    let mut out = Vec::new();
    for node in h.query_all_by(|n| PRESSED_ROLES.contains(&n.role()) && !n.is_disabled() && n.bounding_box().is_some()) {
        let label = node.accesskit_node().label().unwrap_or_default();
        if NOT_PRESSED.contains(&label.as_str()) {
            continue;
        }
        let rect = node.rect();
        if rect.width() > 0.0 && rect.height() > 0.0 && rect.min.x < 1600.0 && rect.min.y < 960.0 {
            out.push((node.accesskit_node().role(), label, rect));
        }
    }
    out
}

/// One random action, and what it was (for the report).
fn act(h: &mut Harness<'static, App>, dice: &mut Dice) -> String {
    let drawing = h.state().drawing.view2d.camera.rect;
    let drawing = if drawing.is_positive() && drawing.is_finite() {
        drawing
    } else {
        egui::Rect::from_min_size(Pos2::new(400.0, 100.0), vec2(900.0, 700.0))
    };
    let roll = dice.below(100);
    if roll < 42 {
        press_a_control(h, dice)
    } else if roll < 56 {
        click_or_drag_the_drawing(h, dice, drawing)
    } else if roll < 68 {
        press_a_key(h, dice)
    } else if roll < 82 {
        type_in_a_box(h, dice)
    } else if roll < 90 {
        wheel_on_the_drawing(h, dice, drawing)
    } else if roll < 95 {
        right_click_the_drawing(h, dice, drawing)
    } else {
        undo_then_redo(h)
    }
}

/// A random point of the drawing area.
fn spot(dice: &mut Dice, drawing: egui::Rect) -> Pos2 {
    Pos2::new(drawing.min.x + dice.unit() * drawing.width(), drawing.min.y + dice.unit() * drawing.height())
}

/// Presses one control picked at random from those on screen.
fn press_a_control(h: &Harness<'static, App>, dice: &mut Dice) -> String {
    let found = controls(h);
    if found.is_empty() {
        return "nothing to press".into();
    }
    let (role, label, rect) = dice.pick(&found).clone();
    pointer_click(h, rect.center(), PointerButton::Primary, Modifiers::NONE);
    format!("press {role:?} \"{label}\"")
}

/// Clicks at a random point of the drawing, or drags from one random point to another, with random modifier keys.
fn click_or_drag_the_drawing(h: &mut Harness<'static, App>, dice: &mut Dice, drawing: egui::Rect) -> String {
    let (from, to) = (spot(dice, drawing), spot(dice, drawing));
    let modifiers = *dice.pick(&[Modifiers::NONE, Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::ALT]);
    if dice.below(2) == 0 {
        pointer_click(h, from, PointerButton::Primary, modifiers);
        return format!("click the drawing at {from:?} {modifiers:?}");
    }
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    h.step();
    for k in 1..=4 {
        h.event(Event::PointerMoved(from + (to - from) * (k as f32 / 4.0)));
        h.step();
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
    format!("drag {from:?} to {to:?} {modifiers:?}")
}

/// Presses one key from the list, with random modifier keys.
fn press_a_key(h: &Harness<'static, App>, dice: &mut Dice) -> String {
    let key = *dice.pick(PRESSED_KEYS);
    let modifiers = *dice.pick(&[
        Modifiers::NONE,
        Modifiers::NONE,
        Modifiers::COMMAND,
        Modifiers::SHIFT,
        Modifiers::ALT,
        Modifiers::COMMAND | Modifiers::SHIFT,
    ]);
    h.key_press_modifiers(modifiers, key);
    format!("key {modifiers:?} {key:?}")
}

/// Types one of the sample texts into a random text box, then sometimes presses Enter.
fn type_in_a_box(h: &mut Harness<'static, App>, dice: &mut Dice) -> String {
    let boxes: Vec<egui::Rect> =
        h.query_all_by_role(Role::TextInput).map(|n| n.rect()).filter(|r| r.min.x < 1600.0 && r.min.y < 960.0).collect();
    if boxes.is_empty() {
        return "no box to type in".into();
    }
    let rect = *dice.pick(&boxes);
    let text = *dice.pick(TYPED_TEXTS);
    pointer_click(h, rect.center(), PointerButton::Primary, Modifiers::NONE);
    h.step();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.to_string()));
    if dice.below(2) == 0 {
        h.key_press(Key::Enter);
    }
    format!("type \"{text}\" at {:?}", rect.center())
}

/// Turns the mouse wheel up or down at a random point of the drawing.
fn wheel_on_the_drawing(h: &Harness<'static, App>, dice: &mut Dice, drawing: egui::Rect) -> String {
    let at = spot(dice, drawing);
    let delta = vec2(0.0, if dice.below(2) == 0 { 120.0 } else { -120.0 });
    h.event(Event::PointerMoved(at));
    h.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        modifiers: *dice.pick(&[Modifiers::NONE, Modifiers::COMMAND, Modifiers::SHIFT]),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    format!("wheel {delta:?} at {at:?}")
}

/// Right-clicks at a random point of the drawing.
fn right_click_the_drawing(h: &Harness<'static, App>, dice: &mut Dice, drawing: egui::Rect) -> String {
    let at = spot(dice, drawing);
    pointer_click(h, at, PointerButton::Secondary, Modifiers::NONE);
    format!("right click at {at:?}")
}

/// Undo then redo must give the same project back. With nothing to undo, redo would bring
/// back a change undone earlier, as it should: that isn't checked.
fn undo_then_redo(h: &mut Harness<'static, App>) -> String {
    if h.state().work.undo.is_empty() {
        return "undo, redo (nothing to undo)".into();
    }
    let before = serde_json::to_string(&h.state().work.doc).unwrap();
    h.state_mut().do_undo();
    h.state_mut().do_redo();
    let after = serde_json::to_string(&h.state().work.doc).unwrap();
    assert!(before == after, "undo then redo changed the project ({} bytes before, {} after)", before.len(), after.len());
    "undo, redo".into()
}

pub(super) fn window_run(seed: u64, steps: usize) {
    let mut dice = Dice::new(seed);
    let mut h = window_harness();
    // Half the runs on the sample project with its toolpaths, half on a new empty job.
    if seed.is_multiple_of(2) {
        h.state_mut().load_sample();
    } else {
        h.get_by_label("Start a new project").click();
        h.run();
        h.get_by_label("OK").click();
    }
    h.run_steps(3);
    let mut log: Vec<String> = Vec::new();
    // BURIN_MONKEY_TRACE=1 says each action as it is done, to find one that never ends.
    let trace = std::env::var_os("BURIN_MONKEY_TRACE").is_some();
    for step in 0..steps {
        let started = Instant::now();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let did = act(&mut h, &mut dice);
            if trace {
                eprintln!("{step}: {did}");
            }
            log.push(did);
            h.run_steps(3);
            shapes_are_sound(h.state())
        }));
        let problem = match outcome {
            Ok(Ok(())) if started.elapsed() < Duration::from_secs(60) => None,
            Ok(Ok(())) => Some(format!("one action took {:?}", started.elapsed())),
            Ok(Err(why)) => Some(why),
            Err(e) => Some(format!("crashed: {}", panic_text(e.as_ref()))),
        };
        if let Some(why) = problem {
            let last: Vec<String> = log.iter().rev().take(25).rev().cloned().collect();
            panic!("window monkey, seed {seed}, step {step}: {why}\nlast actions:\n  {}", last.join("\n  "));
        }
    }
}
