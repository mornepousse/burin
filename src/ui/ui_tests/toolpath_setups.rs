//! Jobs with toolpaths made, set up for the toolpath tests, and how they wait for the work.

use super::*;

/// A project with a toolpath, opened: the sheet's top left corner is the file's zero.
pub(in crate::ui::ui_tests) fn opened_with_toolpath(dir_name: &str) -> App {
    let dir = std::env::temp_dir().join(format!("burin-{dir_name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.crv3d");
    std::fs::write(&file, sample_with_toolpath(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3))).unwrap();
    let mut a = App::for_tests();
    a.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    a
}

pub(in crate::ui::ui_tests) fn profile_on(h: &mut Harness<'static, App>, depth: f64) {
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = depth;
    }
    h.run();
}

pub(in crate::ui::ui_tests) fn square_with_profile() -> Harness<'static, App> {
    let mut h = job_with_square([3.0, 3.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Calculate");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    h
}

pub(in crate::ui::ui_tests) fn cut_right_edge(h: &Harness<'static, App>) -> f64 {
    h.state().work.doc.toolpaths[0].moves().iter().filter(|m| !m.rapid).map(|m| m.p[0]).fold(f64::MIN, f64::max)
}

pub(in crate::ui::ui_tests) fn profile_of_square() -> (Harness<'static, App>, u64) {
    let mut h = square_with_profile();
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.toolpath = Some(0);
    h.run();
    (h, id)
}

pub(in crate::ui::ui_tests) fn square_left(h: &Harness<'static, App>) -> f64 {
    h.state().work.doc.vectors[0].paths[0].pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min)
}

/// Lets the work away from the window finish, as frames go by.
pub(in crate::ui::ui_tests) fn wait_for_recalc(h: &mut Harness<'static, App>) {
    for _ in 0..4000 {
        h.step();
        if h.state().machining.recalc.is_none() {
            h.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the work never finished");
}

/// Work that is under way and goes no further until the sender says so.
pub(in crate::ui::ui_tests) fn hold_recalc(
    h: &mut Harness<'static, App>,
    finish: crate::ui::toolpaths::recalc::Finish,
) -> std::sync::mpsc::Sender<crate::ui::toolpaths::recalc::Message> {
    let (send, messages) = std::sync::mpsc::channel();
    h.state_mut().machining.recalc = Some(crate::ui::toolpaths::recalc::Running {
        total: 3,
        results: Vec::new(),
        current: "Contour 1".into(),
        messages,
        stop: Default::default(),
        started: std::time::Instant::now() - std::time::Duration::from_secs(2),
        finish: Some(finish),
        step: None,
        shown: 0,
    });
    send
}

pub(in crate::ui::ui_tests) fn deep_profile() -> Harness<'static, App> {
    let mut h = job_with_square([3.0, 3.0]);
    let thick = h.state().work.doc.job.thickness();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = thick + 0.03;
    }
    h.run();
    click(&mut h, "Calculate");
    click(&mut h, "Calculate Anyway");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    assert!(h.state().work.notices.message.is_none(), "already asked when it was calculated");
    h
}

pub(in crate::ui::ui_tests) fn carved_square() -> Harness<'static, App> {
    let mut h = square_with_profile();
    h.state_mut().work.doc.toolpaths[0].visible = false;
    h.state_mut().machining.right = RightMode::Preview;
    h.state_mut().layout.view3d = true;
    h.state_mut().preview(vec![0]);
    h.state_mut().finish_preview();
    h.state_mut().model3d.view.surface.in_background = true;
    h
}

pub(in crate::ui::ui_tests) fn wait_for_picture(h: &mut Harness<'static, App>) {
    h.step();
    for _ in 0..4000 {
        h.step();
        if h.state().model3d.view.surface.job.is_none() {
            h.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the picture never came");
}

/// A job of 13 thick with a square, in millimetres; and a contour to the given depth.
pub(in crate::ui::ui_tests) fn job_on_board(board: f64, depth: f64) -> Harness<'static, App> {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.set_units(Units::Mm);
    h.state_mut().work.doc.job.set_width(600.0);
    h.state_mut().work.doc.job.set_height(400.0);
    h.state_mut().work.doc.job.set_thickness(13.0);
    h.state_mut().work.doc.job.set_spoil_board(board);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = depth;
    }
    h.run();
    h
}

