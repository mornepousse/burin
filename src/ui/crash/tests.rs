//! Tests of the crash folder.

use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("burin-crash-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn report(message: &str) -> Report {
    Report {
        format: REPORT_FORMAT.into(),
        kind: "panic".into(),
        message: message.into(),
        signature: signature("panic", "here", message),
        version: "1".into(),
        ..Default::default()
    }
}

#[test]
fn dates_come_out_right() {
    assert_eq!(stamp(0), "1970-01-01 00:00:00");
    assert_eq!(stamp(951782400), "2000-02-29 00:00:00");
    assert_eq!(stamp(1794041400), "2026-11-07 08:50:00");
}

#[test]
fn the_same_fault_counts_up_whatever_its_numbers() {
    assert_eq!(signature("panic", "a.rs:1", "index 5 out of range"), signature("panic", "a.rs:1", "index 77 out of range"));
    assert_ne!(signature("panic", "a.rs:1", "index"), signature("panic", "b.rs:1", "index"));
    let dir = scratch("count");
    save_in(&dir, report("index 5"), 1000);
    save_in(&dir, report("index 6"), 2000);
    save_in(&dir, report("something else"), 3000);
    let all = list_in(&dir);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].message, "something else", "the newest comes first");
    assert_eq!(all[1].count, 2);
    assert_eq!(all[1].first_seen, stamp(1000));
    assert_eq!(all[1].last_seen, stamp(2000));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_and_extra_reports_go() {
    let dir = scratch("tidy");
    let now = 200 * 86400;
    for i in 0..25 {
        save_in(&dir, report(&format!("fault {}", "x".repeat(i))), now + i as u64);
    }
    assert_eq!(list_in(&dir).len(), MOST_REPORTS_KEPT);
    assert!(list_in(&dir).iter().all(|r| r.message.len() >= 11), "the oldest went");
    tidy_in(&dir, now + (MOST_DAYS_KEPT + 1) * 86400);
    assert!(list_in(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_log_tells_how_the_last_run_ended() {
    let closed = format!("Burin 1.0 on linux x86_64\nSystem: linux\nTrying: graphics\nDrawing: graphics\n{}\n", crate::ui::startup::CLOSED);
    assert!(died_last_time(&closed, "1.0").is_none());
    assert!(died_last_time("", "1.0").is_none());
    // A panic has its own report already, and another version's log says nothing about this one.
    assert!(died_last_time("Burin 1.0 on linux\nDrawing: graphics\nCrash: boom\n", "1.0").is_none());
    assert!(died_last_time("Burin 0.9 on linux\nDrawing: graphics\n", "1.0").is_none());

    let running = died_last_time(
        "Burin 1.0 on linux\nSystem: 8 threads\nTrying: graphics\nGraphics card: Some Card\nThe window is showing.\nDrawing: graphics\n",
        "1.0",
    )
    .unwrap();
    assert_eq!(running.kind, "unclean_exit");
    assert_eq!(running.location, "while running");
    assert_eq!(running.graphics, "Some Card");
    assert_eq!(running.system, "8 threads");

    let opening = died_last_time("Burin 1.0 on linux\nTrying: opengl\n", "1.0").unwrap();
    assert_eq!(opening.location, "opening: Trying: opengl");
    assert!(opening.message.contains("opening"));

    let native = died_last_time(
        "Burin 1.0 on windows\nTrying: graphics\nCrash outside the program's code: 0xc0000005 at 0x1 in driver.dll\n",
        "1.0",
    )
    .unwrap();
    assert!(native.message.contains("driver.dll"));
}

#[test]
fn a_backtrace_keeps_what_matters_and_not_the_home_folder() {
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap();
    let raw = format!("   0: std::backtrace_rs::backtrace::trace\n             at /rustc/abc/x.rs:1:2\n   1: std::panicking::begin_panic\n   2: core::panicking::panic_fmt\n   3: burin::toolpath::generate\n             at {home}/code/src/toolpath.rs:12:3\n   4: burin::main\n");
    let frames = clean_frames(&raw);
    assert_eq!(frames, ["burin::toolpath::generate (~/code/src/toolpath.rs:12:3)", "burin::main"]);
    assert_eq!(without_home(&format!("open {home}/job.burin failed")), "open ~/job.burin failed");
}

#[test]
fn the_text_of_a_report_is_readable() {
    let mut r = report("boom");
    r.location = "a.rs:1:2".into();
    r.recent_actions = vec!["Save".into()];
    r.backtrace = vec!["burin::main".into()];
    let text = r.text();
    for part in ["boom", "Where: a.rs:1:2", "Last actions:", "  Save", "Backtrace:", "  burin::main"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert_eq!(report(&"long ".repeat(50)).headline().chars().count(), 93);
}

#[test]
fn a_panic_message_keeps_no_path() {
    for (said, kept) in [
        ("could not open '/home/ann/Mes Documents/Client X/plan.dxf': no such file", "could not open '<path>': no such file"),
        ("could not open /home/ann/Mes Documents/Client X/plan.dxf", "could not open <path>"),
        ("failed (C:\\Users\\ann\\Mes Documents\\Client X\\a.dxf) twice", "failed (<path>) twice"),
        ("failed C:\\Users\\ann\\Mes Documents\\a.dxf", "failed <path>"),
        ("error at \"\\\\srv\\share\\Client X\\x.dxf\" now", "error at \"<path>\" now"),
        ("line one ~/Client X/p.dxf\nline two 1/2 https://burin.cc/app", "line one <path>\nline two 1/2 https://burin.cc/app"),
    ] {
        let out = without_paths(said);
        assert_eq!(out, kept);
        assert!(!out.contains("Client") && !out.contains("Documents") && !out.contains("ann"), "{out}");
    }
    let r = base_report("Crash", "failed on /tmp/Secret-Client/plan.dxf", "src/a.rs:1:1");
    assert!(!r.text().contains("Secret-Client"), "{}", r.text());
}
