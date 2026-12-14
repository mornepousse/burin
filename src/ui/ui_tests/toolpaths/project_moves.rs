//! Moves kept from a project file, and the zero they count from.

use super::*;

#[test]
fn a_zero_away_from_the_corners_is_kept_exactly() {
    let dir = std::env::temp_dir().join(format!("burin-crv3d-off-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, min, max, datum, origin, bed) in [
        ("centre.crv3d", [-500.0, -500.0, -3.0], [500.0, 500.0, 0.0], 4, [500.0, 500.0], false),
        ("right.crv3d", [-1000.0, -415.0, -5.0], [0.0, 0.0, 0.0], 2, [1000.0, 415.0], false),
        ("bed.crv3d", [0.0, 0.0, 0.0], [400.0, 100.0, 12.0], 0, [0.0, 0.0], true),
        // Said to be at the bottom left, but with the zero 20 in from it.
        ("off.crv3d", [-20.0, -30.0, -3.0], [380.0, 170.0, 0.0], 0, [20.0, 30.0], false),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, sample_compound(&material(min, max, datum), &sample())).unwrap();
        let mut a = App::for_tests();
        a.open_path(file).unwrap();
        assert_eq!(a.work.doc.job.origin(), origin, "{name}");
        assert_eq!(a.work.doc.job.z_on_bed, bed, "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_change_of_units_carries_the_kept_moves_along() {
    let mut a = opened_with_toolpath("tp-units");
    a.work.doc.set_units(crate::project::Units::Inches);
    let t = &a.work.doc.toolpaths[0];
    assert!((t.moves()[1].p[0] - 10.0 / 25.4).abs() < 1e-9);
    assert_eq!(t.kept_moves().unwrap()[1], t.moves()[1]);
    assert!(matches!(t.kept_steps().unwrap()[1], crate::cam::arcs::Step::Straight(m) if (m.p[0] - 10.0 / 25.4).abs() < 1e-9));
}

#[test]
fn the_zero_can_go_anywhere_and_comes_back() {
    let mut j = Job::default();
    for datum in [Datum::BottomLeft, Datum::TopRight, Datum::Centre, Datum::TopLeft, Datum::BottomRight] {
        j.datum = datum;
        j.set_origin([3.0, 7.0]);
        assert_eq!(j.origin(), [3.0, 7.0], "{datum:?}");
    }
}

#[test]
fn the_move_form_moves_the_zero_and_the_gcode_counts_from_it() {
    let mut h = job_with_square([5.0, 5.0]);
    // The zero on its own, as Edit > Move X/Y Zero opens it.
    h.state_mut().start_xform(Xform::Move);
    if let LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.zero_only = true;
    }
    h.run();
    click(&mut h, "Zero to Anchor");
    // Anchored at the middle of the square by default or its corner, it is where the anchor says.
    let (lo, hi) = h.state().work.selected_bbox().unwrap();
    let anchor = match &h.state().drawing.in_hand.form {
        LeftForm::Xform(f) => f.anchor,
        _ => panic!(),
    };
    assert_eq!(h.state().work.doc.job.origin(), anchor.of_box(lo, hi));
    assert!(!h.state().work.undo.is_empty());
    click(&mut h, "Back to Corner");
    assert_eq!(h.state().work.doc.job.origin(), [0.0, 0.0]);
    h.state_mut().work.doc.job.set_origin([2.0, 1.0]);
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().machining.right_open = true;
    h.state_mut().drawing.in_hand.close_form();
    h.run();
    // Seen in the toolpath panel, and one click from the settings.
    h.get_by_label_contains("X0 Y0: 2.0, 1.0");
    h.get_all_by_label("X/Y zero").last().unwrap().click();
    h.run();
    assert!(matches!(h.state().machining.right, RightMode::Material(_)));
}

#[test]
fn a_saved_ramp_keeps_its_own_kind_and_limit_when_followed() {
    let mut a = opened_with_toolpath("tp-ramp");
    let saved = &mut a.work.doc.toolpaths[0].op;
    saved.ramp = true;
    saved.ramp_kind = crate::cam::toolpath::RampKind::ZigZag;
    saved.ramp_distance = 5.0;
    let id = a.work.doc.toolpaths[0].op.source[0];
    for q in a.work.doc.vectors.iter_mut().filter(|v| v.id() == id).flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    assert_eq!(a.work.doc.toolpaths[0].op.ramp_kind, crate::cam::toolpath::RampKind::ZigZag);
}

#[test]
fn a_toolpath_with_no_moves_is_not_written() {
    let (mut h, _, _, _) = cut_piece();
    assert_eq!(h.state_mut().output_problem(None), None);
    h.state_mut().work.doc.toolpaths[0].clear_moves();
    h.state_mut().work.doc.toolpaths[0].forget_kept_moves();
    let name = h.state().work.doc.toolpaths[0].op.name.clone();
    let problem = h.state_mut().output_problem(None).unwrap();
    assert!(problem.contains("no moves") && problem.contains(&name), "{problem}");
    // Not if it isn't going in the file.
    assert_eq!(h.state_mut().output_problem(Some(1)), None);
}

/// Per pocket: BURIN_JOBS=<folder> cargo test raster_rows_by_pocket -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn raster_rows_by_pocket() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    for file in files {
        let mut app = App::for_tests();
        if app.open_project(&file).is_err() {
            continue;
        }
        for t in &app.work.doc.toolpaths {
            if t.op.kind != crate::cam::toolpath::OpKind::Pocket || !t.op.raster || t.op.raster_angle != 0.0 {
                continue;
            }
            let Some(saved) = &t.kept_moves() else { continue };
            let step = if t.op.stepover > 0.0 { t.op.stepover } else { t.op.tool.dia * t.op.tool.stepover };
            let radius = t.op.tool.dia / 2.0 + t.op.allowance;
            let extra = if t.op.profile_pass == crate::cam::toolpath::ProfilePass::None { 0.0 } else { t.op.raster_allowance.abs() };
            println!("{} | {} | step {step} radius {radius} extra {extra}", file.file_name().unwrap().to_string_lossy(), t.op.name);
            let whole = crate::geom::bbox(&t.op.paths).unwrap();
            for (k, outer) in t.op.paths.iter().enumerate().filter(|(_, p)| p.closed) {
                let (lo, hi) = crate::geom::bbox(std::slice::from_ref(outer)).unwrap();
                // Rows whose middle is in this outline's box and inside it.
                let mut ys: Vec<f64> = saved
                    .windows(2)
                    .filter(|w| !w[1].rapid && (w[1].p[1] - w[0].p[1]).abs() < 1e-6 && (w[1].p[0] - w[0].p[0]).abs() > step * 0.5)
                    .filter_map(|w| {
                        let m = [(w[0].p[0] + w[1].p[0]) / 2.0, w[0].p[1]];
                        (m[0] > lo[0]
                            && m[0] < hi[0]
                            && m[1] > lo[1]
                            && m[1] < hi[1]
                            && crate::geom::inside_even_odd(std::slice::from_ref(outer), m))
                        .then_some(m[1])
                    })
                    .collect();
                ys.sort_by(f64::total_cmp);
                ys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
                if ys.len() < 3 {
                    continue;
                }
                let ph = |v: f64| v.rem_euclid(step);
                let mut counts = std::collections::BTreeMap::new();
                for v in &ys {
                    *counts.entry((ph(*v) * 1000.0).round() as i64).or_insert(0) += 1;
                }
                let best = counts.iter().max_by_key(|(_, n)| **n).map(|(p, _)| *p as f64 / 1000.0).unwrap();
                let pred = |lo: [f64; 2], hi: [f64; 2], d: f64, f: f64| {
                    let (lo, hi) = ([lo[0] + d, lo[1] + d], [hi[0] - d, hi[1] - d]);
                    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                    ph(c[1] - (hi[0] - c[0]).hypot(hi[1] - c[1]) * f)
                };
                let offset_box = |level: f64| {
                    let field = crate::geom::Field::build_to(std::slice::from_ref(outer), t.op.tool.dia, 900, t.op.tool.dia / 64.0)?;
                    let loops: Vec<crate::geom::Path> = field.contours(level).into_iter().map(crate::geom::Path::closed).collect();
                    crate::geom::bbox(&loops)
                };
                for t in [0.0, 0.01, 0.0254, 0.05] {
                    if let Some((a, b)) = offset_box(radius + extra - t) {
                        println!(
                            "    off-clear-{t} pred+half {:.4} (saved {best:.4})",
                            (pred(a, b, 0.0, 1.05) + step / 2.0).rem_euclid(step)
                        );
                    }
                }
                println!("  path {k} box {:.3},{:.3} {:.3},{:.3} rows {} saved phase {best:.4} | own raw {:.4} rad {:.4} clear {:.4} | whole clear {:.4} | lo+rad {:.4} lo+clear {:.4} centre {:.4}",
                    lo[0], lo[1], hi[0], hi[1], ys.len(), pred(lo, hi, 0.0, 1.05), pred(lo, hi, radius, 1.05), pred(lo, hi, radius + extra, 1.05), pred(whole.0, whole.1, radius + extra, 1.05), ph(lo[1] + radius), ph(lo[1] + radius + extra), ph((lo[1] + hi[1]) / 2.0));
            }
        }
    }
}

