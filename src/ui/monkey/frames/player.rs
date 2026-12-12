//! `Player`: plays the keyboard and the mouse to the program a frame at a time, and writes down
//! what each frame changed.

use super::app_seam::{self, Start};
use super::print::text_print;
use crate::ui::app::App;
use egui::accesskit::{Role, Toggled};
use egui::{Event, Key, Modifiers, OutputCommand, PointerButton, Pos2};
use egui_kittest::kittest::NodeT;
use egui_kittest::Harness;
use std::io::Write;

/// The roles of what `at` finds by its name.
const NAMED_ROLES: &[Role] =
    &[Role::Button, Role::CheckBox, Role::RadioButton, Role::ComboBox, Role::MenuItem, Role::Tab, Role::TextInput, Role::Unknown];

pub(super) struct Player {
    pub(super) h: Harness<'static, App>,
    /// What the last frame left, by name.
    last: Vec<(&'static str, String)>,
    /// Frames since the last heading.
    frame: usize,
    /// The recording so far.
    written: String,
    /// The keys held, Ctrl and such.
    held: Modifiers,
    /// Where to write all that is shown, when asked.
    all_shown: Option<std::fs::File>,
}

impl Player {
    pub(super) fn new(name: &str) -> Player {
        let folder = std::env::var_os("BURIN_FRAMES_SHOWN").map(std::path::PathBuf::from);
        let all_shown =
            folder.map(|f| std::fs::File::create(f.join(format!("{name}.shown.txt"))).expect("the folder of BURIN_FRAMES_SHOWN"));
        Player { h: small_window(), last: Vec::new(), frame: 0, written: String::new(), held: Modifiers::NONE, all_shown }
    }

    pub(super) fn into_recording(self) -> String {
        self.written
    }

    /// Starts again in another state, and lets the window settle.
    pub(super) fn start(&mut self, title: &str, start: Start) {
        self.written.push_str(&format!("\n== {title}\n"));
        // Another window, so that nothing of the last part is left: no menu, no box being typed in.
        self.h = small_window();
        app_seam::set_up(self.h.state_mut(), start);
        self.held = Modifiers::NONE;
        self.frame = 0;
        // Written down: what isn't as in the drawing most parts start from.
        let mut usual = App::for_tests();
        app_seam::set_up(&mut usual, Start::on("shapes"));
        self.last = app_seam::read(&usual);
        self.last.push(("windows", "[]".into()));
        self.rest(3);
    }

    pub(super) fn heading(&mut self, what: &str) {
        self.written.push_str(&format!("# {what}\n"));
        self.frame = 0;
    }

    /// Does one thing, all in one frame, then lets two more go by.
    pub(super) fn act(&mut self, what: &str, events: Vec<Event>) {
        self.heading(what);
        if events.is_empty() {
            self.written.push_str("  NOTHING TO DO IT WITH\n");
        }
        self.frame_of(events);
        self.rest(2);
    }

    /// Presses what is called that.
    pub(super) fn press(&mut self, label: &str) {
        let events = self.on(label);
        self.act(label, events);
    }

    pub(super) fn key(&mut self, key: Key) {
        self.act(&format!("{key:?}"), press_key(key, Modifiers::NONE));
    }

    pub(super) fn ctrl(&mut self, key: Key) {
        self.act(&format!("Ctrl+{key:?}"), press_key(key, Modifiers::COMMAND));
    }

    /// The same, the toolpaths being worked out by threads of their own: how many frames that takes
    /// is their business, so only what it comes to is written.
    pub(super) fn press_and_wait(&mut self, label: &str) {
        self.heading(&format!("{label}, and wait"));
        let events = self.on(label);
        self.step(events);
        for _ in 0..20_000 {
            if !app_seam::busy(self.h.state()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.step(Vec::new());
        }
        self.rest(3);
    }

    /// Drags the drawing from a point of the job to another, in a few frames.
    pub(super) fn drag(&mut self, from: [f64; 2], to: [f64; 2], modifiers: Modifiers) {
        let (a, b) = (self.spot(from), self.spot(to));
        self.heading(&format!("drag {from:?} to {to:?}"));
        self.drag_on_screen(a, b, modifiers);
    }

    pub(super) fn drag_on_screen(&mut self, a: Pos2, b: Pos2, modifiers: Modifiers) {
        self.frame_of(vec![Event::PointerMoved(a)]);
        self.frame_of(vec![button(a, true, modifiers)]);
        for k in 1..=3 {
            self.frame_of(vec![Event::PointerMoved(a + (b - a) * (k as f32 / 3.0))]);
        }
        self.frame_of(vec![button(b, false, modifiers)]);
        self.rest(2);
    }

    pub(super) fn click(&mut self, at: [f64; 2]) {
        let events = click_at(self.spot(at));
        self.act(&format!("click {at:?}"), events);
    }

    pub(super) fn spot(&self, at: [f64; 2]) -> Pos2 {
        app_seam::on_screen(self.h.state(), at)
    }

    /// The events that press what is called that, none if it isn't there.
    pub(super) fn on(&self, label: &str) -> Vec<Event> {
        let root = self.h.root();
        let found = root.children_recursive().find(|n| {
            let n = n.accesskit_node();
            NAMED_ROLES.contains(&n.role()) && !n.is_disabled() && n.bounding_box().is_some() && n.label().as_deref() == Some(label)
        });
        found.map_or_else(Vec::new, |n| click_at(n.rect().center()))
    }

    pub(super) fn rest(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame_of(Vec::new());
        }
    }