/// How long each tab is in the carve along the middle of the cut, and how many there are.
pub(in crate::ui::ui_tests) fn tabs_in_the_carve(app: &App) -> (f64, usize) {
    let sim = app.model3d.view.carve.sim.as_ref().unwrap();
    let height = |x: f64, y: f64| {
        let (i, j) = ((x / sim.grid.cell).round() as usize, (y / sim.grid.cell).round() as usize);
        sim.grid.data[j * sim.grid.nx + i] as f64
    };
    let moves = toolpath::working_moves(app.work.doc.toolpaths[0].moves());
    let bottom = moves.iter().position(|m| m.p[2] < -11.9).unwrap();
    let (mut standing, mut count, mut inside) = (0.0, 0, false);
    for w in moves[bottom..].windows(2).take_while(|w| !w[1].rapid) {
        let length = (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
        let steps = (length / 0.02).ceil() as usize;
        for s in 0..steps {
            let t = s as f64 / steps as f64;
            let there = height(w[0].p[0] + (w[1].p[0] - w[0].p[0]) * t, w[0].p[1] + (w[1].p[1] - w[0].p[1]) * t) > -11.5;
            if there {
                standing += length / steps as f64;
            }
            count += usize::from(there && !inside);
            inside = there;
        }
    }
    (standing / count.max(1) as f64, count)
}

/// Two toolpaths with the same tool: a pocket inside a square, and the square's outline; another
/// square further on with the same again, so the file has two parts.
pub(in crate::ui::ui_tests) fn two_parts_in_two_toolpaths(h: &mut Harness<'static, App>) {
    let square = |x: f64, y: f64, size: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, y, 0.2], rapid: true, join: false }, Move { p: [x, y, z], rapid: false, join: false }];
        for p in [[x + size, y], [x + size, y + size], [x, y + size], [x, y]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, y, 0.8], rapid: true, join: false });
        m
    };
    let home = Move { p: [0.0, 0.0, 0.8], rapid: true, join: false };
    let path = |parts: Vec<Vec<Move>>| {
        let mut m = vec![home];
        m.extend(parts.into_iter().flatten());
        m.push(home);
        std::sync::Arc::new(m)
    };
    let tool = toolpath::default_tools().remove(0);
    let inner = path(vec![square(2.0, 2.0, 1.0, -0.1), square(7.0, 2.0, 1.0, -0.1)]);
    let outer = path(vec![square(1.0, 1.0, 3.0, -0.5), square(6.0, 1.0, 3.0, -0.5)]);
    for (name, moves) in [("Holes", inner), ("Outlines", outer)] {
        let op = toolpath::blank_op(OpKind::Profile, name.into(), tool.clone(), 0.5, Vec::new());
        h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath::new(op, [0, 0, 0], 0, 0).with_moves(moves));
    }
}

pub(in crate::ui::ui_tests) fn merged_depths(h: &Harness<'static, App>) -> Vec<(f64, f64)> {
    // Where each cut goes in: its first move down, in order.
    let moves = &h.state().work.doc.toolpaths.last().unwrap().moves();
    moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| (w[1].p[0], w[1].p[2])).collect()
}

pub(in crate::ui::ui_tests) fn a_layer_and_a_toolpath(h: &mut Harness<'static, App>) -> usize {
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Outlines"));
    let on = h.state().work.doc.layers.len() - 1;
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.doc.vectors[0].layer = on;
    let paths = h.state().work.doc.vectors[0].paths.clone();
    let mut op = toolpath::blank_op(OpKind::Profile, "Around".into(), toolpath::default_tools().remove(0), 0.25, paths);
    op.source = vec![id];
    let doc = &h.state().work.doc;
    let (machine, job) = (doc.machine_on_job(), toolpath::JobSize::new(doc.job.width(), doc.job.height(), doc.job.thickness()));
    let moves = toolpath::generate(&op, machine, &job, None).unwrap();
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath::new(op, [0, 0, 0], 0, 0).with_moves(moves));
    h.state_mut().work.selection.toolpath = Some(0);
    on
}

/// A 20 mm square cut out by a profile right through, with a pocket 3 mm deep and a hole drilled
/// through, as a project to export parts from.
pub(in crate::ui::ui_tests) fn part_with_pocket_and_hole() -> App {
    let mut a = App::for_tests();
    a.work.doc.job.set_width(100.0);
    a.work.doc.job.set_height(100.0);
    a.work.doc.job.set_thickness(10.0);
    a.work.doc.job.units = crate::project::Units::Mm;
    let square = crate::geom::Path::closed(crate::geom::rect([50.0, 50.0], 20.0, 20.0, 0.0));
    let id = a.work.doc.add_vector(vec![square.clone()], Prim::Free);
    a.work.doc.vectors.iter_mut().find(|v| v.id() == id).unwrap().piece = Some(77);
    a.work.doc.piece_names.insert(77, "Couvercle".into());
    let tool = default_tools().into_iter().find(|t| t.kind == crate::model3d::relief::ToolKind::EndMill && t.metric).unwrap();
    let mut cut = blank_op(OpKind::Profile, "Contour".into(), tool.clone(), 10.0, vec![square]);
    cut.side = Side::Outside;
    let pocket = blank_op(
        OpKind::Pocket,
        "Poche".into(),
        tool.clone(),
        3.0,
        vec![crate::geom::Path::closed(crate::geom::rect([46.0, 50.0], 6.0, 6.0, 0.0))],
    );
    let drill = blank_op(OpKind::Drill, "Trou".into(), tool, 10.0, vec![crate::geom::Path::closed(crate::geom::circle([55.0, 55.0], 1.0))]);
    for op in [cut, pocket, drill] {
        a.work.doc.toolpaths.push(crate::project::Toolpath::new(op, [0, 0, 0], 0, 0));
    }
    a
}