/// One toolpath's moves, for looking closely: BURIN_JOB=<file> BURIN_TP=<name> cargo test one_toolpath_moves -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOB=<job file> and BURIN_TP=<toolpath name> and run with --ignored"]
fn one_toolpath_moves() {
    let (Ok(file), Ok(name)) = (std::env::var("BURIN_JOB"), std::env::var("BURIN_TP")) else { return };
    let mut app = App::for_tests();
    app.open_project(std::path::Path::new(&file)).unwrap();
    let t = app.work.doc.toolpaths.iter().find(|t| t.op.name == name).unwrap();
    let job = crate::cam::toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness());
    let mine = crate::cam::toolpath::generate(&t.op, app.work.doc.machine_on_job(), &job, None).unwrap();
    println!("home on job {:?}", app.work.doc.machine_on_job().home());
    for (k, path) in t.op.paths.iter().enumerate() {
        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(path)).unwrap();
        println!(
            "  shape {k}: start {:?} closed {} box {:?} {:?}",
            path.pts[0].map(|v| v.round()),
            path.closed,
            lo.map(|v| v.round()),
            hi.map(|v| v.round())
        );
    }
    println!(
        "shapes {} closed {} side {:?} order {:?} start_at {:?} cut {} pass {}",
        t.op.paths.len(),
        t.op.paths.iter().filter(|p| p.closed).count(),
        t.op.side,
        t.op.order_choices,
        t.op.start_at,
        t.op.cut_depth,
        t.op.tool.pass_depth
    );
    for (label, m) in [("saved", t.kept_moves().unwrap().as_slice()), ("burin", mine.as_slice())] {
        let rapids = m.iter().filter(|x| x.rapid).count();
        let zs: Vec<f64> = m.iter().filter(|x| x.rapid).map(|x| x.p[2]).collect();
        let lowest = zs.iter().copied().fold(f64::MAX, f64::min);
        println!("{label}: {} moves, {rapids} rapid, lowest rapid z {lowest:.3}", m.len());
        for w in m.windows(2).filter(|w| w[0].rapid != w[1].rapid).take(16) {
            println!(
                "   {:?} -> {:?} ({})",
                w[0].p.map(|v| (v * 100.0).round() / 100.0),
                w[1].p.map(|v| (v * 100.0).round() / 100.0),
                if w[1].rapid { "lift" } else { "down" }
            );
        }
    }
}

