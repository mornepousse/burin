//! Random use of the program, the same for the same seed. Unlike the window monkey's, it often does
//! two things in the same frame, and every frame is recorded.

use super::super::dice::Dice;
use super::super::window_monkey::{controls, PRESSED_KEYS, TYPED_TEXTS};
use super::app_seam::{self, Start};
use super::player::{click_at, press_key, Player};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};
use egui_kittest::kittest::{NodeT, Queryable};

/// What is held with a key or a click, most often nothing.
const HELD: &[Modifiers] = &[Modifiers::NONE, Modifiers::NONE, Modifiers::NONE, Modifiers::COMMAND, Modifiers::SHIFT, Modifiers::ALT];

pub(super) fn wander(p: &mut Player, seed: u64, start: Start, steps: usize) {
    let mut dice = Dice::new(seed);
    p.start(&format!("{steps} random things, seed {seed}, from \"{}\"", start.screen), start);
    for _ in 0..steps {
        if dice.below(9) == 0 {
            let (from, to) = (somewhere(p, &mut dice), somewhere(p, &mut dice));
            p.heading("drag");
            p.drag_on_screen(from, to, *dice.pick(HELD));
            continue;
        }
        let (mut what, mut events) = something(p, &mut dice);
        if dice.below(4) == 0 {
            let (other, more) = something(p, &mut dice);
            what = format!("{what} + {other}");
            events.extend(more);
        }
        p.heading(&what);
        p.frame_of(events);
        p.rest(dice.below(3));
    }
}

/// One random thing to do: what to call it, and its events.
fn something(p: &Player, dice: &mut Dice) -> (String, Vec<Event>) {
    match dice.below(100) {
        0..45 => {
            let mut found = controls(&p.h);
            // Lists of choices: the fonts' is this computer's.
            found.retain(|(role, ..)| *role != Role::ComboBox);
            if found.is_empty() {
                return ("nothing".into(), Vec::new());
            }
            let (_, label, rect) = dice.pick(&found).clone();
            (format!("{label:?}"), click_at(rect.center()))
        }
        45..70 => {
            let (key, held) = (*dice.pick(PRESSED_KEYS), *dice.pick(HELD));
            (format!("key {}{key:?}", name_of(held)), press_key(key, held))
        }
        70..75 => {
            let (name, event) = match dice.below(3) {
                0 => ("copy", Event::Copy),
                1 => ("cut", Event::Cut),
                _ => ("paste", Event::Paste(String::new())),
            };
            (name.into(), vec![event])
        }
        75..83 => type_in_a_box(p, dice),
        83..93 => ("click the drawing".into(), click_at(somewhere(p, dice))),
        93..97 => {
            let at = somewhere(p, dice);
            let one = |pressed| Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
            ("right click".into(), vec![Event::PointerMoved(at), one(true), one(false)])
        }
        _ => {
            let delta = Vec2::new(0.0, if dice.below(2) == 0 { 120.0 } else { -120.0 });
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta,
                modifiers: Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
            };
            ("wheel".into(), vec![Event::PointerMoved(somewhere(p, dice)), wheel])
        }
    }
}

fn type_in_a_box(p: &Player, dice: &mut Dice) -> (String, Vec<Event>) {
    let boxes = p.h.query_all_by_role(Role::TextInput).filter(|n| !n.accesskit_node().is_disabled());
    let boxes: Vec<egui::Rect> = boxes.map(|n| n.rect()).filter(|r| r.min.x < 1600.0 && r.min.y < 960.0).collect();
    if boxes.is_empty() {
        return ("no box".into(), Vec::new());
    }
    let at = dice.pick(&boxes).center();
    let text = *dice.pick(TYPED_TEXTS);
    let mut events = click_at(at);
    events.push(Event::Text(text.to_string()));
    if dice.below(2) == 0 {
        events.extend(press_key(Key::Enter, Modifiers::NONE));
    }
    (format!("type {text:?}"), events)
}

fn somewhere(p: &Player, dice: &mut Dice) -> Pos2 {
    let r = app_seam::drawing(p.h.state());
    let r = if r.is_positive() && r.is_finite() { r } else { egui::Rect::from_min_max(Pos2::new(400.0, 100.0), Pos2::new(1300.0, 800.0)) };
    Pos2::new(r.min.x + dice.unit() * r.width(), r.min.y + dice.unit() * r.height())
}

fn name_of(held: Modifiers) -> &'static str {
    match held {
        Modifiers::COMMAND => "Ctrl+",
        Modifiers::SHIFT => "Shift+",
        Modifiers::ALT => "Alt+",
        _ => "",
    }
}
