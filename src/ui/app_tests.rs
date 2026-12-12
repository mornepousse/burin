//! The tests of the program's state: what a project keeps and how the commands move it, and the saved-project format.

use crate::cam::toolpath::{self, blank_op, default_tools, Move, OpKind};
use crate::geom::{self, BoolOp, Path, P};
use crate::model3d::relief::{Combine, Profile};
use crate::ui::app::*;
use std::path::PathBuf;
use std::sync::Arc;

mod tests {
    use super::*;
    use crate::project::{Datum, Doc, DrawKind, Job, Layer, Prim, Units};

    fn working() -> App {
        let mut a = App::for_tests();
        a.new_file();
        a.drawing.in_hand.form = LeftForm::None;
        a
    }

    fn add_circle(a: &mut App, c: P, r: f64) -> u64 {
        let id = a.work.doc.add_vector(vec![Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
        a.work.selection.shapes = vec![id];
        id
    }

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

    #[test]
    fn scale_rotate_and_align_move_the_shape() {
        let mut a = working();
        add_circle(&mut a, [2.0, 3.0], 1.0);
        a.drawing.in_hand.form = LeftForm::Xform(XformForm { sx: 200.0, ..XformForm::new(Xform::Scale, &a.work.doc.job) });
        a.apply_xform();
        let (lo, hi) = a.work.selected_bbox().unwrap();
        assert!((hi[0] - lo[0] - 4.0).abs() < 1e-6);
        a.align_selected(Some(0), Some(0));
        let (lo, hi) = a.work.selected_bbox().unwrap();
        assert!(((lo[0] + hi[0]) / 2.0 - 5.0).abs() < 1e-6);
        assert!(((lo[1] + hi[1]) / 2.0 - 5.0).abs() < 1e-6);
    }

    #[test]
    fn moving_and_stretching_keep_a_shape_editable() {
        let mut a = working();
        let id = add_circle(&mut a, [2.0, 3.0], 1.0);
        a.work.translate_selected(1.0, 1.0);
        let v = a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
        assert_eq!(*v.prim(), Prim::Circle { c: [3.0, 4.0], r: 1.0 });
        a.work.map_selected(|p| [p[0] * 2.0, p[1]]);
        assert!(matches!(a.work.doc.vectors[0].prim().kind(), Prim::Circle { .. }));
        a.start_draw(DrawKind::Ellipse);
        assert!(matches!(&a.drawing.in_hand.form, LeftForm::Draw(f) if f.editing == Some(id) && (f.rx, f.ry) == (2.0, 1.0)));
    }

    #[test]
    fn block_and_circular_copies_make_the_right_counts() {
        let mut a = working();
        add_circle(&mut a, [1.0, 1.0], 0.5);
        a.drawing.in_hand.form = LeftForm::Xform(XformForm { cols: 3, rows: 2, ..XformForm::new(Xform::BlockCopy, &a.work.doc.job) });
        a.apply_xform();
        assert_eq!(a.work.doc.vectors.len(), 6);
        let mut b = working();
        add_circle(&mut b, [8.0, 5.0], 0.5);
        b.drawing.in_hand.form =
            LeftForm::Xform(XformForm { count: 4, dx: 5.0, dy: 5.0, ..XformForm::new(Xform::CircularCopy, &b.work.doc.job) });
        b.apply_xform();
        assert_eq!(b.work.doc.vectors.len(), 4);
    }

    #[test]
    fn a_circle_comes_out_of_a_group_still_a_circle_where_the_group_went() {
        let mut a = working();
        let one = add_circle(&mut a, [3.0, 3.0], 1.0);
        let two = add_circle(&mut a, [7.0, 3.0], 0.5);
        a.work.selection.shapes = vec![two, one];
        a.group_selected();
        assert_eq!(a.work.doc.vectors.len(), 1);
        assert!(a.work.doc.vectors[0].is_group());
        assert_eq!(a.work.doc.vectors[0].paths.len(), 2);
        a.work.translate_selected(1.0, 2.0);
        a.ungroup_selected();
        assert_eq!(a.work.selection.shapes, [two, one], "the shapes come back as themselves, and selected");
        let circle = a.work.doc.vectors.iter().find(|v| v.id() == one).unwrap();
        let Prim::Circle { c, r } = circle.prim() else { panic!("{:?}", circle.prim()) };
        assert!((c[0] - 4.0).abs() < 1e-9 && (c[1] - 5.0).abs() < 1e-9 && (r - 1.0).abs() < 1e-9, "{c:?} {r}");
        let (lo, _) = geom::bbox(&circle.paths).unwrap();
        assert!((lo[0] - 3.0).abs() < 1e-6, "its lines moved too");
    }

    #[test]
    fn a_shape_changed_out_of_its_kind_in_a_group_comes_back_as_lines() {
        let mut a = working();
        let one = add_circle(&mut a, [3.0, 3.0], 1.0);
        let two = add_circle(&mut a, [7.0, 3.0], 1.0);
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        for p in &mut a.work.doc.vectors[0].paths {
            for q in &mut p.pts {
                q[0] += 0.1 * q[1] * q[1];
            }
        }
        a.ungroup_selected();
        assert_eq!(a.work.doc.vectors.len(), 2);
        assert!(a.work.doc.vectors.iter().all(|v| *v.prim() == Prim::Free), "a bent circle isn't one");
    }

    #[test]
    fn groups_inside_groups_come_apart_one_level_or_all_at_once() {
        let mut a = working();
        let (one, two, three) =
            (add_circle(&mut a, [1.0, 1.0], 0.2), add_circle(&mut a, [2.0, 1.0], 0.2), add_circle(&mut a, [3.0, 1.0], 0.2));
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        let inner = a.work.selection.shapes[0];
        a.work.selection.shapes = vec![inner, three];
        a.group_selected();
        assert_eq!(a.work.doc.vectors.len(), 1);
        let outer = a.work.selection.shapes[0];
        a.ungroup_selected();
        assert_eq!(a.work.selection.shapes, [inner, three], "one level");
        a.work.selection.shapes = vec![inner, three];
        a.group_selected();
        assert_ne!(a.work.selection.shapes, [outer]);
        a.ungroup_with(true, true);
        assert_eq!(a.work.selection.shapes, [one, two, three], "all of them");
        assert!(a.work.doc.vectors.iter().all(|v| !v.is_group()));
    }

    #[test]
    fn a_group_goes_on_the_layer_its_shapes_share_and_gives_them_back_theirs() {
        let mut a = working();
        a.work.doc.layers.push(Layer::named("Other"));
        a.work.doc.layers.push(Layer::named("Third"));
        a.work.doc.active_layer = 1;
        let (one, two) = (add_circle(&mut a, [1.0, 1.0], 0.2), add_circle(&mut a, [2.0, 1.0], 0.2));
        a.work.doc.active_layer = 2;
        a.work.doc.layers[1].visible = false;
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        assert_eq!(a.work.doc.vectors[0].layer, 1, "not the active layer");
        assert!(a.work.doc.layers[1].visible, "its layer is shown");
        a.ungroup_selected();

        // On different layers, the group goes on the active one; each shape then goes home.
        a.work.doc.vectors.iter_mut().find(|v| v.id() == two).unwrap().layer = 0;
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        assert_eq!(a.work.doc.vectors[0].layer, 2);
        a.ungroup_selected();
        let layer = |a: &App, id| a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().layer;
        assert_eq!((layer(&a, one), layer(&a, two)), (1, 0));

        // Or all stay with the group.
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        a.ungroup_with(false, false);
        assert_eq!((layer(&a, one), layer(&a, two)), (2, 2));
    }

    #[test]
    fn toolpaths_go_on_following_shapes_put_in_a_group() {
        let mut a = working();
        let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
        let tool = default_tools()[0].clone();
        let paths = a.work.doc.vectors[0].paths.clone();
        let mut op = toolpath::blank_op(OpKind::Profile, "One".into(), tool, 0.1, paths);
        op.source = vec![one];
        a.keep_calculated(vec![(op, Arc::new(vec![Move { p: [3.0, 3.0, 0.0], rapid: false, join: false }]))], None);
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        assert!(a.work.doc.follow_tasks().is_empty(), "nothing changed yet");
        assert_eq!(a.output_problem(None), None);
        a.work.translate_selected(1.0, 0.0);
        let tasks = a.work.doc.follow_tasks();
        assert_eq!(tasks.len(), 1, "it follows the shape inside");
        assert_eq!(tasks[0].1.paths.len(), 1, "that one only");
        // Going back into it selects the group that holds it.
        assert_eq!(a.work.doc.vectors.top_of(one), Some(a.work.selection.shapes[0]));

        // A toolpath made from a whole group goes on with what was in it.
        let group = a.work.selection.shapes[0];
        a.work.doc.toolpaths[0].op.source = vec![group];
        a.ungroup_selected();
        assert_eq!(a.work.doc.toolpaths[0].op.source, [one, two]);
    }

    #[test]
    fn a_copied_group_comes_apart_into_shapes_of_their_own() {
        let mut a = working();
        let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        let first = a.work.selection.shapes[0];
        a.copy_selected();
        a.paste();
        let second = a.work.selection.shapes[0];
        assert_ne!(first, second);
        a.work.selection.shapes = vec![first, second];
        a.ungroup_selected();
        let mut ids: Vec<u64> = a.work.doc.vectors.iter().map(|v| v.id()).collect();
        assert_eq!(ids.len(), 4);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4, "no two the same");
    }

    #[test]
    fn a_group_is_saved_with_what_it_holds() {
        let mut a = working();
        let (one, two) = (add_circle(&mut a, [3.0, 3.0], 1.0), add_circle(&mut a, [7.0, 3.0], 1.0));
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        let text = serde_json::to_string(&a.work.doc).unwrap();
        let back: Doc = serde_json::from_str(&text).unwrap();
        assert_eq!(back.vectors[0].members.len(), 2);
        assert!(matches!(back.vectors[0].members[0].prim(), Prim::Circle { .. }));
        // A project saved before groups were kept like this still opens.
        let plain = serde_json::to_string(&Doc::default()).unwrap();
        assert!(serde_json::from_str::<Doc>(&plain).is_ok());
    }

    #[test]
    fn group_ungroup_join_and_weld() {
        let mut a = working();
        let one = add_circle(&mut a, [3.0, 3.0], 1.0);
        let two = add_circle(&mut a, [4.0, 3.0], 1.0);
        a.work.selection.shapes = vec![one, two];
        a.group_selected();
        assert_eq!(a.work.doc.vectors.len(), 1);
        a.ungroup_selected();
        assert_eq!(a.work.doc.vectors.len(), 2);
        a.boolean_selected(BoolOp::Weld);
        assert_eq!(a.work.doc.vectors.len(), 1);
        assert_eq!(a.work.doc.vectors[0].paths.len(), 1);

        let mut b = working();
        let l1 = b.work.doc.add_vector(vec![Path::open(vec![[0.0, 0.0], [1.0, 0.0]])], Prim::Free);
        let l2 = b.work.doc.add_vector(vec![Path::open(vec![[1.0, 0.0], [1.0, 1.0]])], Prim::Free);
        let l3 = b.work.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [0.0, 0.0]])], Prim::Free);
        b.work.selection.shapes = vec![l1, l2, l3];
        b.join_with(0.05);
        assert_eq!(b.work.doc.vectors.len(), 1);
        assert!(b.work.doc.vectors[0].paths[0].closed, "a loop of lines closes");
    }

    #[test]
    fn profile_flow_ends_in_preview_with_a_cut_through_ring() {
        let mut a = working();
        add_circle(&mut a, [4.3, 6.0], 1.2);
        a.start_op(OpKind::Profile);
        a.calculate_op();
        assert!(matches!(a.machining.right, RightMode::Preview));
        assert!(a.layout.view3d);
        a.preview(vec![0]);
        a.finish_preview();
        let sim = a.model3d.view.carve.sim.as_ref().unwrap();
        assert!(sim.grid.sample(4.3 + 1.325, 6.0) <= -0.49, "the ring goes through");
        assert_eq!(sim.grid.sample(4.3, 6.0), 0.0, "the disc is untouched");
        assert_eq!(sim.grid.sample(1.0, 1.0), 0.0, "the sheet is untouched");
        a.model3d.view.undo_preview();
        assert!(a.model3d.view.carve.sim.is_none());
    }

    #[test]
    fn calculate_without_a_selection_explains_itself() {
        let mut a = working();
        a.start_op(OpKind::Profile);
        a.calculate_op();
        match &a.machining.right {
            RightMode::Op { error: Some(e), .. } => assert!(e.contains("Select")),
            other => panic!("expected an explanation, got {other:?}"),
        }
        assert!(a.work.doc.toolpaths.is_empty());
    }

    #[test]
    fn model_shapes_feed_3d_cuts() {
        let mut a = working();
        add_circle(&mut a, [5.0, 5.0], 3.0);
        let form = ShapeForm {
            profile: Profile::Round,
            height: 0.4,
            base: 0.0,
            combine: Combine::Add,
            shaping: Default::default(),
            editing: None,
        };
        a.add_component(form);
        a.refresh_model();
        assert!((a.work.model.as_ref().unwrap().max() - 0.4).abs() < 0.01);
        a.start_op(OpKind::Finish3D);
        if let RightMode::Op { op, .. } = &mut a.machining.right {
            op.boundary = toolpath::Boundary::Material;
            op.raster = true;
        }
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths.len(), 1);
        a.preview(vec![0]);
        a.finish_preview();
        let sim = a.model3d.view.carve.sim.as_ref().unwrap();
        assert!(sim.grid.sample(5.0, 5.0) > -0.03, "peak is near the top");
        assert!(sim.grid.sample(0.5, 0.5) < -0.35, "around the shape is cut down");
    }

    #[test]
    fn a_clearance_tool_makes_a_second_path_for_the_wall() {
        let mut a = working();
        a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
        a.work.select_all();
        a.start_op(OpKind::Pocket);
        let big = a.work.doc.tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().clone();
        if let RightMode::Op { op, .. } = &mut a.machining.right {
            op.clearance_tool = Some(big);
        }
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths.len(), 2);
        assert!(a.work.doc.toolpaths[0].op.name.starts_with("Pocket 1 [Clear: "), "{}", a.work.doc.toolpaths[0].op.name);
        assert_eq!(a.work.doc.toolpaths[1].op.name, "Pocket 1");
        assert!(a.work.doc.toolpaths[1].op.rest_only);
    }

    /// Three clearing tools: a toolpath for each, the smaller ones cutting only what was left;
    /// changing the pocket again replaces them rather than adding more.
    #[test]
    fn clearing_tools_make_a_toolpath_each_and_editing_replaces_them() {
        let mut a = working();
        a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
        a.work.select_all();
        a.start_op(OpKind::Pocket);
        let tool = |a: &App, label: &str| a.work.doc.tools.iter().find(|t| t.label() == label).unwrap().clone();
        let (big, mid) = (tool(&a, "End Mill (0.5 inch)"), tool(&a, "End Mill (0.25 inch)"));
        if let RightMode::Op { op, .. } = &mut a.machining.right {
            op.clearance_tool = Some(big.clone());
            op.more_clearance = vec![mid.clone()];
            assert!(op.tool.dia < mid.dia, "the toolpath's own tool is the smallest");
        }
        a.calculate_op();
        let names: Vec<&str> = a.work.doc.toolpaths.iter().map(|t| t.op.name.as_str()).collect();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names[0].starts_with("Pocket 1 [Clear 1: ") && names[1].starts_with("Pocket 1 [Clear 2: "), "{names:?}");
        assert_eq!(names[2], "Pocket 1");
        let t = &a.work.doc.toolpaths;
        assert!(!t[0].op.rest_only && t[1].op.rest_only && t[2].op.rest_only);
        assert_eq!(t[1].op.clearance_tool.as_ref().map(|c| c.dia), Some(big.dia), "the middle one follows the big one");
        assert_eq!(t[2].op.last_clearance().map(|c| c.dia), Some(mid.dia), "the toolpath's own tool follows the middle one");
        // Edited again: still three.
        a.work.selection.toolpath = Some(2);
        a.edit_toolpath();
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths.len(), 3, "{:?}", a.work.doc.toolpaths.iter().map(|t| t.op.name.as_str()).collect::<Vec<_>>());
    }

    /// A V-Carve's clearing toolpath that would cut nothing is left out, with a message that
    /// says why: a narrow strip has no flat wide enough for a big clearing tool.
    #[test]
    fn an_empty_flat_clearing_is_dropped_with_a_reason() {
        for (width, flat, says) in [(0.2, 0.05, "wide enough"), (0.2, 0.4, "never gets down")] {
            let mut a = working();
            a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], width, 4.0, 0.0))], Prim::Free);
            a.work.select_all();
            a.start_op(OpKind::VCarve);
            let big = a.work.doc.tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().clone();
            let vbit = a.work.doc.tools.iter().find(|t| t.label() == "V-Bit (90 deg 1.25 inch)").unwrap().clone();
            if let RightMode::Op { op, .. } = &mut a.machining.right {
                op.tool = vbit;
                op.flat_depth = flat;
                op.clearance_tool = Some(big);
            }
            a.calculate_op();
            assert_eq!(a.work.doc.toolpaths.len(), 1, "only the carving is kept ({says})");
            assert_eq!(a.work.doc.toolpaths[0].op.kind, OpKind::VCarve);
            let note = a.work.notices.message.clone().unwrap_or_default();
            assert!(note.contains(says), "{note}");
        }
    }

    #[test]
    fn output_scales_when_the_machine_file_uses_another_unit() {
        let mut a = working();
        add_circle(&mut a, [5.0, 5.0], 1.0);
        a.start_op(OpKind::Drill);
        a.calculate_op();
        a.machining.machine_files.posts.index = 1;
        let text = a.gcode_text(None).unwrap();
        assert!(text.contains("G21"), "{text}");
        assert!(text.contains("X127.0000 Y127.0000 Z-12.7000"), "{text}");
    }

    #[test]
    fn a_loaded_post_processor_writes_the_machine_file() {
        let dir = std::env::temp_dir().join(format!("burin-posts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = dir.join("router.pp");
        crate::platform::write(&good, "POST_NAME = \"Router (mm) (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nVAR X_POSITION = [X|C|X|1.1]\nVAR Y_POSITION = [Y|C|Y|1.1]\nVAR Z_POSITION = [Z|C|Z|1.1]\nbegin HEADER\n\"(file [TP_FILENAME])\"\nbegin RAPID_MOVE\n\"G0 [X][Y][Z]\"\nbegin FEED_MOVE\n\"G1 [X][Y][Z]\"\nbegin FOOTER\n\"END\"\n").unwrap();
        crate::platform::write(dir.join("notes.pp"), "this is not a post processor").unwrap();
        crate::platform::write(dir.join("readme.txt"), "ignored").unwrap();
        let mut a = working();
        add_circle(&mut a, [5.0, 5.0], 1.0);
        a.start_op(OpKind::Drill);
        a.calculate_op();
        let files = PostsState::files_in(&dir);
        assert_eq!(files.len(), 2, "only .pp files: {files:?}");
        let (added, failed) = a.machining.machine_files.posts.load(files.clone());
        assert_eq!(added, 1);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].contains("notes.pp") && failed[0].contains("POST_NAME"), "{failed:?}");
        assert_eq!(a.machining.machine_files.posts.load(vec![good]).0, 0, "the same file isn't added twice");
        a.machining.machine_files.posts.index = toolpath::POSTS.len();
        assert_eq!(a.machining.machine_files.posts.name(a.machining.machine_files.posts.index), "Router (mm) (*.tap)");
        assert_eq!(a.machining.machine_files.posts.extension(a.machining.machine_files.posts.index), "tap");
        let text = a.gcode_text_named(None, "plate").unwrap();
        assert!(text.starts_with("(file plate)\n"), "{text}");
        assert!(
            text.contains("G0 X127.0Y127.0Z5.1\nG1 Z-12.7\n"),
            "the job's inches become the file's mm, and only what changed is written: {text}"
        );
        assert!(text.trim_end().ends_with("END"));
        a.machining.machine_files.posts.remove_selected();
        assert!(a.machining.machine_files.posts.loaded.is_empty());
        assert_eq!(a.machining.machine_files.posts.index, 0, "falls back to a built-in format");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_sample_project_is_complete() {
        let mut a = App::for_tests();
        a.load_sample();
        assert_eq!(a.work.doc.vectors.len(), 3);
        assert_eq!(a.work.doc.components.len(), 2);
        assert_eq!(a.work.doc.toolpaths.len(), 3);
        assert!(a.gcode_text(None).unwrap().contains("Toolpath: Profile 1"));
    }

    #[test]
    fn every_clipart_shape_is_closed_and_has_area() {
        for name in CLIPART {
            let p = clipart_shape(name);
            assert!(p[0].closed && geom::signed_area(&p[0].pts).abs() > 0.2, "{name}");
        }
    }
}

