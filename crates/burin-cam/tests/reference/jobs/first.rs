//! Jobs written by every machine file writer: profiles, pockets, holes, carving and more.

use super::*;

/// Outlines cut every way: either side, tabs, leads, the three ramps, a last pass, open lines.
pub(crate) fn profiles() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ops = vec![
        make(OpKind::Profile, "Outside, tabs and round leads", mill(), 12.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4);
            (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 4.0, true, true, 3.0);
        }),
        make(OpKind::Profile, "Inside, smooth ramp", mill(), 6.0, vec![s.hole(), s.slot()], |o| {
            (o.side, o.ramp, o.ramp_distance) = (Side::Inside, true, 8.0)
        }),
        make(OpKind::Profile, "Spiral ramp, the other way round", mill(), 6.0, vec![s.blob()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_distance, o.climb) = (true, RampKind::Spiral, 0.0, false)
        }),
        make(OpKind::Profile, "Zig-zag ramp, straight lead", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_distance, o.lead, o.lead_distance) = (true, RampKind::ZigZag, 6.0, true, 3.0)
        }),
        make(OpKind::Profile, "Last pass, square corners", mill(), 6.0, vec![s.star()], |o| {
            (o.last_pass, o.last_allowance, o.sharp_corners) = (true, 0.4, true)
        }),
        make(OpKind::Profile, "Open lines", mill(), 4.0, vec![s.wave(), s.straight()], |o| o.side = Side::On),
        make(OpKind::Profile, "Open lines, there and back", mill(), 4.0, vec![s.wave(), s.straight()], |o| {
            (o.side, o.zigzag_open, o.start_depth) = (Side::On, true, 1.0)
        }),
    ];
    small_job("profiles", ops)
}

/// Areas cleared every way, the origin in the middle of the sheet and height zero on the bed.
pub(crate) fn pockets() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let big = || tool(ToolKind::EndMill, 6.0);
    let ops = vec![
        make(OpKind::Pocket, "Rings", mill(), 5.0, s.plate(), |_| {}),
        make(OpKind::Pocket, "Rings, ramp, a lift each depth", mill(), 5.0, vec![s.blob(), s.slot()], |o| {
            (o.ramp, o.ramp_distance, o.fewer_lifts) = (true, 6.0, false)
        }),
        make(OpKind::Pocket, "Rows at an angle", mill(), 3.0, s.plate(), |o| (o.raster, o.raster_angle) = (true, 30.0)),
        make(OpKind::Pocket, "Rows both ways, outline first", mill(), 3.0, vec![s.five_sides()], |o| {
            (o.raster, o.raster_second, o.profile_pass) = (true, true, ProfilePass::First)
        }),
        make(OpKind::Pocket, "Adaptive", mill(), 3.0, vec![s.star()], |o| (o.adaptive, o.ramp, o.ramp_distance) = (true, true, 5.0)),
        // A larger tool first, then the toolpath's own only where that one couldn't reach.
        make(OpKind::Pocket, "Star [Clear]", big(), 5.0, vec![s.outline(), s.star()], |_| {}),
        make(OpKind::Pocket, "Star", mill(), 5.0, vec![s.outline(), s.star()], |o| (o.rest_only, o.clearance_tool) = (true, Some(big()))),
    ];
    Job { origin: [60.0, 40.0], z_on_bed: true, ..small_job("pockets", ops) }
}

/// Holes: drilled in pecks with a pause at the bottom, and threads milled inside and outside.
pub(crate) fn holes() -> Job {
    let s = Shapes(1.0);
    let thin = || tool(ToolKind::EndMill, 2.0);
    let round = |c: P, r: f64| vec![Path::closed(circle(c, r))];
    let ops = vec![
        make(OpKind::Drill, "Drilled in pecks", tool(ToolKind::Drill, 6.0), 12.0, s.spots(), |o| {
            (o.peck, o.dwell, o.retract_gap) = (true, 0.5, 1.0)
        }),
        make(OpKind::Drill, "Drilled in one go", tool(ToolKind::Drill, 6.0), 4.0, vec![s.hole()], |_| {}),
        make(OpKind::Thread, "Thread in a hole", thin(), 8.0, round([40.0, 40.0], 5.0), |o| (o.thread_pitch, o.thread_passes) = (1.5, 2)),
        make(OpKind::Thread, "Left-hand thread round a post", thin(), 6.0, round([84.0, 40.0], 6.0), |o| {
            (o.thread_pitch, o.thread_passes, o.thread_inside, o.thread_left) = (1.0, 3, false, true)
        }),
    ];
    small_job("holes", ops)
}

