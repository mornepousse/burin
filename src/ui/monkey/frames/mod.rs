//! The frame recording: what the program does, frame after frame, compared with a recording kept in
//! tests/frames/. It is there for changes that only move the interface's code about: the same
//! clicks and keys must do the same things in the same frames.
//!
//! ```sh
//! cargo test --release frames                          # compares
//! BURIN_FRAMES_UPDATE=1 cargo test --release frames    # writes the recording again: read its `git diff`
//! ```
//!
//! A `==` line starts a part, in a new window; a `#` line says what is done; each line under it is a
//! frame, with what that frame changed (a part's first, what isn't as in the drawing "shapes"). Most
//! things done put several clicks and keys in one frame, as that is where the order of the program's
//! work shows. `project` stands for the whole project
//! as saved, `shown` for every word on the screen; BURIN_FRAMES_SHOWN=<folder> writes those words
//! there, frame after frame, to compare with those of another version.
//!
//! It is played by this same test program started again on its own, so that no other test's
//! language, settings or messages get in, and with empty folders for the person's files.

use crate::ui::app::Persona;
use app_seam::Start;
use player::Player;
use std::path::{Path, PathBuf};

mod app_seam;
mod player;
mod print;
mod scripts;
mod wander;

/// Says to the program started again which folder to play into.
const PLAY_INTO: &str = "BURIN_FRAMES_PLAY";

/// The lines shown before the first that differs.
const LINES_BEFORE: usize = 6;

/// A part of the recording, and what plays it.
type Run = (&'static str, fn(&mut Player));

const RUNS: &[Run] = &[
    ("left_forms", scripts::left_forms),
    ("workspaces", scripts::workspaces),
    ("undo", scripts::undo),
    ("undone_by_a_window", scripts::undone_by_a_window),
    ("left_behind", scripts::left_behind),
    ("clipboard", scripts::clipboard),
    ("background", scripts::background),
    ("screens", |p| scripts::screens(p, 0)),
    ("screens_2", |p| scripts::screens(p, 1)),
    ("screens_3", |p| scripts::screens(p, 2)),
    ("screens_4", |p| scripts::screens(p, 3)),
    ("projects", scripts::projects),
    ("random_1", |p| wander::wander(p, 1, Start::on("shapes"), 220)),
    ("random_2", |p| wander::wander(p, 2, Start::on("sample"), 220)),
    ("random_3", |p| wander::wander(p, 3, Start::on("shapes").with(Persona::Design), 220)),
    ("random_4", |p| wander::wander(p, 4, Start::on("sample").with(Persona::Machining), 220)),
    ("random_5", |p| wander::wander(p, 5, Start::on("shapes").with(Persona::Design).in_background(true), 220)),
    ("random_6", |p| wander::wander(p, 6, Start::on("sample").with(Persona::Machining).in_background(true), 220)),
];

#[test]
fn frames_go_as_recorded() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/frames");
    let scratch = std::env::temp_dir().join(format!("burin-frames-{}", std::process::id()));
    let played = scratch.join("played");
    std::fs::create_dir_all(&played).unwrap();
    play_apart(&scratch, &played);
    let mut wrong = Vec::new();
    for (name, _) in RUNS {
        let file = format!("{name}.txt");
        let now = std::fs::read_to_string(played.join(&file)).unwrap();
        if std::env::var_os("BURIN_FRAMES_UPDATE").is_some() {
            std::fs::create_dir_all(&kept).unwrap();
            std::fs::write(kept.join(&file), now).unwrap();
        } else {
            let before = std::fs::read_to_string(kept.join(&file)).unwrap_or_default().replace("\r\n", "\n");
            wrong.extend(first_difference(&before, &now).map(|d| format!("tests/frames/{file}, {d}")));
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(
        wrong.is_empty(),
        "{} of {} recordings differ (- as kept, + now):\n\n{}\nTo see all of it: BURIN_FRAMES_UPDATE=1 cargo test --release frames, then git diff tests/frames.",
        wrong.len(),
        RUNS.len(),
        wrong.join("\n")
    );
}

/// Started by the test above, in a process of its own.
#[test]
#[ignore = "played by frames_go_as_recorded"]
fn frames_played_apart() {
    let Some(folder) = std::env::var_os(PLAY_INTO).map(PathBuf::from) else { return };
    let play = |(name, run): &Run| {
        let mut player = Player::new(name);
        run(&mut player);
        std::fs::write(folder.join(format!("{name}.txt")), player.into_recording()).unwrap();
    };
    std::thread::scope(|s| RUNS.iter().for_each(|run| drop(s.spawn(move || play(run)))));
}

/// Plays every run in this same test program, started again for that alone.
fn play_apart(scratch: &Path, played: &Path) {
    let test = module_path!().split_once("::").expect("inside the program").1;
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([&format!("{test}::frames_played_apart"), "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env(PLAY_INTO, played)
        .envs(["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_DATA_DIRS"].map(|name| (name, scratch)))
        .status()
        .unwrap();
    assert!(status.success(), "the program playing the frames stopped: see above");
}

/// Where the two first differ, with the lines that lead there.
fn first_difference(kept: &str, now: &str) -> Option<String> {
    if kept == now {
        return None;
    }
    let (kept, now): (Vec<&str>, Vec<&str>) = (kept.lines().collect(), now.lines().collect());
    let at = kept.iter().zip(&now).take_while(|(a, b)| a == b).count();
    let mut said = format!("line {}:\n", at + 1);
    let part = now[..at.min(now.len())].iter().rposition(|l| l.starts_with("==")).filter(|i| i + LINES_BEFORE < at);
    for line in part.map(|i| now[i]).into_iter().chain(now[at.saturating_sub(LINES_BEFORE)..at].iter().copied()) {
        said.push_str(&format!("   {line}\n"));
    }
    for (mark, lines) in [("-", &kept), ("+", &now)] {
        said.push_str(&format!(" {mark} {}\n", lines.get(at).unwrap_or(&"(the end)")));
    }
    Some(said)
}
