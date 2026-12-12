//! Post processors and CNC machines in the save form.

use super::*;

#[test]
fn a_loaded_post_processor_shows_in_the_save_form_with_its_limits() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let def = crate::cam::postp::PostDef::parse(
        "POST_NAME = \"Shop Router\"\nFILE_EXTENSION = \"tap\"\nSUBSTITUTE = \"x\"\nbegin RAPID_MOVE\n\"G0\"\nbegin FEED_MOVE\n\"G1\"\n",
        &|_| None,
    )
    .unwrap();
    h.state_mut().machining.machine_files.posts.loaded.push(def);
    h.state_mut().machining.machine_files.posts.index = toolpath::POSTS.len();
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::Save;
    h.run();
    h.get_by_label("Add .pp files...");
    h.get_by_label("Add a folder...");
    h.get_by_label("Writes .tap files in the job's unit (inches).");
    h.get_by_label("Arcs are written as short straight lines.");
    assert!(h.query_by_label("SUBSTITUTE is not applied.").is_none());
    click(&mut h, "Remove this post processor");
    assert!(h.state().machining.machine_files.posts.loaded.is_empty());
    assert_eq!(h.state().machining.machine_files.posts.index, 0);
}

#[test]
fn a_folder_of_post_processors_is_read_with_its_subfolders() {
    let dir = std::env::temp_dir().join(format!("burin-post-folders-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("01-Misc/deep")).unwrap();
    for f in ["a.pp", "notes.txt", "01-Misc/b.pp", "01-Misc/deep/c.PP"] {
        std::fs::write(dir.join(f), "x").unwrap();
    }
    let names: Vec<String> =
        crate::ui::app::PostsState::files_in(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(names, ["a.pp", "b.pp", "c.PP"]);
}

/// The person asked for a tab of CNC machines in Machining: each keeps its post processor, its
/// travel, its speeds and acceleration. The one in use picks the post processor, checks the job and
/// gives the machining time.
#[test]
fn a_cnc_machine_picks_the_post_checks_the_job_and_times_it() {
    let mut h = square_with_profile();
    h.state_mut().set_persona(crate::ui::app::Persona::Machining);
    h.run();
    click(&mut h, "CNC machines");
    assert!(matches!(h.state().machining.right, RightMode::Machines));
    h.get_by_label_contains("No machine yet");
    click(&mut h, "Add a machine");
    assert_eq!(h.state().machining.machine_files.machines.list.len(), 1);
    assert_eq!(h.state().machining.machine_files.machines.edit, Some(0));
    // Its post processor is another one than the file form's; using it chooses that one.
    let other = h.state().machining.machine_files.posts.name(3);
    assert_ne!(h.state().machining.machine_files.posts.index, 3);
    h.state_mut().machining.machine_files.machines.list[0].post = other.clone();
    let plain = h.state().toolpath_seconds(&h.state().work.doc.toolpaths[0].clone(), toolpath::RAPID_RATE_MM);
    click(&mut h, "Use this machine");
    assert_eq!(h.state().machining.machine_files.machines.chosen, Some(0));
    assert_eq!(h.state().machining.machine_files.posts.index, 3);
    h.get_by_label_contains("fit this machine");
    // The toolpath's form says when its tool is past the machine, in the checks' words.
    h.state_mut().machining.machine_files.machines.list[0].max_feed = 1.0;
    h.state_mut().work.selection.toolpath = Some(0);
    h.state_mut().edit_toolpath();
    h.run();
    h.get_by_label_contains("past the machine's fastest cut");
    h.state_mut().machining.machine_files.machines.list[0].max_feed = 0.0;
    h.state_mut().machining.right = RightMode::Machines;
    h.run();
    // The time now follows the machine: a slow one takes longer.
    let t = h.state().work.doc.toolpaths[0].clone();
    let fast = h.state().toolpath_seconds(&t, toolpath::RAPID_RATE_MM);
    assert!(fast > 0.0 && (fast - plain).abs() > 1e-6, "{fast} vs {plain}");
    h.state_mut().machining.machine_files.machines.list[0].accel = 5.0;
    let slow = h.state().toolpath_seconds(&t, toolpath::RAPID_RATE_MM);
    assert!(slow > fast, "{slow} > {fast}");
    // A machine too small for the material says so, here and in the checks.
    let width = h.state().work.doc.job.width();
    let mm = if h.state().work.doc.job.units == crate::project::Units::Mm { 1.0 } else { 25.4 };
    h.state_mut().machining.machine_files.machines.list[0].travel[0] = width * mm / 2.0;
    h.run();
    h.get_by_label_contains("past the machine's");
    let found = crate::ui::toolpaths::checks::check_all(h.state(), None);
    assert!(found.iter().any(|f| f.text.contains("past the machine's")), "{:?}", found.iter().map(|f| &f.text).collect::<Vec<_>>());
    // The file form chooses either a post processor or a machine: here the machine, with its post.
    h.state_mut().machining.right = RightMode::Save;
    h.run();
    h.get_by_label_contains(&format!("Written with {other}."));
    // Choosing a post processor straight away leaves the machine out.
    click(&mut h, "A post processor");
    assert_eq!(h.state().machining.machine_files.machines.chosen, None);
    assert!(h.query_by_label_contains("Written with").is_none());
    let t = h.state().work.doc.toolpaths[0].clone();
    assert!((h.state().toolpath_seconds(&t, toolpath::RAPID_RATE_MM) - plain).abs() < 1e-9, "the usual estimate again");
    // And the machine again.
    click(&mut h, "A CNC machine");
    assert_eq!(h.state().machining.machine_files.machines.chosen, Some(0));
    assert_eq!(h.state().machining.machine_files.posts.index, 3);
    // The job sheet names it and times the job with it.
    let sheet = h.state().job_sheet_html("job");
    assert!(sheet.contains("Machine 1") && sheet.contains("Estimates for Machine 1"), "the job sheet names the machine");
    // From its tab, going back to a post processor chosen straight away.
    h.state_mut().machining.right = RightMode::Machines;
    h.run();
    click(&mut h, "Choose a post processor instead");
    assert_eq!(h.state().machining.machine_files.machines.chosen, None);
    assert!(!h.state().job_sheet_html("job").contains("Machine 1"));
    // A machine whose post processor file isn't loaded says so and keeps the one there was.
    h.state_mut().machining.machine_files.machines.list[0].post = "Not loaded (*.tap)".into();
    h.state_mut().use_machine(0);
    assert_eq!(h.state().machining.machine_files.posts.index, 3);
    assert!(h.state().work.notices.status.contains("isn't loaded"), "{}", h.state().work.notices.status);
    // Duplicating twice gives each copy a name of its own; a name already taken is pointed out.
    h.state_mut().machining.machine_files.machines.edit = Some(0);
    h.state_mut().machining.right = RightMode::Machines;
    h.run();
    click(&mut h, "Duplicate");
    h.state_mut().machining.machine_files.machines.edit = Some(0);
    h.run();
    click(&mut h, "Duplicate");
    let names: Vec<String> = h.state().machining.machine_files.machines.list.iter().map(|m| m.name.clone()).collect();
    assert_eq!(names, ["Machine 1", "Machine 1 (copy)", "Machine 1 (copy) 2"]);
    h.state_mut().machining.machine_files.machines.list[2].name = "Machine 1".into();
    h.run();
    h.get_by_label_contains("a name of its own");
    h.state_mut().machining.machine_files.machines.list.truncate(1);
    h.state_mut().machining.machine_files.machines.edit = Some(0);
    // Loading post processor files leaves the machine in use writing with its own.
    h.state_mut().machining.machine_files.machines.list[0].post = other.clone();
    h.state_mut().use_machine(0);
    let dir = std::env::temp_dir().join(format!("burin-machine-pp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pp = dir.join("mine.pp");
    std::fs::write(&pp, "POST_NAME = \"Mine (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nVAR X_POSITION = [X|C| X|1.3]\nVAR Y_POSITION = [Y|C| Y|1.3]\nVAR Z_POSITION = [Z|C| Z|1.3]\nbegin HEADER\n\"G21\"\nbegin RAPID_MOVE\n\"G0 [X] [Y] [Z]\"\nbegin FEED_MOVE\n\"G1 [X] [Y] [Z]\"\n").unwrap();
    h.state_mut().report_loaded_posts(vec![pp]);
    assert!(!h.state().machining.machine_files.posts.loaded.is_empty(), "{:?}", h.state().work.notices.message);
    assert_eq!(h.state().machining.machine_files.posts.index, 3, "still the machine's own");
    // Deleting it leaves no machine in use.
    h.run();
    click(&mut h, "Delete");
    assert!(h.state().machining.machine_files.machines.list.is_empty());
    assert_eq!(h.state().machining.machine_files.machines.chosen, None);
}

/// The person asked for more post processors out of the box: the list carries those that come
/// with Burin, after its own formats; one of them can be saved as a copy to adapt, not removed.
#[test]
fn post_processors_that_come_with_burin_are_in_the_list() {
    let mut h = square_with_profile();
    let names: Vec<String> =
        h.state().machining.machine_files.posts.order().into_iter().map(|i| h.state().machining.machine_files.posts.name(i)).collect();
    for expected in ["LinuxCNC (*.ngc)", "Mach4 (*.tap)", "UCCNC (*.nc)", "FluidNC (*.nc)", "Masso G3 (*.nc)", "ShopBot (mm) (*.sbp)"] {
        assert!(names.iter().any(|n| n == expected), "{expected} in {names:?}");
    }
    assert_eq!(names[..toolpath::POSTS.len()], toolpath::POSTS.map(|p| p.0.to_string()), "Burin's own first");
    let linuxcnc = (0..h.state().machining.machine_files.posts.count())
        .find(|i| h.state().machining.machine_files.posts.name(*i) == "LinuxCNC (*.ngc)")
        .unwrap();
    h.state_mut().machining.machine_files.posts.index = linuxcnc;
    h.state_mut().machining.right = RightMode::Save;
    h.run();
    h.get_by_label_contains("Comes with Burin");
    h.get_by_label("Save a copy to adapt...");
    assert!(h.query_by_label("Remove this post processor").is_none(), "it can't be taken out of the list");
    h.get_by_label("Corner tolerance for LinuxCNC (G64 P)");
    // Its file: LinuxCNC's own extension, in the job's unit.
    assert_eq!(h.state().machining.machine_files.posts.extension(linuxcnc), "ngc");
    let text = h.state().gcode_text(None).unwrap();
    let code = if h.state().work.doc.job.units == crate::project::Units::Mm { "G21" } else { "G20" };
    assert!(text.contains(code) && text.contains("M30"), "{text}");
    // A machine can take it too.
    h.state_mut().machining.right = RightMode::Machines;
    h.run();
    click(&mut h, "Add a machine");
    h.state_mut().machining.machine_files.machines.list[0].post = "LinuxCNC (*.ngc)".into();
    h.state_mut().use_machine(0);
    assert_eq!(h.state().machining.machine_files.posts.index, linuxcnc);
}

/// The post processors chosen last come first in the list, the newest at the top, five at most.
#[test]
fn recent_post_processors_come_first() {
    let mut h = square_with_profile();
    for k in [2, 3, 2, 4, 5, 6, 0] {
        h.state_mut().machining.machine_files.posts.index = k;
        h.state_mut().machining.machine_files.posts.note_recent();
    }
    assert_eq!(h.state().machining.machine_files.posts.recent_places(), vec![0, 6, 5, 4, 2], "newest first, no twice, five at most");
    h.state_mut().machining.right = RightMode::Save;
    h.run();
}
