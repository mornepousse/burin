//! The monkeys: tests that do random things to Burin and check that it never falls over.
//!
//! - The file monkey takes good files of every kind Burin opens (projects, drawings, circuit boards,
//!   G-code, 3D models, post processors), damages them at random (bytes changed, cut, repeated,
//!   odd numbers put in) and opens them the way a dropped file is opened. Burin may refuse a file,
//!   but must not crash, hang, or keep shapes with impossible coordinates.
//! - The window monkey drives the whole program as a person would, at random: buttons, menus, boxes,
//!   keys, clicks and drags on the drawing, the wheel. After each action nothing may have crashed, the
//!   shapes must still be sound, and undoing then redoing must bring the same project back.
//!
//! Each run starts from a seed: the same seed does the very same things, so a failure printed with its
//! seed and its last actions can be played again. A short run is part of the tests; for a long one:
//!   BURIN_MONKEY_ROUNDS=2000 BURIN_MONKEY_STEPS=5000 BURIN_MONKEY_SEED=7 cargo test --release monkey -- --nocapture
//!
//! Tests never open the computer's file windows, never start other programs and keep their settings
//! in a folder of their own, so the monkeys can press anything.
//!
//! Only tests run these, so an `unwrap` or a `panic!` here is how a monkey says what it found.

use crate::ui::app::App;
use dice::Dice;
use file_monkey::{damaged, good_files, open_damaged};
use std::time::Instant;
use window_monkey::window_run;

mod dice;
mod file_monkey;
mod frames;
mod window_monkey;

/// Makes the quiet panic hook be put in place once only, however many monkeys run.
static QUIET_HOOK_ONCE: std::sync::Once = std::sync::Once::new();
thread_local! {
    /// Whether a panic on this thread prints nothing, because a monkey is catching it.
    static QUIET_PANICS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// Every point of every shape is a real number of a sane size.
fn shapes_are_sound(app: &App) -> Result<(), String> {
    for v in &app.work.doc.vectors {
        for p in v.paths.iter().flat_map(|p| p.pts.iter()) {
            if !p[0].is_finite() || !p[1].is_finite() || p[0].abs() > 1e12 || p[1].abs() > 1e12 {
                return Err(format!("shape {} has the point {p:?}", v.id()));
            }
        }
    }
    Ok(())
}

fn panic_text(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "a panic".into())
}

/// From now on a panic on this thread prints nothing: the monkey catches it and reports it itself.
/// Only this thread goes quiet. The other tests run beside it in the same program, and one that
/// fails must still say why.
fn panic_quietly_here() {
    QUIET_HOOK_ONCE.call_once(|| {
        let said = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET_PANICS.with(|q| q.get()) {
                said(info);
            }
        }));
    });
    QUIET_PANICS.with(|q| q.set(true));
}

#[test]
fn monkey_damaged_files_never_crash_burin() {
    let rounds = setting("BURIN_MONKEY_ROUNDS", 12) as usize;
    let seed = setting("BURIN_MONKEY_SEED", 1);
    let dir = std::env::temp_dir().join(format!("burin-monkey-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    let mut n = 0;
    for (k, (ending, good)) in good_files().into_iter().enumerate() {
        let mut dice = Dice::new(seed * 1000 + k as u64);
        // The good file itself first: it must open.
        for round in 0..=rounds {
            let bytes = if round == 0 { good.clone() } else { damaged(&good, &mut dice) };
            n += 1;
            if let Err(why) = open_damaged(ending, bytes.clone(), &dir, n) {
                let kept = dir.join(format!("failed-{n}.{ending}"));
                let _ = std::fs::write(&kept, &bytes);
                failures.push(format!("{ending} (seed {seed}, file {k}, round {round}): {why} — kept as {}", kept.display()));
                if failures.len() >= 20 {
                    break;
                }
            }
        }
    }
    if failures.is_empty() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(failures.is_empty(), "{} of {n} damaged files went wrong:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn monkey_random_use_of_the_window_never_crashes_burin() {
    let steps = setting("BURIN_MONKEY_STEPS", 250) as usize;
    let first = setting("BURIN_MONKEY_SEED", 1);
    for seed in first..first + 2 {
        window_run(seed, steps);
    }
}

/// Opens one file the way the file monkey does, to look into a failure it kept:
/// BURIN_PROBE=/tmp/x/failed-12.svg cargo test --release probe_a_kept_file -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_PROBE=<file> and run with --ignored"]
fn probe_a_kept_file() {
    let Ok(file) = std::env::var("BURIN_PROBE") else { return };
    let path = std::path::PathBuf::from(&file);
    let mut app = App::for_tests();
    let started = Instant::now();
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "crv3d" => println!("{:?}", app.open_project(&path).err()),
        "burin" => println!("{:?}", app.open_path(path.clone()).err()),
        _ => app.open_picked(path.clone()),
    }
    println!(
        "{} shapes, {:?}, {:?} {:?}",
        app.work.doc.vectors.len(),
        started.elapsed(),
        app.work.notices.message,
        app.work.notices.status
    );
}