mod file_format_tests {
    use super::*;
    use crate::project::{Doc, Prim, Unreadable, FORMAT};
    use std::path::Path;

    /// testdata/: one invented project per released version, never a real job.
    fn testdata() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata")
    }

    /// A small invented project: a circle cut round, a rectangle pocketed, and a text.
    fn sample() -> App {
        let mut a = App::for_tests();
        a.new_file();
        a.confirm_job();
        let circle = Prim::Circle { c: [3.0, 3.0], r: 1.5 };
        let round = a.work.doc.add_vector(circle.paths(), circle);
        let rect = Prim::Rect { c: [7.0, 6.0], w: 3.0, h: 2.0, corner: 0.25 };
        let pocket = a.work.doc.add_vector(rect.paths(), rect);
        let text = Prim::Text { at: [2.0, 8.0], height: 0.8, text: "Burin".into(), style: Default::default() };
        a.work.doc.add_vector(text.paths(), text);
        a.work.selection.shapes = vec![round];
        a.start_op(toolpath::OpKind::Profile);
        a.calculate_op();
        a.work.selection.shapes = vec![pocket];
        a.start_op(toolpath::OpKind::Pocket);
        a.calculate_op();
        a.work.doc.notes = "An invented project for the file format tests.".into();
        a
    }

    /// Writes this version's sample, once per release:
    /// BURIN_WRITE_SAMPLE=1 cargo test --release write_the_sample -- --ignored
    /// (BURIN_WRITE_SAMPLE=unstamped writes it as files were before format numbers.)
    #[test]
    #[ignore = "generator: set BURIN_WRITE_SAMPLE=1 to write this version's sample project into testdata/"]
    fn write_the_sample_project_of_this_version() {
        let Ok(how) = std::env::var("BURIN_WRITE_SAMPLE") else { return };
        let a = sample();
        let text = if how == "unstamped" { serde_json::to_string(&a.work.doc).unwrap() } else { a.work.doc.to_text().unwrap() };
        let file = testdata().join(format!("project-{}.burin", env!("CARGO_PKG_VERSION")));
        std::fs::create_dir_all(testdata()).unwrap();
        std::fs::write(&file, text).unwrap();
    }

    #[test]
    fn every_sample_project_of_a_released_version_still_opens() {
        let mut seen = 0;
        for entry in std::fs::read_dir(testdata()).expect("testdata/ is in the repository") {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "burin") {
                continue;
            }
            let mut a = App::for_tests();
            a.open_path(path.clone()).unwrap_or_else(|why| panic!("{why}"));
            let name = path.display();
            assert_eq!(a.work.doc.vectors.len(), 3, "{name}");
            assert!(a.work.doc.vectors.iter().any(|v| matches!(v.prim(), Prim::Text { text, .. } if text == "Burin")), "{name}");
            assert_eq!(a.work.doc.toolpaths.len(), 2, "{name}");
            for tp in &a.work.doc.toolpaths {
                assert!(tp.moves().iter().any(|m| !m.rapid), "{name}: {} is worked out again", tp.op.name);
            }
            assert!(a.work.doc.notes.contains("invented"), "{name}");
            seen += 1;
        }
        assert!(seen >= 1, "no sample project in testdata/");
    }

    #[test]
    fn a_saved_project_says_its_format_and_who_wrote_it_first() {
        let text = sample().work.doc.to_text().unwrap();
        assert!(text.starts_with(&format!("{{\"format\":1,\"written_by\":\"{}\",", env!("CARGO_PKG_VERSION"))), "{}", &text[..80]);
        let back = Doc::from_text(&text).unwrap();
        assert_eq!(back.vectors.len(), 3);
    }

    #[test]
    fn a_project_from_a_newer_burin_is_refused_with_a_reason() {
        let text = sample().work.doc.to_text().unwrap().replacen("\"format\":1", &format!("\"format\":{}", FORMAT + 1), 1).replacen(
            env!("CARGO_PKG_VERSION"),
            "99.0.0",
            1,
        );
        let why = Doc::from_text(&text).unwrap_err();
        assert_eq!(why, Unreadable::Newer { format: FORMAT + 1, written_by: "99.0.0".into() });
        let said = why.say(Path::new("job.burin"));
        assert!(said.contains("99.0.0") && said.contains("newer"), "{said}");
        // And the project open stays as it was.
        let mut a = sample();
        let file = std::env::temp_dir().join(format!("burin-newer-{}.burin", std::process::id()));
        std::fs::write(&file, &text).unwrap();
        assert!(a.open_path(file.clone()).unwrap_err().contains("newer"));
        assert_eq!(a.work.doc.toolpaths.len(), 2);
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn files_from_before_format_numbers_and_other_files_are_told_apart() {
        let old = serde_json::to_string(&sample().work.doc).unwrap();
        assert!(Doc::from_text(&old).is_ok(), "a file with no format number is format 0");
        assert_eq!(Doc::from_text("not a project").unwrap_err(), Unreadable::NotAProject);
        assert_eq!(Doc::from_text("{\"format\":1}").unwrap_err(), Unreadable::NotAProject);
    }
}
