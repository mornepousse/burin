//! Compared with the person's saved jobs: pocket rows, travel, joins, contours.

use super::*;

/// For looking into how far raster rows sit from the saved jobs': BURIN_JOBS=<folder> cargo test raster_rows_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn raster_rows_against_saved_jobs() {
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
            if t.op.kind != toolpath::OpKind::Pocket || !t.op.raster {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let step = if t.op.stepover > 0.0 { t.op.stepover } else { t.op.tool.dia * t.op.tool.stepover };
            let (s, k) = t.op.raster_angle.to_radians().sin_cos();
            let normal = [-s, k];
            let dir = [k, s];
            // Rows: cutting moves that run along the row direction.
            let mut ns: Vec<f64> = saved
                .windows(2)
                .filter(|w| {
                    !w[1].rapid && {
                        let d = [w[1].p[0] - w[0].p[0], w[1].p[1] - w[0].p[1]];
                        let len = d[0].hypot(d[1]);
                        len > step * 0.5 && ((d[0] * dir[0] + d[1] * dir[1]).abs() / len) > 0.9999
                    }
                })
                .map(|w| w[1].p[0] * normal[0] + w[1].p[1] * normal[1])
                .collect();
            ns.sort_by(f64::total_cmp);
            ns.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            if ns.len() < 2 {
                continue;
            }
            let phase = |v: f64| v.rem_euclid(step);
            let (lo, hi) = crate::geom::bbox(&t.op.paths).unwrap();
            let radius = t.op.tool.dia / 2.0 + t.op.allowance;
            let extra = if t.op.profile_pass == toolpath::ProfilePass::None { 0.0 } else { t.op.raster_allowance.abs() };
            let first_for = |lo: [f64; 2], hi: [f64; 2]| {
                let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                let reach = (hi[0] - c[0]).hypot(hi[1] - c[1]) * 1.05;
                c[0] * normal[0] + c[1] * normal[1] - reach
            };
            let inset = |d: f64| first_for([lo[0] + d, lo[1] + d], [hi[0] - d, hi[1] - d]);
            println!(
                "{} | {} | angle {} step {:.4} dia {:.4} allow {:.4} rallow {:.4} pass {:?} rows {}",
                file.file_name().unwrap().to_string_lossy(),
                t.op.name,
                t.op.raster_angle,
                step,
                t.op.tool.dia,
                t.op.allowance,
                t.op.raster_allowance,
                t.op.profile_pass,
                ns.len()
            );
            println!("   saved first {:.4} phase {:.4} | box lo {:?} hi {:?}", ns[0], phase(ns[0]), lo, hi);
            for (name, v) in
                [("raw", inset(0.0)), ("radius", inset(radius)), ("clear", inset(radius + extra)), ("dia", inset(t.op.tool.dia))]
            {
                println!("   {name:7} first {:.4} phase {:.4}", v, phase(v));
            }
            let shown: Vec<String> = ns.iter().take(12).map(|v| format!("{v:.4}({:.4})", phase(*v))).collect();
            println!("   rows {}", shown.join(" "));
            // The phase most rows share, in tenths of a millimetre.
            let mut counts = std::collections::BTreeMap::new();
            for v in &ns {
                *counts.entry((phase(*v) * 1000.0).round() as i64).or_insert(0) += 1;
            }
            let mut by: Vec<_> = counts.into_iter().collect();
            by.sort_by_key(|(_, n)| -(*n as i64));
            println!("   phases {:?}", &by[..by.len().min(4)]);
            let mine = toolpath::generate(
                &t.op,
                app.work.doc.machine_on_job(),
                &toolpath::JobSize::new(app.work.doc.job.width, app.work.doc.job.height, app.work.doc.job.thickness),
                None,
            )
            .unwrap_or_default();
            let mut ms: Vec<f64> = mine
                .windows(2)
                .filter(|w| {
                    !w[1].rapid && {
                        let d = [w[1].p[0] - w[0].p[0], w[1].p[1] - w[0].p[1]];
                        let len = d[0].hypot(d[1]);
                        len > step * 2.0 && ((d[0] * dir[0] + d[1] * dir[1]).abs() / len) > 0.9999
                    }
                })
                .map(|w| w[1].p[0] * normal[0] + w[1].p[1] * normal[1])
                .collect();
            ms.sort_by(f64::total_cmp);
            ms.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            let shown: Vec<String> = ms.iter().take(12).map(|v| format!("{v:.4}({:.4})", phase(*v))).collect();
            println!("   burin {}", shown.join(" "));
            let hops = |m: &[toolpath::Move]| m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
            println!("   hops saved {} burin {}", hops(saved), hops(&mine));
            let at = |m: &[toolpath::Move]| {
                m.windows(2)
                    .filter(|w| w[1].rapid && !w[0].rapid)
                    .map(|w| format!("{:.2},{:.2}", w[0].p[0], w[0].p[1]))
                    .take(14)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            println!("   saved at {}", at(saved));
            println!("   burin at {}", at(&mine));
        }
    }
}

