//! What a person does, written out: each script plays one part of the program.

use super::app_seam::Start;
use super::player::{click_at, press_key, Player};
use crate::ui::app::Persona;
use crate::ui::states;
use egui::{Event, Key, Modifiers};

/// The buttons that open a left form, on the drawing's tab.
const FORM_BUTTONS: &[&str] = &[
    "Draw circle",
    "Draw ellipse",
    "Draw rectangle",
    "Draw polygon",
    "Draw star",
    "Draw lines",
    "Draw arc",
    "Draw curve",
    "Draw spiral",
    "Draw text",
    "Draw a QR code or a bar code",
    "Text on a curve",
    "Dimensions",
    "Trim lines",
    "Join vectors",
    "Create fillets",
    "Vector validator",
    "Modify several shapes",
    "Trace bitmap",
    "Create vector texture",
    "Offset",
    "Array copy",
    "Circular copy",
    "Copy along vectors",
    "Nest parts",
    "Smart dimension",
    "Drawing constraints",
    "Move",
    "Set size",
    "Rotate",
    "Mirror",
    "Alignment tools",
    "Distort object",
    "Stock & origin...",
];

/// The forms just like the circle's: left in the first few ways only.
const SIMPLE_FORMS: &[&str] = &["Draw ellipse", "Draw polygon", "Draw star", "Draw arc", "Draw spiral"];

/// The screens not played: they read this computer's fonts, folders or clock, write a picture
/// whose time goes in the project, or only take long.
const SCREENS_LEFT_OUT: &[&str] = &[
    "fonts",
    "fonts-symbols",
    "fonts-single-line",
    "single-line-sheet",
    "missing-fonts",
    "clipart",
    "progress",
    "boardpicture",
    "photo",
    "photo3d",
    "painted3d",
    "plies3d",
    "lithophane3d",
    "engraving",
    "engraving3d",
    "checks",
    "adaptive",
    "backups",
    "feedback",
    "crashes",
    "lasttime",
];

/// Each left form opened by its button, then left in each way.
pub(super) fn left_forms(p: &mut Player) {
    for label in FORM_BUTTONS {
        let ways = if SIMPLE_FORMS.contains(label) { &WAYS_OUT[..3] } else { WAYS_OUT };
        for (way, leave) in ways {
            p.start(&format!("{label}: {way}"), Start::on("shapes"));
            p.press(label);
            leave(p);
        }
        p.start(&format!("{label} + Enter"), Start::on("shapes"));
        let events = [p.on(label), enter()].concat();
        p.act("in the same frame", events);
        p.start(&format!("{label}, from Design"), Start::on("shapes").with(Persona::Design));
        p.press(label);
        p.key(Key::F12);
        p.press("Design");
        p.key(Key::Escape);
    }
}