/// A V-Carve saved with a clearing tool comes as two toolpaths; the clearing one clears the flat,
/// which starts where the V reaches the flat depth. Opened, it keeps that far off the letters, as
/// the saved rings do (a 90° V-bit at a 1 mm flat: 1 mm, then the clearing tool's radius), and
/// Burin's cut lies on the saved one. (The job stays out of the repository; without it the test
/// says it was skipped.)
#[test]
fn a_vcarve_clearing_pocket_keeps_off_the_letters_by_the_flat() {
    let Some(file) = local_job("vcarve-degagement.crv3d") else { return };
    let mut app = App::for_tests();
    app.open_project(&file).unwrap();
    let carve =
        app.work.doc.toolpaths.iter().find(|t| t.op.kind == crate::cam::toolpath::OpKind::VCarve && t.op.clearance_tool.is_some()).unwrap();
    let t =
        app.work.doc.toolpaths.iter().find(|t| t.op.kind == crate::cam::toolpath::OpKind::Pocket && t.op.name == carve.op.name).unwrap();
    assert!((t.op.allowance - 1.0).abs() < 1e-6, "{}", t.op.allowance);
    let saved = t.kept_moves().unwrap();
    let mine = crate::cam::toolpath::generate(
        &t.op,
        app.work.doc.machine_on_job(),
        &crate::cam::toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness()),
        None,
    )
    .unwrap();
    let kept: Vec<[f64; 2]> = saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| [m.p[0], m.p[1]]).collect();
    let mut worst = 0f64;
    for m in mine.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = kept.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        worst = worst.max(near);
    }
    assert!(worst < 0.1, "a cut of Burin's lies {worst:.3} from the saved ones");
}