/// Rapid travel of Shortest Path toolpaths against saved jobs: BURIN_JOBS=<folder> cargo test shortest_travel_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn shortest_travel_against_saved_jobs() {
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
    files.sort();
    let travel = |m: &[toolpath::Move]| {
        m.windows(2).filter(|w| w[1].rapid).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum::<f64>()
    };
    let (mut total_saved, mut total_mine, mut n, mut shorter) = (0.0, 0.0, 0, 0);
    let (mut plunge_total, mut plunge_same) = (0, 0);
    let started = std::time::Instant::now();
    let mut kinds = std::collections::BTreeMap::new();
    for file in files {
        let mut app = App::for_tests();
        if app.open_project(&file).is_err() {
            continue;
        }
        for t in &app.work.doc.toolpaths {
            *kinds
                .entry(format!(
                    "{:?} {:?}",
                    t.op.order_choices.map(|c| (c.selection, c.left_to_right, c.bottom_to_top, c.grid, c.shortest)),
                    t.op.order
                ))
                .or_insert(0) += 1;
            let Some(c) = t.op.order_choices else { continue };
            // Only those whose shapes were all found: the others keep their saved moves.
            if c.selection || c.shortest || t.op.kind == toolpath::OpKind::Pocket || t.op.source.is_empty() {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let job = toolpath::JobSize::new(app.work.doc.job.width, app.work.doc.job.height, app.work.doc.job.thickness);
            let Ok(mine) = toolpath::generate(&t.op, app.work.doc.machine_on_job(), &job, None) else { continue };
            let (a, b) = (travel(saved), travel(&mine));
            total_saved += a;
            total_mine += b;
            n += 1;
            if b <= a + 1.0 {
                shorter += 1
            }
            // Plunges in turn: the first point of each cut after a rapid.
            let plunges = |m: &[toolpath::Move]| {
                m.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| [w[1].p[0], w[1].p[1]]).collect::<Vec<_>>()
            };
            let (ps, pm) = (plunges(saved), plunges(&mine));
            let same = ps.iter().zip(&pm).filter(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0).count();
            plunge_total += ps.len();
            plunge_same += same;
            if ps.len() > 3 && same * 2 < ps.len() {
                println!(
                    "{} | {} | {:?} | plunges {} same {} | saved {a:.0} burin {b:.0}",
                    file.file_name().unwrap().to_string_lossy(),
                    t.op.name,
                    t.op.kind,
                    ps.len(),
                    same
                );
                let show = |v: &[[f64; 2]]| v.iter().take(6).map(|p| format!("{:.0},{:.0}", p[0], p[1])).collect::<Vec<_>>().join(" ");
                println!("   saved {}\n   burin {}", show(&ps), show(&pm));
                println!(
                    "   first saved {:?} first burin {:?} home {:?} job {}x{} datum {:?}",
                    saved.first().map(|m| m.p),
                    mine.first().map(|m| m.p),
                    app.work.doc.machine.home(),
                    app.work.doc.job.width,
                    app.work.doc.job.height,
                    app.work.doc.job.datum
                );
            }
        }
    }
    println!("plunges at the same place in turn: {plunge_same} of {plunge_total}");
    println!(
        "{n} toolpaths: saved {total_saved:.0} mm, burin {total_mine:.0} mm ({:+.1}%), {shorter} as short or shorter, in {:?}",
        (total_mine / total_saved - 1.0) * 100.0,
        started.elapsed()
    );
}

/// Joins in saved jobs come through into the imported toolpaths, one for each
/// stored move of that kind (`BURIN_JOBS` points at a folder of .crv3d jobs).
#[test]
#[ignore = "reads local files: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn joins_come_in_from_saved_jobs() {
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
    let (mut stored, mut kept) = (0, 0);
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let pattern = [0x20u8, 0, 0, 0, crate::import::crv3d::JOIN_KIND as u8, 0, 0, 0];
        stored += bytes.windows(8).filter(|w| *w == pattern).count();
        let mut app = App::for_tests();
        if app.open_project(&file).is_err() {
            continue;
        }
        kept +=
            app.work.doc.toolpaths.iter().filter_map(|t| t.kept_moves.as_ref()).map(|m| m.iter().filter(|m| m.join).count()).sum::<usize>();
    }
    eprintln!("joins stored {stored}, brought in {kept}");
    assert!(kept > 0 && kept * 10 >= stored * 9, "{kept} of {stored}");
}

