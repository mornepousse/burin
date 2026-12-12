//! Compared with the person's saved projects: the whole series.

use super::*;

/// Every toolpath of the projects in a folder, made again and compared with the saved moves, in
/// XY and with depths: BURIN_SERIES=<folder> cargo test series_against_saved -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_SERIES=<folder of jobs> and run with --ignored; BURIN_DIST, BURIN_NEAR, BURIN_PTS, BURIN_AT, BURIN_ALL, BURIN_COVER, BURIN_FAR say more"]
fn series_against_saved_projects() {
    let Ok(dir) = std::env::var("BURIN_SERIES") else { return };
    let mut files: Vec<_> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "crv3d")).collect();
    files.sort();
    let traces = |m: &[Move]| -> Vec<Vec<[f64; 3]>> {
        let mut out = Vec::new();
        let mut cur: Vec<[f64; 3]> = Vec::new();
        for w in m.windows(2) {
            if !w[1].rapid && w[1].p[2] < -1e-6 && w[0].p[2] < -1e-6 {
                if cur.is_empty() {
                    cur.push(w[0].p)
                }
                cur.push(w[1].p);
            } else if !cur.is_empty() {
                out.push(std::mem::take(&mut cur))
            }
        }
        if !cur.is_empty() {
            out.push(cur)
        }
        out
    };
    let seg_xy = |p: [f64; 3], tr: &[Vec<[f64; 3]>]| -> f64 {
        let mut best = f64::MAX;
        for t in tr {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l2 = d[0] * d[0] + d[1] * d[1];
                let k = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
                best = best.min((p[0] - a[0] - d[0] * k).hypot(p[1] - a[1] - d[1] * k));
            }
        }
        best
    };
    let seg_d = |p: [f64; 3], tr: &[Vec<[f64; 3]>]| -> f64 {
        let mut best = f64::MAX;
        for t in tr {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let k = if l2 > 0.0 {
                    (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                best = best
                    .min(((p[0] - a[0] - d[0] * k).powi(2) + (p[1] - a[1] - d[1] * k).powi(2) + (p[2] - a[2] - d[2] * k).powi(2)).sqrt());
            }
        }
        best
    };
    for file in files {
        let mut app = App::for_tests();
        if let Err(e) = app.open_project(&file) {
            println!("## {}: {e}", file.display());
            continue;
        }
        println!(
            "## {} — job {}x{}x{} shapes {}",
            file.file_name().unwrap().to_string_lossy(),
            app.work.doc.job.width(),
            app.work.doc.job.height(),
            app.work.doc.job.thickness(),
            app.work.doc.vectors.len()
        );
        for t in &app.work.doc.toolpaths {
            let o = &t.op;
            println!("== {:?} '{}' tool '{}' kind {:?} dia {:.3} angle {:.1} step {:.2} cut {:.3} pass {:.3} side {:?} ramp {} {:?} {:.2} tabs {} n{} len {:.2} thick {:.2} raster {} angle {:.0} profile {:?} climb {} lead {} {:.2} flat {:.2} clear {:?} sources {}",
                o.kind, o.name, o.tool.name, o.tool.kind, o.tool.dia, o.tool.angle, o.tool.stepover, o.cut_depth, o.tool.pass_depth, o.side, o.ramp, o.ramp_kind, o.ramp_distance, o.tabs, o.tab_count, o.tab_length, o.tab_thickness, o.raster, o.raster_angle, o.profile_pass, o.climb, o.lead, o.lead_distance, o.flat_depth, o.clearance_tool.as_ref().map(|c| c.dia), o.source.len());
            let Some(saved) = &t.kept_moves() else { continue };
            let mine = match toolpath::generate(
                o,
                app.work.doc.machine_on_job(),
                &toolpath::JobSize::new(app.work.doc.job.width(), app.work.doc.job.height(), app.work.doc.job.thickness()),
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    println!(
                        "   burin error: {e} (paths {}, closed {}, source ids {:?})",
                        o.paths.len(),
                        o.paths.iter().filter(|p| p.closed).count(),
                        &o.source[..o.source.len().min(5)]
                    );
                    for id in &o.source {
                        if let Some(v) = app.work.doc.vectors.iter().find(|v| v.id() == *id) {
                            println!("     source {id}: {} paths box {:?}", v.paths.len(), crate::geom::bbox(&v.paths));
                        }
                    }
                    let xs: Vec<[f64; 3]> = saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
                    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                    for q in &xs {
                        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
                    }
                    println!("     saved moves box {lo:?} {hi:?}");
                    for t in traces(saved) {
                        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
                        for q in &t {
                            a = [a[0].min(q[0]), a[1].min(q[1])];
                            b = [b[0].max(q[0]), b[1].max(q[1])];
                        }
                        println!("     trace {:.1},{:.1} {:.1},{:.1} n {}", a[0], a[1], b[0], b[1], t.len());
                    }
                    for id in &o.source {
                        if let Some(v) = app.work.doc.vectors.iter().find(|v| v.id() == *id) {
                            for p in &v.paths {
                                let (a, b) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                                println!("     shape {id} {:.1},{:.1} {:.1},{:.1}", a[0], a[1], b[0], b[1]);
                            }
                        } else {
                            println!("     shape {id} missing");
                        }
                    }
                    Vec::new()
                }
            };
            let (a, b) = (traces(saved), traces(&mine));
            let len = |tr: &[Vec<[f64; 3]>]| {
                tr.iter()
                    .map(|t| t.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum::<f64>())
                    .sum::<f64>()
            };
            let fa: Vec<f64> = a.iter().flat_map(|t| t.iter().map(|p| seg_d(*p, &b))).collect();
            let fb: Vec<f64> = b.iter().flat_map(|t| t.iter().map(|p| seg_d(*p, &a))).collect();
            let xa: Vec<f64> = a.iter().flat_map(|t| t.iter().map(|p| seg_xy(*p, &b))).collect();
            let xb: Vec<f64> = b.iter().flat_map(|t| t.iter().map(|p| seg_xy(*p, &a))).collect();
            let worst = |v: &[f64]| v.iter().cloned().fold(0.0, f64::max);
            let over2 = |v: &[f64], lim: f64| v.iter().filter(|d| **d > lim).count();
            if std::env::var("BURIN_DIST").is_ok() {
                if let Some(f) = crate::geom::Field::build(&o.paths, o.tool.dia, 900) {
                    for (nm, tr) in [("saved", &a), ("burin", &b)] {
                        let mut h = std::collections::BTreeMap::new();
                        for t in tr.iter() {
                            for p in t {
                                *h.entry((f.sample(p[0], p[1]) * 10.0).round() as i64).or_insert(0usize) += 1;
                            }
                        }
                        let v: Vec<String> = h.iter().take(12).map(|(k, n)| format!("{:.1}:{n}", *k as f64 / 10.0)).collect();
                        println!("     {nm} distance from the outline {}", v.join(" "));
                    }
                }
            }
            if let Ok(at) = std::env::var("BURIN_NEAR") {
                let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                for (k, p) in o.paths.iter().enumerate() {
                    let near = p.pts.iter().map(|q| (q[0] - v[0]).hypot(q[1] - v[1])).fold(f64::MAX, f64::min);
                    if near < 5000.0 {
                        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                        println!(
                            "     path {k} closed {} n {} near {near:.2} box {lo:?} {hi:?} first {:?}",
                            p.closed,
                            p.pts.len(),
                            &p.pts[..p.pts.len().min(4)]
                        );
                        if std::env::var("BURIN_PTS").is_ok() && near < 5.0 {
                            let n = p.pts.len();
                            for (i, q) in p.pts.iter().enumerate() {
                                if (q[0] - v[0]).hypot(q[1] - v[1]) < 4.0 {
                                    let (a, b) = (p.pts[(i + n - 1) % n], p.pts[(i + 1) % n]);
                                    let t = ((q[0] - a[0]) * (b[1] - q[1]) - (q[1] - a[1]) * (b[0] - q[0]))
                                        .atan2((q[0] - a[0]) * (b[0] - q[0]) + (q[1] - a[1]) * (b[1] - q[1]))
                                        .to_degrees();
                                    println!(
                                        "       pt {i} ({:.3},{:.3}) turn {t:.1} seg {:.3}",
                                        q[0],
                                        q[1],
                                        (b[0] - q[0]).hypot(b[1] - q[1])
                                    );
                                }
                            }
                        }
                    }
                }
                println!("     paths {} source {:?}", o.paths.len(), o.source);
                for t in traces(saved) {
                    let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
                    for q in &t {
                        a = [a[0].min(q[0]), a[1].min(q[1])];
                        b = [b[0].max(q[0]), b[1].max(q[1])];
                    }
                    println!("     saved trace {:.2},{:.2} {:.2},{:.2} n {} z {:.2}", a[0], a[1], b[0], b[1], t.len(), t[0][2]);
                }
            }
            if let Ok(at) = std::env::var("BURIN_AT") {
                let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                for (nm, tr) in [("saved", &a), ("burin", &b)] {
                    for t in tr.iter() {
                        if t.iter().any(|p| (p[0] - v[0]).hypot(p[1] - v[1]) < 4.0) {
                            let pts: Vec<String> = t
                                .iter()
                                .take(if std::env::var("BURIN_ALL").is_ok() { 400 } else { 8 })
                                .map(|p| format!("({:.3},{:.3},{:.2})", p[0], p[1], p[2]))
                                .collect();
                            println!("     {nm} trace n {} starts {}", t.len(), pts.join(" "));
                            break;
                        }
                    }
                }
            }
            // Wood the saved cut's tool takes away that Burin's doesn't, depth by depth: points on the
            // edge of the saved tool, every 0.5 mm along its path, further than the tool's
            // radius from Burin's path at that depth.
            if std::env::var("BURIN_COVER").is_ok() {
                let r = o.tool.dia / 2.0;
                let mut zs: Vec<f64> = a.iter().flatten().map(|p| p[2]).collect();
                zs.sort_by(f64::total_cmp);
                zs.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
                let (mut worst, mut missed, mut tried) = ((0.0f64, [0.0; 3]), 0usize, 0usize);
                for z in zs {
                    let runs = |tr: &[Vec<[f64; 3]>]| -> Vec<Vec<[f64; 3]>> {
                        let mut out = Vec::new();
                        for t in tr {
                            let mut run = Vec::new();
                            for p in t {
                                if (p[2] - z).abs() < 1e-3 {
                                    run.push(*p);
                                } else if !run.is_empty() {
                                    out.push(std::mem::take(&mut run));
                                }
                            }
                            if !run.is_empty() {
                                out.push(run);
                            }
                        }
                        out
                    };
                    let (sa, sb) = (runs(&a), runs(&b));
                    for t in &sa {
                        for w in t.windows(2) {
                            let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                            let n = (len / 0.5).ceil().max(1.0) as usize;
                            for k in 0..n {
                                let c = [
                                    w[0][0] + (w[1][0] - w[0][0]) * k as f64 / n as f64,
                                    w[0][1] + (w[1][1] - w[0][1]) * k as f64 / n as f64,
                                ];
                                for j in 0..16 {
                                    let ang = j as f64 * std::f64::consts::TAU / 16.0;
                                    let q = [c[0] + (r - 0.02) * ang.cos(), c[1] + (r - 0.02) * ang.sin(), z];
                                    // Only wood the saved tool reaches nowhere else is counted once.
                                    tried += 1;
                                    let d = seg_xy(q, &sb) - r;
                                    if d > 0.01 {
                                        missed += 1;
                                        if d > worst.0 {
                                            worst = (d, q);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                println!("     cover: {missed} of {tried} edge points of the saved cut further than the radius from Burin's, worst {:.3} at ({:.3},{:.3},{:.3})", worst.0, worst.1[0], worst.1[1], worst.1[2]);
            }
            if std::env::var("BURIN_FAR").is_ok() {
                for t in &a {
                    for p in t {
                        let d = seg_xy(*p, &b);
                        if d > 0.05 {
                            println!("     far saved ({:.3},{:.3},{:.3}) {d:.3}", p[0], p[1], p[2]);
                        }
                    }
                }
            }
            println!(
                "   XY only: saved→burin worst {:.3} (>0.05: {}) | burin→saved worst {:.3} (>0.05: {})",
                worst(&xa),
                over2(&xa, 0.05),
                worst(&xb),
                over2(&xb, 0.05)
            );
            let over = |v: &[f64], lim: f64| v.iter().filter(|d| **d > lim).count();
            println!("   saved {} traces {:.1} mm, {} pts | burin {} traces {:.1} mm, {} pts | saved→burin worst {:.3} (>{:.2}: {}) | burin→saved worst {:.3} (>{:.2}: {})",
                a.len(), len(&a), fa.len(), b.len(), len(&b), fb.len(), worst(&fa), 0.05, over(&fa, 0.05), worst(&fb), 0.05, over(&fb, 0.05));
        }
    }
}