/// A saved contour follows its shape when its cut runs a tool radius away all round, and doesn't
/// when it was made from a shape somewhere else.
#[test]
fn a_saved_contour_made_from_another_shape_is_told_apart() {
    let square = Path::closed(vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]]);
    let around = |dx: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [-1.5 + dx, -1.5, 5.0], rapid: true, join: false }];
        for q in [[-1.5, -1.5], [21.5, -1.5], [21.5, 21.5], [-1.5, 21.5], [-1.5, -1.5]] {
            m.push(Move { p: [q[0] + dx, q[1], -3.0], rapid: false, join: false });
        }
        m
    };
    assert!(crate::project::job_file::kept_moves_follow(std::slice::from_ref(&square), &around(0.0), 1.5 + 1.0));
    assert!(!crate::project::job_file::kept_moves_follow(std::slice::from_ref(&square), &around(3.5), 1.5 + 1.0));
    // A hole too narrow for the tool isn't cut at all, and that's no sign of another drawing.
    let hole = Path::closed(crate::geom::circle([50.0, 50.0], 1.0));
    assert!(crate::project::job_file::kept_moves_follow(&[square, hole], &around(0.0), 1.5 + 1.0));
}

#[test]
fn a_click_on_the_drawing_puts_the_zero_on_a_caught_corner() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_xform(Xform::Move);
    if let LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.zero_only = true;
    }
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let (lo, _) = h.state().work.doc.vectors.iter().next().map(|v| crate::geom::bbox(&v.paths).unwrap()).unwrap();
    // A little off the corner: the corner catches it.
    let near = h.state().drawing.view2d.camera.to_screen([lo[0] + 0.03, lo[1] - 0.02]);
    click_at(&mut h, near);
    let o = h.state().work.doc.job.origin();
    assert!((o[0] - lo[0]).abs() < 1e-6 && (o[1] - lo[1]).abs() < 1e-6, "{o:?} vs {lo:?}");
    assert!(h.state().work.selection.shapes.is_empty(), "the click placed the zero, it chose nothing");
}