    /// One frame, all these events in it, written down.
    pub(super) fn frame_of(&mut self, events: Vec<Event>) {
        self.step(events);
        self.frame += 1;
        let mut now = app_seam::read(self.h.state());
        now.push(("windows", self.windows()));
        let shown = self.shown();
        now.push(("shown", text_print(&shown)));
        let mut line = String::new();
        for (name, value) in &now {
            if !self.last.iter().any(|(n, v)| n == name && v == value) {
                line.push_str(&format!(" {name}={value}"));
            }
        }
        if self.copied_out() {
            line.push_str(" (text to the clipboard)");
        }
        if !line.is_empty() {
            self.written.push_str(&format!("  {}{line}\n", self.frame));
            if let Some(file) = &mut self.all_shown {
                let heading = self.written.lines().rfind(|l| !l.starts_with(' ')).unwrap_or_default();
                let _ = writeln!(file, "{heading}, frame {}\n{shown}", self.frame);
            }
        }
        self.last = now;
    }

    /// One frame, not written down. (The harness's own `event` would give each event a frame.)
    fn step(&mut self, events: Vec<Event>) {
        let held = events.iter().find_map(|e| match e {
            Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } => Some(*modifiers),
            // As a person holds it: these come from Ctrl+C, Ctrl+X and Ctrl+V.
            Event::Copy | Event::Cut | Event::Paste(_) => Some(Modifiers::COMMAND),
            _ => None,
        });
        let wanted = held.unwrap_or_default();
        let input = self.h.input_mut();
        if wanted != self.held {
            self.held = wanted;
            input.events.push(Event::ModifiersChanged(wanted));
        }
        input.events.extend(events);
        self.h.step();
    }

    /// Whether the frame put a text on the computer's clipboard.
    fn copied_out(&self) -> bool {
        self.h.output().platform_output.commands.iter().any(|c| matches!(c, OutputCommand::CopyText(_)))
    }

    /// The names of the windows showing.
    fn windows(&self) -> String {
        let root = self.h.root();
        let is_window = |role| matches!(role, Role::Window | Role::Dialog | Role::AlertDialog);
        let windows = root.children_recursive().filter(|n| is_window(n.accesskit_node().role()));
        let names: Vec<String> = windows.map(|n| n.accesskit_node().label().unwrap_or_default()).filter(|l| !l.is_empty()).collect();
        format!("{names:?}")
    }

    /// Everything written on the screen this frame.
    pub(super) fn shown(&self) -> String {
        let mut text = String::new();
        for n in self.h.root().children_recursive() {
            let n = n.accesskit_node();
            let (label, value) = (n.label().unwrap_or_default(), n.value().unwrap_or_default());
            if is_a_time(&label) || is_a_time(&value) {
                continue;
            }
            let on = match n.toggled() {
                Some(Toggled::True) => " on",
                Some(Toggled::Mixed) => " half on",
                _ => "",
            };
            let off = if n.is_disabled() { " can't" } else { "" };
            if !label.is_empty() || !value.is_empty() || !on.is_empty() {
                text.push_str(&format!("{label}|{value}{on}{off}\n"));
            }
        }
        // The next release isn't a change.
        text.replace(env!("CARGO_PKG_VERSION"), "")
    }
}

/// A window as large as the window monkey's, with few pixels: the 3D pictures, which aren't recorded,
/// cost little then.
fn small_window() -> Harness<'static, App> {
    let h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_pixels_per_point(0.25)
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut App| app.frame(ui), App::for_tests());
    crate::ui::setup_style(&h.ctx);
    h
}

/// Whether a text says how long something has taken so far, or took.
fn is_a_time(text: &str) -> bool {
    text.strip_suffix(" s").is_some_and(|t| t.parse::<u32>().is_ok()) || text.starts_with("Last picture ")
}

/// A key pressed and let go.
pub(super) fn press_key(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).to_vec()
}

/// The mouse brought there, pressed and let go.
pub(super) fn click_at(at: Pos2) -> Vec<Event> {
    vec![Event::PointerMoved(at), button(at, true, Modifiers::NONE), button(at, false, Modifiers::NONE)]
}

pub(super) fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }
}
