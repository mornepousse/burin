//! Undo, saving and opening a project, its units and a new job's material.

use super::*;

/// How long a step of undo takes to keep on a big drawing, and what sixty of them weigh:
/// cargo test --release time_undo -- --ignored --nocapture
#[test]
#[ignore = "timing probe: prints durations and memory, run by hand"]
fn time_undo_on_a_big_drawing() {
    let memory = || {
        let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
        text.split_whitespace().nth(1).and_then(|w| w.parse::<f64>().ok()).unwrap_or(0.0) * 4096.0 / 1e6
    };
    let mut a = working();
    for i in 0..5000 {
        let c = [(i % 100) as f64, (i / 100) as f64];
        a.work.doc.add_vector(vec![Path::closed(geom::circle(c, 0.4))], Prim::Free);
    }
    let points: usize = a.work.doc.vectors.iter().flat_map(|v| &v.paths).map(|p| p.pts.len()).sum();
    let mut op = blank_op(OpKind::Pocket, "Pocket".into(), default_tools()[0].clone(), 0.1, Vec::new());
    op.paths = a.work.doc.vectors.iter().flat_map(|v| v.paths.clone()).collect();
    a.keep_calculated(vec![(op, Arc::new(Vec::new()))], None);
    let before = memory();
    let start = std::time::Instant::now();
    for k in 0..60 {
        a.work.checkpoint();
        a.work.doc.vectors[k].paths[0].pts[0][0] += 0.1;
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
    println!("5000 shapes, {points} points: {each:.2} ms a step, {:.0} MB for 60", memory() - before);
    let start = std::time::Instant::now();
    a.do_undo();
    println!("undoing: {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
}

#[test]
fn undo_and_redo_restore_shapes() {
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 1.0);
    a.work.delete_selected();
    assert!(a.work.doc.vectors.is_empty());
    a.do_undo();
    assert_eq!(a.work.doc.vectors.len(), 1);
    a.do_redo();
    assert!(a.work.doc.vectors.is_empty());
}

#[test]
fn project_files_round_trip_and_recalculate() {
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 1.0);
    a.start_op(OpKind::Profile);
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    let file = std::env::temp_dir().join(format!("burin-test-{}.burin", std::process::id()));
    a.save_to(file.clone()).unwrap();
    let mut b = App::for_tests();
    b.open_path(file.clone()).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(b.work.doc.vectors.len(), 1);
    assert_eq!(b.work.doc.toolpaths.len(), 1);
    assert!(!b.work.doc.toolpaths[0].moves().is_empty(), "paths come back after opening");
    assert!(b.open_path(PathBuf::from("/nonexistent/file.burin")).is_err());
}

#[test]
fn changing_units_converts_lengths() {
    let mut d = Doc::default();
    d.set_units(Units::Mm);
    assert!((d.job.width() - 254.0).abs() < 1e-9);
    d.set_units(Units::Inches);
    assert!((d.job.width() - 10.0).abs() < 1e-9);
}

/// A thread, tabs put by hand and a carved picture follow the job into the other unit.
#[test]
fn changing_units_converts_threads_tabs_and_pictures() {
    let mm = default_tools().into_iter().find(|t| t.metric).unwrap();
    let mut op = toolpath::blank_op(OpKind::Thread, "t".into(), mm, 5.0, vec![Path::closed(geom::circle([50.8, 25.4], 5.0))]);
    (op.thread_pitch, op.thread_depth) = (1.5, 0.92);
    op.tab_spots = vec![[50.8, 30.4], [25.4, 76.2]];
    op.photo = Some(crate::cam::photo::PhotoSource {
        file: "p".into(),
        at: [25.4, 50.8],
        size: [101.6, 76.2],
        ..crate::cam::photo::PhotoSource::default()
    });
    let mut a = working();
    a.work.doc.set_units(Units::Mm);
    a.keep_calculated(vec![(op, Arc::new(Vec::new()))], None);
    a.work.doc.set_units(Units::Inches);
    let op = &a.work.doc.toolpaths[0].op;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(near(op.paths[0].pts[0][0], 55.8 / 25.4), "the shape itself was already converted");
    let mut wrong = Vec::new();
    if !near(op.thread_pitch, 1.5 / 25.4) {
        wrong.push(format!("thread_pitch {}", op.thread_pitch));
    }
    if !near(op.thread_depth, 0.92 / 25.4) {
        wrong.push(format!("thread_depth {}", op.thread_depth));
    }
    if !(near(op.tab_spots[0][0], 2.0)
        && near(op.tab_spots[0][1], 30.4 / 25.4)
        && near(op.tab_spots[1][0], 1.0)
        && near(op.tab_spots[1][1], 3.0))
    {
        wrong.push(format!("tab_spots {:?}", op.tab_spots));
    }
    let photo = op.photo.as_ref().unwrap();
    if !(near(photo.at[0], 1.0) && near(photo.at[1], 2.0)) {
        wrong.push(format!("photo.at {:?}", photo.at));
    }
    if !(near(photo.size[0], 4.0) && near(photo.size[1], 3.0)) {
        wrong.push(format!("photo.size {:?}", photo.size));
    }
    assert!(wrong.is_empty(), "left in millimetres: {}", wrong.join(", "));
}

/// A new job starts from the last new job's material, but not
/// from its highest 3D detail, and never from another job's zero offset.
#[test]
fn a_new_job_takes_the_last_new_jobs_material() {
    let mut last = Job::default();
    last.units = Units::Mm;
    last.set_width(300.0);
    last.set_height(200.0);
    last.set_thickness(12.0);
    last.z_on_bed = true;
    last.datum = Datum::Centre;
    last.resolution = 3;
    let saved = NewJob::of(&last);
    assert_eq!(saved.resolution, None, "the highest detail isn't kept");
    let mut next = Job::default();
    next.set_offset([1.0, 2.0]);
    saved.apply(&mut next);
    assert_eq!(
        (next.units, next.width(), next.height(), next.thickness(), next.z_on_bed, next.datum),
        (Units::Mm, 300.0, 200.0, 12.0, true, Datum::Centre)
    );
    assert_eq!(next.resolution, 0);
    assert_eq!(next.offset(), [1.0, 2.0], "its own offset stays");
    last.resolution = 2;
    NewJob::of(&last).apply(&mut next);
    assert_eq!(next.resolution, 2);
    // It goes through its file and back unchanged.
    let text = serde_json::to_string(&NewJob::of(&last)).unwrap();
    assert_eq!(serde_json::from_str::<NewJob>(&text).unwrap(), NewJob::of(&last));
}

#[test]
fn datum_and_bed_zero_reach_the_gcode() {
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 1.0);
    a.start_op(OpKind::Drill);
    a.calculate_op();
    a.work.doc.job.datum = Datum::Centre;
    a.work.doc.job.z_on_bed = true;
    let text = a.gcode_text(None).unwrap();
    assert!(text.contains("X0.0000 Y0.0000 Z0.0000"), "drill bottom at centre, on the bed:\n{text}");
}