/// What a V-bit and an engraving point do, with the cut slowed near tight corners.
pub(crate) fn carving() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let point = || tool(ToolKind::Engraving, 0.5);
    let ops = vec![
        make(OpKind::VCarve, "V-carve", vee(), 6.0, vec![s.star(), s.slot()], |_| {}),
        make(OpKind::VCarve, "V-carve, flat bottom", vee(), 6.0, vec![s.five_sides()], |o| o.flat_depth = 2.0),
        make(OpKind::VCarve, "V-carve with an end mill", tool(ToolKind::EndMill, 2.0), 6.0, vec![s.blob()], |o| {
            (o.flat_depth, o.clear_flat) = (2.0, true)
        }),
        make(OpKind::Prism, "Prism", vee(), 8.0, vec![s.hole()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", vee(), 3.0, vec![s.outline(), s.hole()], |o| (o.chamfer_width, o.chamfer_direction) = (2.0, true)),
        make(OpKind::Engrave, "Engraved lines", point(), 0.3, vec![s.wave(), s.straight()], |o| o.side = Side::On),
        make(OpKind::Engrave, "Engraved, hatched both ways", point(), 0.3, vec![s.slot()], |o| {
            (o.fill, o.hatch, o.cross_hatch, o.stepover) = (true, true, true, 0.8)
        }),
    ];
    Job { corner_share: Some(0.5), ..small_job("carving", ops) }
}

/// Cuts with a round-nosed tool along lines: flutes, a texture, a moulding.
pub(crate) fn strokes() -> Job {
    let s = Shapes(1.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let ops = vec![
        make(OpKind::Flute, "Flutes", ball(), 3.0, vec![s.wave(), s.straight()], |_| {}),
        make(OpKind::Flute, "Flutes, ramp at the start only", ball(), 3.0, vec![s.straight()], |o| {
            (o.flute_ends, o.flute_ramp) = (FluteEnds::Start, 30.0)
        }),
        make(OpKind::Texture, "Texture", ball(), 1.5, vec![s.five_sides()], |o| {
            (o.tex_cut, o.tex_length, o.stepover) = ([0.8, 1.5], [6.0, 12.0], 4.0)
        }),
        make(
            OpKind::Moulding,
            "Moulding",
            tool(ToolKind::BallNose, 3.0),
            4.0,
            vec![s.wave(), Path::open(vec![[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]])],
            |o| o.stepover = 1.0,
        ),
    ];
    small_job("strokes", ops)
}

/// A small 3D model roughed and finished every way, and an outline following its surface.
pub(crate) fn relief() -> Job {
    let s = Shapes(0.5);
    let size = JobSize::new(60.0, 40.0, 8.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ball = || tool(ToolKind::BallNose, 3.0);
    let ops = vec![
        make(OpKind::Rough3D, "Roughing by levels", mill(), 2.0, Vec::new(), |o| (o.z_level, o.boundary) = (true, Boundary::Material)),
        make(OpKind::Rough3D, "Roughing by levels, rows, each region to the bottom", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.depth_first, o.boundary, o.raster) = (true, true, Boundary::Material, true)
        }),
        make(OpKind::Rough3D, "Roughing along the surface", mill(), 2.0, Vec::new(), |o| {
            (o.z_level, o.boundary) = (false, Boundary::Material)
        }),
        make(OpKind::Finish3D, "Finishing in rows", ball(), 2.0, Vec::new(), |o| {
            (o.raster, o.boundary, o.stepover) = (true, Boundary::Material, 0.8)
        }),
        make(OpKind::Finish3D, "Finishing in rings, inside a shape", ball(), 2.0, vec![s.outline()], |o| {
            (o.raster, o.boundary, o.stepover) = (false, Boundary::Model, 0.8)
        }),
        make(OpKind::Profile, "Outline following the model", mill(), 1.0, vec![s.outline()], |o| o.project = true),
    ];
    let model = hills(&size, 3_000, [[20.0, 18.0, 10.0, 2.0], [40.0, 22.0, 7.0, 1.2]]);
    Job {
        name: "relief",
        metric: true,
        size,
        machine: MACHINE,
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: Some(model),
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// A job drawn in inches, on a sheet 4.8 by 3.2 and half an inch thick.
pub(crate) fn inches() -> Job {
    let s = Shapes(0.04);
    let mill = || tool_in(ToolKind::EndMill, 0.125, false);
    let ops = vec![
        make(OpKind::Pocket, "Pocket", mill(), 0.2, vec![s.blob(), s.slot()], |_| {}),
        make(OpKind::Drill, "Holes", tool_in(ToolKind::Drill, 0.25, false), 0.5, s.spots(), |o| (o.peck, o.dwell) = (true, 0.25)),
        make(OpKind::VCarve, "V-carve", tool_in(ToolKind::VBit, 0.5, false), 0.25, vec![s.five_sides()], |_| {}),
        make(OpKind::Chamfer, "Chamfer", tool_in(ToolKind::VBit, 0.5, false), 0.1, vec![s.hole()], |o| o.chamfer_width = 0.06),
        make(OpKind::Profile, "Cut out", tool_in(ToolKind::EndMill, 0.25, false), 0.5, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 0.3, 0.1, 3);
            (o.ramp, o.ramp_distance) = (true, 0.5);
        }),
        make(OpKind::Profile, "Round leads", mill(), 0.1, vec![s.outline()], |o| {
            (o.lead, o.lead_distance, o.lead_out, o.lead_circular, o.lead_radius) = (true, 0.5, true, true, 0.5)
        }),
    ];
    Job {
        name: "inches",
        metric: false,
        size: JobSize::new(4.8, 3.2, 0.5),
        machine: Machine::new(0.2, [0.0, 0.0, 0.8], 0.08),
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: None,
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// An invented picture, 96 by 64: soft waves of grey with a dark ring, held as the file "waves".
pub(crate) fn hold_picture() -> &'static str {
    let picture = image::GrayImage::from_fn(96, 64, |x, y| {
        let (x, y) = (x as f64, y as f64);
        let waves = 0.5 + 0.5 * (x / 9.0).sin() * (y / 7.0).cos();
        let ring = (((x - 60.0).hypot(y - 30.0) - 18.0).abs() / 4.0).min(1.0);
        image::Luma([(255.0 * waves * ring) as u8])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture.write_to(&mut bytes, image::ImageFormat::Png).expect("the picture as a file");
    burin_cam::photo::hold("waves", &std::sync::Arc::new(bytes.into_inner()));
    "waves"
}

/// Pictures carved with a V-bit: a picture as grooves and as pencil strokes, and the 3D model
/// seen from above the same two ways.
pub(crate) fn pictures() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let file = hold_picture();
    let placed = |change: &dyn Fn(&mut PhotoSource)| {
        let mut src = PhotoSource { file: file.into(), at: [14.0, 12.0], size: [90.0, 60.0], ..PhotoSource::default() };
        change(&mut src);
        Some(src)
    };
    let of_model = |sketch: bool| Some(PhotoSource { from_model: true, sketch, ..PhotoSource::default() });
    let ops = vec![
        make(OpKind::Photo, "Picture in grooves", vee(), 1.5, Vec::new(), |o| o.photo = placed(&|_| {})),
        make(OpKind::Photo, "Picture turned, light parts deep, inside a shape", vee(), 1.0, vec![s.outline()], |o| {
            o.photo = placed(&|p| (p.angle, p.light_deep, p.contrast) = (20.0, true, 1.6));
            (o.raster_angle, o.stepover, o.start_depth) = (45.0, 2.0, 0.2);
        }),
        make(OpKind::Photo, "Picture as pencil strokes", vee(), 1.0, Vec::new(), |o| {
            o.photo = placed(&|p| (p.sketch, p.detail) = (true, 0.7))
        }),
        make(OpKind::Photo, "Model in grooves", vee(), 1.2, vec![s.outline()], |o| o.photo = of_model(false)),
        make(OpKind::Photo, "Model as pencil strokes", vee(), 1.0, Vec::new(), |o| o.photo = of_model(true)),
    ];
    let model = hills(&SMALL, 6_000, [[40.0, 40.0, 26.0, 6.0], [86.0, 44.0, 18.0, 4.0]]);
    Job { model: Some(model), ..small_job("pictures", ops) }
}

/// Toolpaths with one tool merged into one, cut by cut: part by part in the usual order, in
/// the order they were picked, and one toolpath taken up again from its fifth cut.
pub(crate) fn merged() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let parts = [
        make(OpKind::Profile, "Inside", mill(), 6.0, vec![s.hole(), s.slot()], |o| o.side = Side::Inside),
        make(OpKind::Pocket, "Pocket", mill(), 3.0, vec![s.blob()], |_| {}),
        make(OpKind::Drill, "Holes", mill(), 5.0, s.spots(), |o| o.peck = true),
        make(OpKind::Profile, "Outside", mill(), 12.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4)
        }),
    ];
    let made: Vec<Vec<Move>> = parts.iter().map(|op| generate(op, MACHINE, &SMALL, None).expect("a part to merge")).collect();
    let lists: Vec<&[Move]> = made.iter().map(|m| m.as_slice()).collect();
    let picked = OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    let named = |name: &str| make(OpKind::Profile, name, mill(), 12.0, Vec::new(), |_| {});
    let ops = vec![named("Merged, part by part"), named("Merged, as picked"), named("Holes, from the fifth cut on")];
    let given = vec![
        (0, toolpath::merged_moves(&lists, OrderChoices::default(), true, MACHINE, true), None),
        (1, toolpath::merged_moves(&lists, picked, false, MACHINE, true), None),
        (2, toolpath::moves_from_cut(&made[2], 4, MACHINE, true), None),
    ];
    Job { given, ..small_job("merged", ops) }
}