type Way = (&'static str, fn(&mut Player));

/// The ways to leave a form.
const WAYS_OUT: &[Way] = &[
    ("Close", |p| p.press("Close")),
    ("Escape", |p| p.key(Key::Escape)),
    ("Enter, undo", |p| {
        p.key(Key::Enter);
        p.rest(4);
        p.ctrl(Key::Z);
        p.ctrl(Key::Y);
    }),
    ("the same frame as Enter", |p| {
        let events = [p.on("Close"), enter()].concat();
        p.act("Close + Enter", events);
        p.rest(3);
    }),
    ("another form", |p| p.key(Key::M)),
    ("another form, the same frame as Enter", |p| {
        let events = [press_key(Key::M, Modifiers::NONE), enter()].concat();
        p.act("M + Enter", events);
        p.rest(3);
        p.key(Key::Escape);
    }),
    ("Close and another form at once", |p| {
        let events = [p.on("Close"), press_key(Key::Q, Modifiers::NONE)].concat();
        p.act("Close + Q", events);
        p.key(Key::Escape);
    }),
    ("Escape and Enter at once", |p| {
        let events = [press_key(Key::Escape, Modifiers::NONE), enter()].concat();
        p.act("Escape + Enter", events);
        p.rest(3);
    }),
    ("the drawing, then undo", |p| {
        p.click([7.0, 3.8]);
        p.click([1.0, 1.0]);
        p.ctrl(Key::Z);
        p.ctrl(Key::Z);
    }),
    ("another tab", |p| {
        p.press("3D Model");
        p.ctrl(Key::D);
    }),
    ("another tab as Apply is pressed", |p| {
        let events = [p.on("Apply"), press_key(Key::L, Modifiers::COMMAND)].concat();
        p.act("Apply + Ctrl+L", events);
        p.rest(3);
    }),
    ("a toolpath's form", |p| {
        p.press("Profile toolpath");
        p.press("Close");
        p.key(Key::Escape);
    }),
    ("the nodes", |p| {
        p.key(Key::N);
        p.key(Key::Escape);
        p.key(Key::Escape);
    }),
];

/// Design and Machining, and going from one to the other.
pub(super) fn workspaces(p: &mut Player) {
    for persona in [Persona::Design, Persona::Machining] {
        for screen in ["shapes", "sample"] {
            p.start(&format!("{persona:?}, {screen}"), Start::on(screen).with(persona));
            for label in ["Machining", "Toolpath preview", "CNC machines", "Machine files", "Toolpath list", "Profile toolpath"] {
                p.press(label);
            }
            let events = [p.on("Design"), press_key(Key::F3, Modifiers::NONE)].concat();
            p.act("Design + F3", events);
            p.key(Key::F2);
            p.key(Key::C);
            p.key(Key::F12);
            p.key(Key::Escape);
            let events = [p.on("Machining"), press_key(Key::M, Modifiers::NONE)].concat();
            p.act("Machining + M", events);
            p.ctrl(Key::D);
            p.ctrl(Key::L);
            p.key(Key::F11);
            p.key(Key::F12);
            p.key(Key::F12);
            p.key(Key::PageUp);
            p.key(Key::PageDown);
            p.press("Design");
            p.press("Stock & origin...");
            p.press("Machining");
            p.press("Design");
            p.press("OK");
            p.key(Key::PageDown);
            p.key(Key::F2);
            p.press("Draw");
            p.press("Draw circle");
            p.press("Close");
        }
    }
}

/// Undo and redo, by key, button and menu, over every kind of change.
pub(super) fn undo(p: &mut Player) {
    p.start("undo and redo", Start::on("shapes"));
    p.drag([7.8, 3.0], [8.3, 3.4], Modifiers::NONE);
    p.key(Key::ArrowRight);
    p.key(Key::ArrowUp);
    p.key(Key::Delete);
    p.press("Undo");
    p.press("Undo");
    p.press("Redo");
    p.press("Edit");
    p.press("Undo");
    p.ctrl(Key::Z);
    let events = [p.on("Redo"), press_key(Key::Z, Modifiers::COMMAND)].concat();
    p.act("Redo + Ctrl+Z", events);
    p.ctrl(Key::Y);
    p.ctrl(Key::A);
    let events = [press_key(Key::Delete, Modifiers::NONE), press_key(Key::Z, Modifiers::COMMAND)].concat();
    p.act("Delete + Ctrl+Z", events);
    p.ctrl(Key::G);
    p.ctrl(Key::Z);
    let events = [p.on("Select all"), press_key(Key::Delete, Modifiers::NONE)].concat();
    p.act("Select all + Delete", events);
    p.ctrl(Key::Z);
    p.press("Stock & origin...");
    p.key(Key::Tab);
    p.press("Cancel");
    p.ctrl(Key::Z);

    p.start("undo with toolpaths", Start::on("sample"));
    p.press("Delete toolpath");
    p.ctrl(Key::Z);
    p.press("Preview toolpaths");
    p.ctrl(Key::Y);
    p.ctrl(Key::Z);
    p.key(Key::F2);
    p.ctrl(Key::A);
    p.key(Key::ArrowLeft);
    p.rest(2);
    p.press("Close");
    p.press("Recalculate all toolpaths");
    p.ctrl(Key::Z);
    p.ctrl(Key::Z);
    p.ctrl(Key::Y);
}

/// The windows that make a change and take it back by undoing it.
pub(super) fn undone_by_a_window(p: &mut Player) {
    p.start("variables a dimension can't meet", Start::on("dimension refused"));
    p.press("OK");
    p.press("OK");
    p.press("Cancel");
    p.ctrl(Key::Z);
    p.ctrl(Key::Z);
    p.ctrl(Key::Y);

    for screen in ["copies refused", "copies of a broken sum"] {
        p.start(screen, Start::on(screen));
        p.press("Make the copies");
        p.ctrl(Key::Z);
        p.ctrl(Key::Y);
        p.key(Key::Escape);
    }

    for (screen, label) in [("varcopy", "Make the copies"), ("variables", "OK")] {
        p.start(screen, Start::on(screen));
        p.press(label);
        p.ctrl(Key::Z);
        p.ctrl(Key::Y);
        let events = [p.on("Undo"), press_key(Key::Escape, Modifiers::NONE)].concat();
        p.act("Undo + Escape", events);
    }

    for (way, leave) in [
        ("Escape", (|p| p.key(Key::Escape)) as fn(&mut Player)),
        ("a click away", |p| p.click([2.0, 1.5])),
        ("Set Value", |p| p.press("Set Value")),
        ("Ctrl+Z", |p| p.ctrl(Key::Z)),
        ("Undo + Escape", |p| {
            let events = [p.on("Undo"), press_key(Key::Escape, Modifiers::NONE)].concat();
            p.act("Undo + Escape", events);
        }),
    ] {
        p.start(&format!("a dimension just made: {way}"), Start::on("shapes"));
        p.key(Key::Escape);
        p.press("Smart dimension");
        p.click([7.0, 5.0]);
        p.click([6.5, 6.0]);
        leave(p);
        p.ctrl(Key::Z);
        p.ctrl(Key::Y);
    }
}

/// What forms and windows leave behind: things picked, trouble found, an envelope, a rule chosen,
/// a carving being played.
pub(super) fn left_behind(p: &mut Player) {
    let ways = &WAYS_OUT[..2];
    for (way, leave) in ways.iter().chain(&WAYS_OUT[4..5]).chain(&WAYS_OUT[9..10]) {
        p.start(&format!("something picked: {way}"), Start::on("shapes"));
        p.key(Key::Escape);
        p.press("Smart dimension");
        p.click([7.0, 5.0]);
        leave(p);
        p.press("Drawing constraints");
        p.start(&format!("trouble found: {way}"), Start::on("shapes"));
        p.key(Key::Escape);
        p.press("Vector validator");
        p.press("Look for problems");
        leave(p);
        p.start(&format!("an envelope: {way}"), Start::on("shapes"));
        p.press("Distort object");
        p.press("Apply");
        p.drag([4.0, 3.75], [4.5, 4.5], Modifiers::NONE);
        leave(p);
        p.ctrl(Key::Z);
    }
    p.start("an envelope undone", Start::on("shapes"));
    p.press("Distort object");
    p.press("Apply");
    p.ctrl(Key::Z);
    for key in [Key::Z, Key::Y] {
        p.start(&format!("a rule chosen, Ctrl+{key:?}"), Start::on("rule chosen"));
        p.ctrl(key);
        p.key(Key::Delete);
        p.ctrl(Key::Z);
    }
    p.start("the job's size undone", Start::on("sample"));
    p.press("Stock & origin...");
    p.press("mm");
    p.press("OK");
    p.ctrl(Key::Z);
    p.ctrl(Key::Y);

    p.start("a carving played", Start::on("sample"));
    p.press("Preview toolpaths");
    for label in ["Carve it", "Back to start", "Step", "Play", "Pause", "Go to end"] {
        p.press(label);
    }
    p.press("Undo last");
    p.press("Start over");
    p.start("two keys at once", Start::on("shapes"));
    let keys = |a, b| [press_key(a, Modifiers::NONE), press_key(b, Modifiers::NONE)].concat();
    for (a, b) in [(Key::M, Key::Delete), (Key::R, Key::Escape), (Key::N, Key::M)] {
        p.act(&format!("{a:?} + {b:?}"), keys(a, b));
        p.ctrl(Key::Z);
        p.ctrl(Key::A);
    }
}

/// Copying, cutting and pasting, by key mostly.
pub(super) fn clipboard(p: &mut Player) {
    for (title, form) in [("no form", None), ("a form open", Some("Move")), ("a text box", Some("Draw rectangle"))] {
        p.start(&format!("copy and paste, {title}"), Start::on("shapes"));
        if let Some(label) = form {
            p.press(label);
        }
        p.act("Ctrl+C", vec![Event::Copy]);
        p.act("Ctrl+V", vec![Event::Paste("x".into())]);
        p.act("Ctrl+X", vec![Event::Cut]);
        p.act("Ctrl+V", vec![Event::Paste("x".into())]);
        p.ctrl(Key::Z);
        p.ctrl(Key::Z);
        let events = vec![Event::Copy, Event::Paste("x".into())];
        p.act("Ctrl+C + Ctrl+V", events);
        let events = [press_key(Key::Delete, Modifiers::NONE), vec![Event::Copy]].concat();
        p.act("Delete + Ctrl+C", events);
        let drawing = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50mm" height="50mm"><path d="M0 0 H30 V20 Z"/></svg>"#;
        p.act("Ctrl+V of another program's drawing", vec![Event::Paste(drawing.into())]);
        p.press("Copy");
        p.press("Paste");
        p.press("Cut");
        let events = [p.on("Paste"), press_key(Key::Z, Modifiers::COMMAND)].concat();
        p.act("Paste + Ctrl+Z", events);
    }
}

/// Toolpaths worked out away from the window, one a frame, then by threads.
pub(super) fn background(p: &mut Player) {
    for one_thread in [true, false] {
        let title = if one_thread { "one a frame" } else { "by threads" };
        let work = |p: &mut Player, label: &str| {
            if one_thread {
                p.press(label);
                p.rest(10);
            } else {
                p.press_and_wait(label);
            }
        };
        p.start(&format!("recalculating, {title}"), Start::on("sample").in_background(one_thread));
        p.ctrl(Key::A);
        p.key(Key::ArrowRight);
        work(p, "Recalculate all toolpaths");
        p.ctrl(Key::Z);
        work(p, "Recalculate all toolpaths");

        p.start(&format!("new toolpaths, {title}"), Start::on("shapes").in_background(one_thread).with(Persona::Machining));
        for label in ["Profile toolpath", "Pocket toolpath", "Drill toolpath"] {
            p.press(label);
            work(p, "Calculate");
            p.key(Key::F2);
            p.press("Toolpath list");
        }
        p.press("Edit toolpath");
        work(p, "Calculate");
        p.press("Design");
        p.ctrl(Key::Z);
        p.ctrl(Key::Y);
    }
    p.start("stopped, and pressed while it works", Start::on("sample").in_background(true));
    p.ctrl(Key::A);
    let events = [p.on("Recalculate all toolpaths"), press_key(Key::Delete, Modifiers::NONE)].concat();
    p.act("Recalculate + Delete", events);
    p.ctrl(Key::Z);
    p.rest(8);
    p.key(Key::ArrowRight);
    p.heading("Recalculate, then Stop");
    p.frame_of(p.on("Recalculate all toolpaths"));
    p.rest(1);
    p.press("Stop");
    p.rest(8);
}

/// How many parts the screens are played in.
const SCREEN_PARTS: usize = 4;

/// A part of the screens of src/ui/states/, each with the same few keys.
pub(super) fn screens(p: &mut Player, part: usize) {
    let screens = states::names().filter(|n| !SCREENS_LEFT_OUT.contains(n)).enumerate();
    for (n, name) in screens.filter(|(n, _)| n % SCREEN_PARTS == part) {
        let persona = [Persona::Both, Persona::Design, Persona::Machining][n % 3];
        p.start(&format!("screen {name}"), Start::on(name).with(persona));
        let events = [p.on("Close"), enter()].concat();
        p.act("Close (if any) + Enter", events);
        p.ctrl(Key::Z);
        p.key(Key::Escape);
        p.key(Key::ArrowDown);
        p.ctrl(Key::Y);
        p.act("Ctrl+A + Escape", [press_key(Key::A, Modifiers::COMMAND), press_key(Key::Escape, Modifiers::NONE)].concat());
    }
}

/// Starting, leaving and opening projects, and what asks before.
pub(super) fn projects(p: &mut Player) {
    p.start("a new project, confirmed", Start::on("start"));
    p.press("Start a new project");
    p.press("OK");
    p.start("a new project, given up", Start::on("start"));
    p.press("Start a new project");
    p.press("Cancel");
    p.start("a new project, Enter and Escape", Start::on("start"));
    p.press("Start a new project");
    p.key(Key::Enter);
    p.key(Key::Escape);
    for answer in ["Cancel", "Don't Save", "Save"] {
        p.start(&format!("leaving unsaved work: {answer}"), Start::on("shapes"));
        p.key(Key::ArrowRight);
        p.ctrl(Key::N);
        p.press(answer);
        p.key(Key::Escape);
        p.ctrl(Key::S);
        p.ctrl(Key::O);
        p.key(Key::Escape);
    }
    p.start("drawing", Start::on("shapes"));
    for (key, a, b) in [(Key::C, [5.0, 8.0], [5.5, 8.5]), (Key::Q, [1.0, 8.0], [2.0, 9.0]), (Key::Z, [1.0, 1.0], [6.0, 6.0])] {
        p.key(key);
        p.drag(a, b, Modifiers::NONE);
        p.key(Key::Enter);
        p.key(Key::Escape);
    }
    p.press("Draw lines");
    p.click([1.0, 5.0]);
    p.click([2.0, 6.0]);
    p.key(Key::Space);
    let a = p.spot([1.0, 2.0]);
    p.act("click + Escape", [click_at(a), press_key(Key::Escape, Modifiers::NONE)].concat());
    p.key(Key::N);
    p.drag([5.0, 5.0], [5.0, 6.0], Modifiers::NONE);
    p.ctrl(Key::M);
    p.drag([1.0, 1.0], [4.0, 5.0], Modifiers::NONE);
    p.key(Key::Escape);
    p.key(Key::Escape);
}

fn enter() -> Vec<Event> {
    press_key(Key::Enter, Modifiers::NONE)
}