/// A centred word on one of the person's plates (text set to 2, the middle): its contour, cut on the
/// letters, follows them once they're read where the saved job puts them, so it isn't shown as
/// needing Recalculate, and Burin's cut lies on the saved one. (The job stays out of the
/// repository; without it the test says it was skipped.)
#[test]
fn a_centred_text_is_cut_where_the_saved_job_cut_it() {
    let Some(file) = local_job("texte-centre.crv3d") else { return };
    let mut app = App::for_tests();
    app.open_project(&file).unwrap();
    // The contour cut on the word: on its lines, 1 mm deep.
    let t = app
        .work
        .doc
        .toolpaths
        .iter()
        .find(|t| t.op.kind == toolpath::OpKind::Profile && t.op.side == toolpath::Side::On && (t.op.cut_depth - 1.0).abs() < 1e-6)
        .unwrap();
    assert!(t.op.paths.len() >= 9, "the contour lost its letters");
    let saved = t.kept_moves.as_ref().unwrap();
    let mine = toolpath::generate(
        &t.op,
        app.work.doc.machine_on_job(),
        &toolpath::JobSize::new(app.work.doc.job.width, app.work.doc.job.height, app.work.doc.job.thickness),
        None,
    )
    .unwrap();
    let cut: Vec<[f64; 2]> = mine.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0).map(|w| [w[1].p[0], w[1].p[1]]).collect();
    for m in saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = cut.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        assert!(
            near < 0.05 || cut.iter().any(|q| (q[0] - m.p[0]).hypot(q[1] - m.p[1]) < 0.05),
            "a saved cut point {:?} is {near:.3} from Burin's",
            m.p
        );
    }
}

/// The 60 plate's two groups of 12 holes: their shapes carry no layer's mark in their heads,
/// and their circles are drawn with few points. The contour on them finds every hole, and its
/// leads go straight to the holes' middles as the saved ones do: every saved cut lies on
/// Burin's. (The job stays out of the repository; without it the test says it was skipped.)
#[test]
fn grouped_holes_are_found_and_led_into_as_in_the_saved_job() {
    let Some(file) = local_job("trous-en-groupe.crv3d") else { return };
    let mut app = App::for_tests();
    app.open_project(&file).unwrap();
    // The contour round the holes: inside, 13.5 mm deep in passes of 2.
    let t = app
        .work
        .doc
        .toolpaths
        .iter()
        .find(|t| {
            t.op.kind == toolpath::OpKind::Profile
                && t.op.side == toolpath::Side::Inside
                && (t.op.cut_depth - 13.5).abs() < 1e-6
                && (t.op.tool.pass_depth - 2.0).abs() < 1e-6
        })
        .unwrap();
    let saved = t.kept_moves.as_ref().unwrap();
    let mine = toolpath::generate(
        &t.op,
        app.work.doc.machine_on_job(),
        &toolpath::JobSize::new(app.work.doc.job.width, app.work.doc.job.height, app.work.doc.job.thickness),
        None,
    )
    .unwrap();
    let cut: Vec<[f64; 2]> = mine.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| [m.p[0], m.p[1]]).collect();
    let mut worst = 0f64;
    for m in saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = cut.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        worst = worst.max(near);
    }
    assert!(worst < 0.05, "a saved cut lies {worst:.3} from Burin's");
}

/// Which saved contours show as needing Recalculate when opened, because their moves were made
/// from other shapes: BURIN_JOBS=<folder> cargo test contours_behind_on_open -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn contours_behind_on_open_in_saved_jobs() {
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
    files.sort();
    let (mut contours, mut behind) = (0, 0);
    for file in files {
        let mut app = App::for_tests();
        if app.open_project(&file).is_err() {
            continue;
        }
        let late: Vec<String> = app.work.doc.follow_tasks().into_iter().map(|(i, _)| app.work.doc.toolpaths[i].op.name.clone()).collect();
        contours +=
            app.work.doc.toolpaths.iter().filter(|t| matches!(t.op.kind, toolpath::OpKind::Profile) && !t.op.source.is_empty()).count();
        behind += late.len();
        if !late.is_empty() {
            println!("{}: {:?}", file.file_name().unwrap().to_string_lossy(), late);
        }
    }
    println!("{behind} of {contours} contours made from their shapes are behind");
}
