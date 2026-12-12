//! Compared with the person's saved jobs: V-Carve with a flat depth.

use super::*;

/// V-Carve with an end mill against saved jobs: BURIN_JOBS=<folder> cargo test vcarve_flat_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored; BURIN_ANY, BURIN_WHERE, BURIN_NEAR=<x,y> say more"]
fn vcarve_flat_against_saved_jobs() {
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
    for file in files {
        let mut app = App::for_tests();
        if app.open_project(&file).is_err() {
            continue;
        }
        if std::env::var("BURIN_ANY").is_ok() {
            println!(
                "  vectors {} paths {}",
                app.work.doc.vectors.len(),
                app.work.doc.vectors.iter().map(|v| v.paths.len()).sum::<usize>()
            );
        }
        for t in &app.work.doc.toolpaths {
            if std::env::var("BURIN_ANY").is_ok() {
                println!("  op paths {} source {:?}", t.op.paths.len(), t.op.source);
            }
            if std::env::var("BURIN_WHERE").is_ok() {
                println!(
                    "  [{}] {:?} {} dia {:.2} angle {:.1} kept {}",
                    file.file_name().unwrap().to_string_lossy(),
                    t.op.kind,
                    t.op.name,
                    t.op.tool.dia,
                    t.op.tool.angle,
                    t.kept_moves().map_or(0, |m| m.len())
                );
            }
            if t.op.kind != toolpath::OpKind::VCarve
                || (std::env::var("BURIN_ANY").is_err() && t.op.tool.angle >= toolpath::FLAT_TOOL_ANGLE)
            {
                continue;
            }
            let Some(saved) = &t.kept_moves() else { continue };
            let op = t.op.clone();
            if std::env::var("BURIN_ANY").is_err() {
                assert!(op.clearance_tool.is_some(), "the import pairs the V-Carve with its clearing tool");
            }
            let mine = match toolpath::generate(
                &op,
                app.work.doc.machine_on_job(),
                &toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness()),
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    println!("   error {e:?}");
                    Vec::new()
                }
            };
            let traces = |m: &[toolpath::Move]| -> Vec<f64> {
                let mut out = Vec::new();
                let mut len = 0.0;
                for w in m.windows(2) {
                    if !w[1].rapid {
                        len += (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
                    } else if !w[0].rapid {
                        out.push(len);
                        len = 0.0;
                    }
                }
                if len > 0.0 {
                    out.push(len)
                }
                out
            };
            let (a, b) = (traces(saved), traces(&mine));
            let sum = |v: &[f64]| v.iter().sum::<f64>();
            let mut sa = a.clone();
            sa.sort_by(f64::total_cmp);
            let mut sb = b.clone();
            sb.sort_by(f64::total_cmp);
            println!(
                "{} | {} | saved {} traces {:.1} | burin {} traces {:.1}",
                file.file_name().unwrap().to_string_lossy(),
                t.op.name,
                a.len(),
                sum(&a),
                b.len(),
                sum(&b)
            );
            println!("   saved short {:?}", sa.iter().filter(|v| **v < 20.0).map(|v| format!("{v:.1}")).collect::<Vec<_>>());
            if std::env::var("BURIN_ANY").is_ok() {
                let zs = |m: &[toolpath::Move]| {
                    let mut h = std::collections::BTreeMap::new();
                    for v in m.iter().filter(|v| !v.rapid) {
                        *h.entry((v.p[2] * 2.0).round() as i64).or_insert(0usize) += 1;
                    }
                    h
                };
                let per = |m: &[toolpath::Move]| {
                    let mut out = Vec::new();
                    let mut cur: Vec<[f64; 3]> = Vec::new();
                    for w in m.windows(2) {
                        if !w[1].rapid {
                            if cur.is_empty() {
                                cur.push(w[0].p)
                            }
                            cur.push(w[1].p)
                        } else if !cur.is_empty() {
                            out.push(std::mem::take(&mut cur))
                        }
                    }
                    if !cur.is_empty() {
                        out.push(cur)
                    }
                    out
                };
                for (name, m) in [("saved", &saved[..]), ("burin", &mine[..])] {
                    for (k, c) in per(m).iter().enumerate().take(80) {
                        let len: f64 = c.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum();
                        let flat = c
                            .windows(2)
                            .filter(|q| q[0][2] < -4.99 && q[1][2] < -4.99)
                            .map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1]))
                            .sum::<f64>();
                        let zmax = c.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
                        println!(
                            "   {name} {k}: len {len:.1} flat {flat:.1} zmax {zmax:.2} from ({:.1},{:.1}) n {}",
                            c[0][0],
                            c[0][1],
                            c.len()
                        );
                    }
                }
                if let Some(f) = crate::geom::Field::build(&t.op.paths, t.op.tool.dia, 900) {
                    for w in saved.windows(2) {
                        if !w[1].rapid && w[1].p[2] > -0.9 * t.op.flat_depth.max(0.1) {
                            println!(
                                "   high saved ({:.2},{:.2},{:.3}) d {:.2} prev ({:.2},{:.2},{:.3})",
                                w[1].p[0],
                                w[1].p[1],
                                w[1].p[2],
                                f.sample(w[1].p[0], w[1].p[1]),
                                w[0].p[0],
                                w[0].p[1],
                                w[0].p[2]
                            );
                        }
                    }
                }
                if let Ok(at) = std::env::var("BURIN_NEAR") {
                    let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                    for (k, p) in t.op.paths.iter().enumerate() {
                        let near = p.pts.iter().map(|q| (q[0] - v[0]).hypot(q[1] - v[1])).fold(f64::MAX, f64::min);
                        if near < 4.0 {
                            println!(
                                "   path {k} closed {} n {} nearest {near:.2} area {:.1}",
                                p.closed,
                                p.pts.len(),
                                crate::geom::signed_area(&p.pts)
                            );
                            for q in p.pts.iter().filter(|q| (q[0] - v[0]).hypot(q[1] - v[1]) < 3.0) {
                                print!(" ({:.2},{:.2})", q[0], q[1]);
                            }
                            println!();
                        }
                    }
                }
                for m in mine.iter().filter(|m| !m.rapid && m.p[2] > -0.9 * t.op.flat_depth.max(0.1)) {
                    println!("   high burin ({:.2},{:.2},{:.3})", m.p[0], m.p[1], m.p[2]);
                }
                println!("   saved z/0.5 {:?}", zs(saved));
                println!("   burin z/0.5 {:?}", zs(&mine));
                println!(
                    "   tool {} dia {:.2} angle {:.1} flat {:.3} step {:.3} clear {:?} clear_flat {}",
                    t.op.tool.name,
                    t.op.tool.dia,
                    t.op.tool.angle,
                    t.op.flat_depth,
                    t.op.stepover,
                    t.op.clearance_tool.as_ref().map(|c| c.dia),
                    t.op.clear_flat
                );
            }
            println!("   burin short {:?}", sb.iter().filter(|v| **v < 20.0).map(|v| format!("{v:.1}")).collect::<Vec<_>>());
            if std::env::var("BURIN_WHERE").is_ok() {
                let f = crate::geom::Field::build(&t.op.paths, t.op.tool.dia, 900).unwrap();
                for k in 0..12 {
                    let lv = 1.0 + 0.8 * k as f64;
                    let c = f.contours(lv);
                    let len: f64 = c.iter().map(|r| r.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum::<f64>()).sum();
                    println!("   level {lv:.1}: {} rings {len:.1}", c.len());
                }
                let (lo, hi) = crate::geom::bbox(&t.op.paths).unwrap();
                println!("   paths {} box {:?} {:?}", t.op.paths.len(), lo, hi);
                for p in &t.op.paths {
                    let (a, b) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                    println!(
                        "     closed {} n {} area {:.1} box {:.1},{:.1} {:.1}x{:.1}",
                        p.closed,
                        p.pts.len(),
                        crate::geom::signed_area(&p.pts),
                        a[0],
                        a[1],
                        b[0] - a[0],
                        b[1] - a[1]
                    );
                }
                let mut best = (0.0f32, 0usize);
                for (i, v) in f.d.iter().enumerate() {
                    if *v > best.0 {
                        best = (*v, i)
                    }
                }
                println!(
                    "   max d {:.2} at {:.1},{:.1}",
                    best.0,
                    f.x0 + (best.1 % f.nx) as f64 * f.cell,
                    f.y0 + (best.1 / f.nx) as f64 * f.cell
                );
                println!("   clearance {:?}", t.op.clearance_tool.as_ref().map(|c| (c.name.clone(), c.dia, c.stepover)));
                println!(
                    "   cell {:.3} reach {:.3} op step {:.3} tool step {:.3} flat {:.3} allow {:.3}",
                    f.cell,
                    t.op.tool.dia / 2.0,
                    t.op.stepover,
                    t.op.tool.stepover,
                    t.op.flat_depth,
                    t.op.allowance
                );
                let mut cur: Vec<[f64; 3]> = Vec::new();
                for w in saved.windows(2) {
                    if !w[1].rapid {
                        if cur.is_empty() {
                            cur.push(w[0].p)
                        }
                        cur.push(w[1].p)
                    } else if !cur.is_empty() {
                        let len: f64 = cur.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum();
                        if len < 20.0 {
                            let ds: Vec<String> = cur
                                .iter()
                                .step_by((cur.len() / 6).max(1))
                                .map(|p| format!("({:.2},{:.2}) d{:.2}", p[0], p[1], f.sample(p[0], p[1])))
                                .collect();
                            println!("   piece {len:.1}: {}", ds.join(" "));
                        }
                        cur.clear();
                    }
                }
            }
        }
    }
}