/// A path kept with its true arcs, as a file from another program gives it: a slot with round
/// ends and a round hole, each curve also as a few straight sides. Files written with arcs take
/// the arcs as they are; the others follow the straight sides.
pub(crate) fn kept_arcs() -> Job {
    let (safe, z) = (MACHINE.safe_z(), -2.0);
    let fast = |x: f64, y: f64, z: f64| Move { p: [x, y, z], rapid: true, join: false };
    let cut = |x: f64, y: f64, z: f64| Move { p: [x, y, z], rapid: false, join: false };
    let mut moves = Vec::new();
    let mut steps = Vec::new();
    let straight = |moves: &mut Vec<Move>, steps: &mut Vec<Step>, m: Move| {
        moves.push(m);
        steps.push(Step::Straight(m));
    };
    // An arc about `centre` from where the path is, `turn` degrees round (anticlockwise above zero):
    // twelve straight sides in the moves, one arc in the steps.
    let arc = |moves: &mut Vec<Move>, steps: &mut Vec<Step>, centre: [f64; 2], turn: f64| {
        let from = moves[moves.len() - 1].p;
        let (r, a0) = ((from[0] - centre[0]).hypot(from[1] - centre[1]), (from[1] - centre[1]).atan2(from[0] - centre[0]));
        let at = |k: usize| {
            let a = a0 + turn.to_radians() * k as f64 / 12.0;
            [centre[0] + r * a.cos(), centre[1] + r * a.sin(), from[2]]
        };
        moves.extend((1..=12).map(|k| Move { p: at(k), rapid: false, join: false }));
        steps.push(Step::Arc { end: at(12), centre, counter_clockwise: turn > 0.0 });
    };
    let home = Move { p: MACHINE.home(), rapid: true, join: false };
    straight(&mut moves, &mut steps, home);
    // The slot, anticlockwise.
    straight(&mut moves, &mut steps, fast(20.0, 20.0, safe));
    straight(&mut moves, &mut steps, cut(20.0, 20.0, z));
    straight(&mut moves, &mut steps, cut(60.0, 20.0, z));
    arc(&mut moves, &mut steps, [60.0, 30.0], 180.0);
    straight(&mut moves, &mut steps, cut(20.0, 40.0, z));
    arc(&mut moves, &mut steps, [20.0, 30.0], 180.0);
    straight(&mut moves, &mut steps, fast(20.0, 20.0, safe));
    // The hole, clockwise, in two halves.
    straight(&mut moves, &mut steps, fast(98.0, 50.0, safe));
    straight(&mut moves, &mut steps, cut(98.0, 50.0, z));
    arc(&mut moves, &mut steps, [90.0, 50.0], -180.0);
    arc(&mut moves, &mut steps, [90.0, 50.0], -180.0);
    straight(&mut moves, &mut steps, fast(98.0, 50.0, safe));
    straight(&mut moves, &mut steps, home);
    let ops = vec![make(OpKind::Profile, "Kept with its arcs", tool(ToolKind::EndMill, 3.0), 2.0, Vec::new(), |_| {})];
    Job { given: vec![(0, moves, Some(steps))], ..small_job("kept-arcs", ops) }
}
