//! Jobs written by Burin's own writer only: entries, clearing, flats, surfaces, orders, lines, parts.

use super::*;

/// Outlines: where they start and how they go down, in and out, and their tabs, passes and last pass.
pub(crate) fn entries() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A round end on a narrow neck, drawn from the corner where the two meet.
    let keyhole = || {
        let mut pts: Vec<P> = (0..=40)
            .map(|k| k as f64 / 40.0 * 300.0 - 60.0)
            .map(|a| a.to_radians())
            .map(|a| [60.0 + 10.0 * a.cos(), 50.0 + 10.0 * a.sin()])
            .collect();
        pts.extend([[55.0, 20.0], [65.0, 20.0]]);
        Path::closed(pts)
    };
    let near = |place: u8| move |o: &mut Op| o.start_at = StartAt::Near(place);
    let ops = vec![
        make(OpKind::Profile, "From the corner's arc", mill(), 2.0, vec![keyhole()], |o| o.start_at = StartAt::Keep),
        make(OpKind::Profile, "From the corner's arc, inside", mill(), 2.0, vec![keyhole()], |o| {
            (o.start_at, o.side) = (StartAt::Keep, Side::Inside)
        }),
        make(OpKind::Profile, "From the top left", mill(), 2.0, vec![s.outline(), s.star()], near(0)),
        make(OpKind::Profile, "From the bottom right, lines too", mill(), 2.0, vec![s.hole(), s.wave(), s.straight()], near(4)),
        make(OpKind::Profile, "On closed lines", mill(), 2.0, vec![s.outline(), s.star()], |o| o.side = Side::On),
        make(OpKind::Profile, "Tabs and a ramp", mill(), 9.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 4.0, 3);
            (o.ramp, o.ramp_distance) = (true, 20.0);
        }),
        make(OpKind::Profile, "Tabs on curves, a spiral ramp", mill(), 9.0, vec![s.blob()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 4.0, 4.0, 2);
            (o.ramp, o.ramp_kind) = (true, RampKind::Spiral);
        }),
        make(OpKind::Profile, "Tabs where they were put, one at the start", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.start_at) = (true, 6.0, 2.0, StartAt::Near(6));
            o.tab_spots = vec![[15.0, 20.0], [60.0, 68.0], [105.0, 40.0], [60.0, 40.0]];
        }),
        make(OpKind::Profile, "Tabs, led in and run on", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count, o.tabs_off_corners) = (true, 6.0, 2.0, 3, false);
            (o.lead, o.lead_distance, o.lead_out, o.overcut) = (true, 5.0, true, 60.0);
        }),
        make(OpKind::Profile, "Run on past the start", mill(), 2.0, vec![s.hole()], |o| (o.side, o.overcut) = (Side::Inside, 4.0)),
        make(OpKind::Profile, "Down the lead", mill(), 6.0, vec![s.outline()], |o| {
            (o.lead, o.lead_distance, o.lead_circular, o.lead_radius) = (true, 6.0, true, 5.0);
            (o.ramp, o.ramp_on_lead) = (true, true);
        }),
        make(OpKind::Profile, "There and back down the lead", mill(), 6.0, vec![s.outline()], |o| {
            (o.lead, o.lead_by_angle, o.lead_sweep, o.lead_circular, o.lead_radius) = (true, true, 60.0, true, 5.0);
            (o.ramp, o.ramp_on_lead, o.ramp_kind, o.lead_out) = (true, true, RampKind::ZigZag, true);
        }),
        make(
            OpKind::Profile,
            "Leads shortened between close shapes",
            mill(),
            2.0,
            vec![round([30.0, 40.0], 10.0), round([56.0, 40.0], 10.0)],
            |o| (o.lead, o.lead_distance, o.lead_angle) = (true, 12.0, 45.0),
        ),
        make(OpKind::Profile, "No room for a lead", mill(), 2.0, vec![round([30.0, 40.0], 10.0), round([54.0, 40.0], 10.0)], |o| {
            (o.lead, o.lead_distance, o.start_at) = (true, 20.0, StartAt::Near(3))
        }),
        make(OpKind::Profile, "Leads in narrow shapes", mill(), 2.0, vec![s.slot(), s.hole()], |o| {
            (o.side, o.lead, o.lead_distance) = (Side::Inside, true, 6.0)
        }),
        make(OpKind::Profile, "Lead into a circle of few points", mill(), 2.0, vec![Path::closed(polygon([60.0, 40.0], 12.0, 16))], |o| {
            (o.side, o.lead, o.lead_distance, o.start_at) = (Side::Inside, true, 4.0, StartAt::Keep)
        }),
        make(OpKind::Profile, "Lines, led in and out", mill(), 6.0, vec![s.straight()], |o| {
            (o.side, o.lead, o.lead_distance, o.lead_out, o.ramp, o.ramp_distance) = (Side::On, true, 4.0, true, true, 8.0)
        }),
        make(OpKind::Profile, "Zig-zag by its angle", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_by_angle, o.ramp_angle) = (true, RampKind::ZigZag, true, 15.0)
        }),
        make(OpKind::Profile, "Zig-zag by its angle, several times", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_kind, o.ramp_by_angle, o.ramp_angle, o.ramp_angle_limit) = (true, RampKind::ZigZag, true, 5.0, 6.0)
        }),
        make(OpKind::Profile, "Zig-zag up to a tab", mill(), 6.0, vec![s.outline()], |o| {
            (o.tabs, o.tab_length, o.tab_thickness, o.tab_count) = (true, 6.0, 2.0, 4);
            (o.ramp, o.ramp_kind, o.ramp_distance) = (true, RampKind::ZigZag, 80.0);
        }),
        make(OpKind::Profile, "Smooth ramp by its angle, impossible", mill(), 6.0, vec![s.five_sides()], |o| {
            (o.ramp, o.ramp_by_angle, o.ramp_angle) = (true, true, 120.0)
        }),
        make(OpKind::Profile, "Last pass the other way, as drawn", mill(), 9.0, vec![s.hole(), s.slot(), s.blob()], |o| {
            (o.last_pass, o.last_allowance, o.last_reverse, o.order, o.order_choices) = (true, 0.4, true, Order::AsDrawn, None)
        }),
        make(OpKind::Profile, "Last pass after a spiral", mill(), 6.0, vec![s.five_sides(), s.hole()], |o| {
            (o.last_pass, o.last_allowance, o.ramp, o.ramp_kind) = (true, 0.4, true, RampKind::Spiral)
        }),
        make(OpKind::Profile, "Last pass, led in", mill(), 6.0, vec![s.slot(), s.hole()], |o| {
            (o.side, o.last_pass, o.last_allowance, o.lead, o.lead_distance, o.overcut) = (Side::Inside, true, 1.6, true, 2.0, 1.0)
        }),
        make(OpKind::Profile, "Passes by hand, and lines from either end", mill(), 4.0, vec![s.straight(), s.wave()], |o| {
            (o.side, o.open_either_way, o.zigzag_open) = (Side::On, true, true);
            o.passes = vec![1.0, 2.5, 4.0];
        }),
        make(OpKind::Profile, "A thin last depth, lines from either end", mill(), 7.0, vec![s.wave(), s.straight()], |o| {
            (o.side, o.open_either_way, o.last_thickness) = (Side::On, true, 0.5)
        }),
        make(OpKind::Profile, "Whole passes, a shorter last", mill(), 7.0, vec![s.hole()], |o| o.keep_exact = true),
    ];
    own_job("entries", ops)
}

/// Areas cleared where the passes leave something: corners, bends, bulges, snug holes, rows down a ramp.
pub(crate) fn clearing() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A wide body with a narrow nose.
    let nose = || Path::closed(vec![[15.0, 10.0], [45.0, 10.0], [45.0, 12.0], [62.0, 16.0], [45.0, 20.0], [45.0, 22.0], [15.0, 22.0]]);
    // A strip with a bulge in its side.
    let bulge = || {
        Path::closed(vec![[70.0, 10.0], [110.0, 10.0], [110.0, 15.7], [93.0, 15.7], [93.0, 16.6], [87.0, 16.6], [87.0, 15.7], [70.0, 15.7]])
    };
    // A quarter of a round band.
    let band = |width: f64| {
        let at = |r: f64, k: usize| [12.0 + r * (k as f64 * TAU / 120.0).cos(), 30.0 + r * (k as f64 * TAU / 120.0).sin()];
        Path::closed((0..=30).map(|k| at(34.0, k)).chain((0..=30).rev().map(|k| at(34.0 - width, k))).collect())
    };
    let wedge = || Path::closed(vec![[60.0, 30.0], [108.0, 30.0], [64.0, 62.0]]);
    let ops = vec![
        make(OpKind::Pocket, "Rings far apart", mill(), 4.0, vec![nose(), bulge(), band(6.6), wedge()], |o| o.stepover = 2.8),
        make(OpKind::Pocket, "Rings as far apart as the tool", mill(), 2.0, vec![s.star(), s.five_sides(), s.hole()], |o| o.stepover = 3.0),
        make(OpKind::Pocket, "Rings round an island, far apart", mill(), 2.0, s.plate(), |o| o.stepover = 2.6),
        make(
            OpKind::Pocket,
            "Holes with something left in the middle",
            mill(),
            4.0,
            vec![round([30.0, 40.0], 3.3), round([50.0, 40.0], 1.5), round([70.0, 40.0], 6.2), round([90.0, 40.0], 1.6)],
            |o| o.stepover = 2.8,
        ),
        make(OpKind::Pocket, "Rows down a ramp, outline last", mill(), 5.0, vec![s.star(), s.slot()], |o| {
            (o.raster, o.ramp, o.ramp_distance, o.raster_allowance, o.profile_pass) = (true, true, 5.0, 0.3, ProfilePass::Last)
        }),
        make(OpKind::Pocket, "Rows with no outline", mill(), 3.0, vec![wedge(), s.blob()], |o| {
            (o.raster, o.raster_angle, o.stepover, o.profile_pass) = (true, 20.0, 2.0, ProfilePass::None)
        }),
        make(OpKind::Pocket, "Rows with a wider allowance", mill(), 2.0, s.plate(), |o| {
            (o.raster, o.raster_allowance, o.allowance, o.stepover, o.climb) = (true, 1.5, 0.4, 2.7, false)
        }),
        make(OpKind::Pocket, "With an open line", mill(), 2.0, vec![s.star(), s.straight()], |_| {}),
        make(OpKind::Pocket, "Rows round islands, no outline", mill(), 2.0, s.plate(), |o| {
            (o.raster, o.stepover, o.profile_pass) = (true, 2.4, ProfilePass::None)
        }),
        make(OpKind::Pocket, "Adaptive in a narrow slot", mill(), 2.0, vec![Path::closed(rect([60.0, 40.0], 30.0, 4.1, 0.3))], |o| {
            (o.adaptive, o.ramp) = (true, true)
        }),
        make(OpKind::Pocket, "Adaptive in a wedge", mill(), 3.0, vec![wedge()], |o| (o.adaptive, o.ramp) = (true, true)),
        make(OpKind::Pocket, "Adaptive, no ramp", mill(), 3.0, vec![band(9.0)], |o| o.adaptive = true),
        make(OpKind::Pocket, "Star after two tools", tool(ToolKind::EndMill, 2.0), 4.0, vec![s.star()], |o| {
            (o.rest_only, o.clearance_tool) = (true, Some(tool(ToolKind::EndMill, 12.0)));
            o.more_clearance = vec![tool(ToolKind::EndMill, 3.0), tool(ToolKind::EndMill, 6.0)];
        }),
        make(OpKind::Pocket, "Nearest first", mill(), 2.0, vec![wedge(), round([24.0, 20.0], 6.0), s.slot()], |o| o.order_choices = None),
        make(OpKind::Pocket, "As drawn", mill(), 2.0, vec![wedge(), round([24.0, 20.0], 6.0)], |o| o.order = Order::AsDrawn),
    ];
    own_job("clearing", ops)
}

/// Carving to a flat bottom, with a tool that clears it or without, and with a ball nose.
pub(crate) fn flats() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let thin = || tool(ToolKind::EndMill, 2.0);
    let round = |c: P, r: f64| Path::closed(circle(c, r));
    // A wide shape with two round holes side by side, a thin waist between them.
    let eight = || vec![Path::closed(rect([40.0, 40.0], 50.0, 30.0, 4.0)), round([30.0, 40.0], 8.0), round([49.0, 40.0], 8.0)];
    // Two wide ends joined by a narrow neck.
    let neck = || {
        Path::closed(vec![
            [75.0, 10.0],
            [95.0, 10.0],
            [95.0, 34.0],
            [86.0, 34.0],
            [86.0, 46.0],
            [95.0, 46.0],
            [95.0, 70.0],
            [75.0, 70.0],
            [75.0, 46.0],
            [84.0, 46.0],
            [84.0, 34.0],
            [75.0, 34.0],
        ])
    };
    let ops = vec![
        make(OpKind::VCarve, "End mill after a larger one", thin(), 6.0, vec![s.star(), neck()], |o| {
            (o.flat_depth, o.clearance_tool) = (3.0, Some(tool(ToolKind::EndMill, 6.0)))
        }),
        make(OpKind::VCarve, "End mill to its own depth", thin(), 3.0, vec![s.hole()], |_| {}),
        make(OpKind::VCarve, "Flat bottom, cleared by an end mill", vee(), 6.0, [eight(), vec![neck()]].concat(), |o| {
            (o.flat_depth, o.clearance_tool) = (1.5, Some(tool(ToolKind::EndMill, 6.0)))
        }),
        make(OpKind::VCarve, "Flat bottom, cleared by the bit", vee(), 6.0, [eight(), vec![neck()]].concat(), |o| o.flat_depth = 1.0),
        make(OpKind::VCarve, "Flat bottom in passes", vee(), 6.0, vec![s.star()], |o| {
            (o.flat_depth, o.start_depth, o.allowance, o.tool.clear_step) = (5.0, 1.0, 0.2, 2.0)
        }),
        make(OpKind::VCarve, "As deep as the material", vee(), 6.0, vec![s.outline()], |o| o.start_depth = 8.0),
        make(OpKind::VCarve, "Ball nose", tool(ToolKind::BallNose, 6.0), 6.0, vec![s.slot(), s.star()], |_| {}),
        make(OpKind::VCarve, "Ball nose, flat bottom", tool(ToolKind::BallNose, 3.0), 6.0, vec![s.five_sides(), neck()], |o| {
            o.flat_depth = 0.8
        }),
        make(OpKind::VCarve, "Between holes", vee(), 6.0, eight(), |_| {}),
        make(OpKind::VCarve, "Round holes", vee(), 6.0, vec![round([30.0, 40.0], 3.0), round([60.0, 40.0], 2.0)], |_| {}),
        make(OpKind::Prism, "Prism, held to a depth", vee(), 2.0, vec![s.star()], |o| o.start_depth = 0.5),
    ];
    own_job("flats", ops)
}

/// The 3D model cut region by region, inside limits, and after larger tools.
pub(crate) fn surfaces() -> Job {
    let s = Shapes(0.5);
    let size = JobSize::new(60.0, 40.0, 10.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let ball = || tool(ToolKind::BallNose, 3.0);
    let ops = vec![
        make(OpKind::Rough3D, "Each region to the bottom, the limits first", mill(), 2.0, Vec::new(), |o| {
            (o.depth_first, o.boundary, o.profile_pass) = (true, Boundary::Material, ProfilePass::First);
            (o.tool.pass_depth, o.allowance, o.stepover) = (2.5, 0.3, 2.0);
        }),
        make(OpKind::Rough3D, "Each region to the bottom, inside a shape", mill(), 2.0, vec![s.outline()], |o| {
            (o.depth_first, o.boundary, o.boundary_offset, o.profile_pass) = (true, Boundary::Selected, 1.0, ProfilePass::None);
            (o.tool.pass_depth, o.raster_angle, o.stepover) = (2.5, 30.0, 2.0);
        }),
        make(OpKind::Rough3D, "Roughing after a larger tool", tool(ToolKind::EndMill, 2.0), 2.0, Vec::new(), |o| {
            (o.boundary, o.rest_only, o.clearance_tool) = (Boundary::Material, true, Some(tool(ToolKind::EndMill, 6.0)));
            o.depth_first = true;
        }),
        make(OpKind::Finish3D, "Finishing in rings", ball(), 2.0, Vec::new(), |o| {
            (o.boundary, o.stepover, o.climb) = (Boundary::Material, 2.0, false)
        }),
        make(OpKind::Finish3D, "Finishing in rings, round a shape and its hole", ball(), 2.0, vec![s.outline(), s.star()], |o| {
            (o.boundary, o.boundary_offset, o.stepover) = (Boundary::Selected, 1.0, 1.2)
        }),
        make(OpKind::Finish3D, "Finishing in rows across", ball(), 2.0, vec![s.outline()], |o| {
            (o.raster, o.raster_along_x, o.stepover, o.boundary_offset) = (true, false, 1.5, -1.0)
        }),
        make(OpKind::Finish3D, "Finishing after a larger tool", ball(), 2.0, Vec::new(), |o| {
            (o.boundary, o.rest_only, o.stepover, o.clearance_tool) = (Boundary::Material, true, 0.8, Some(tool(ToolKind::BallNose, 6.0)))
        }),
        make(OpKind::Engrave, "Line following the model", ball(), 0.5, vec![s.wave(), s.straight()], |o| {
            (o.side, o.project) = (Side::On, true)
        }),
        make(OpKind::Drill, "Holes following the model", tool(ToolKind::Drill, 6.0), 2.0, s.spots(), |o| o.project = true),
    ];
    let model = hills(&size, 2_000, [[20.0, 18.0, 10.0, 6.0], [38.0, 22.0, 9.0, 4.0]]);
    Job { size, model: Some(model), machine: MACHINE.with_gap_below(Some(3.0)), ..own_job("surfaces", ops) }
}

/// Many shapes, cut in every order that can be asked for.
pub(crate) fn orders() -> Job {
    let mill = || tool(ToolKind::EndMill, 2.0);
    let none = OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    // Holes of two sizes strewn over the sheet.
    let holes = || -> Vec<Path> {
        (0..60)
            .map(|k| (k, k as f64))
            .map(|(k, a)| ([60.0 + 50.0 * (2.4 * a).sin(), 40.0 + 32.0 * (1.7 * a * a).cos()], if k % 3 == 0 { 1.0 } else { 1.4 }))
            .map(|(c, r)| Path::closed(circle(c, r)))
            .collect()
    };
    // Frames, each with a hole in it and one of them with a frame in it.
    let nested = || -> Vec<Path> {
        let mut all = Vec::new();
        for c in [[25.0, 25.0], [75.0, 25.0], [25.0, 60.0], [75.0, 60.0]] {
            all.push(Path::closed(rect(c, 30.0, 24.0, 0.0)));
            all.push(Path::closed(rect(c, 16.0, 12.0, 2.0)));
            all.push(Path::closed(circle([c[0] + 2.0, c[1]], 2.5)));
        }
        all
    };
    let drilled = |name: &str, choices: OrderChoices| {
        make(OpKind::Drill, name, tool(ToolKind::Drill, 6.0), 2.0, holes(), move |o| o.order_choices = Some(choices))
    };
    let listed = |name: &str, order: Order| {
        make(OpKind::Drill, name, tool(ToolKind::Drill, 6.0), 2.0, holes(), move |o| (o.order, o.order_choices) = (order, None))
    };
    let framed =
        |name: &str, choices: OrderChoices| make(OpKind::Profile, name, mill(), 1.0, nested(), move |o| o.order_choices = Some(choices));
    let ops = vec![
        drilled("Holes, nothing ticked", none),
        drilled("Holes, left to right", OrderChoices { left_to_right: true, ..none }),
        drilled("Holes, bottom to top", OrderChoices { bottom_to_top: true, ..none }),
        drilled("Holes, grid", OrderChoices { grid: true, ..none }),
        drilled("Holes, shortest", OrderChoices { shortest: true, ..none }),
        drilled("Holes, as picked", OrderChoices { selection: true, ..none }),
        drilled(
            "Holes, the best of all",
            OrderChoices { selection: true, left_to_right: true, bottom_to_top: true, grid: true, shortest: true },
        ),
        listed("Holes, nearest", Order::Nearest),
        listed("Holes, from the left", Order::LeftToRight),
        listed("Holes, as drawn", Order::AsDrawn),
        framed("Frames, shortest", OrderChoices { shortest: true, ..none }),
        framed("Frames, grid", OrderChoices { grid: true, ..none }),
        framed("Frames, as picked", OrderChoices { selection: true, ..none }),
        make(
            OpKind::Profile,
            "Lines, nearest",
            mill(),
            1.0,
            (0..18)
                .map(|k| [12.0 + (k as f64 * 37.0) % 97.0, 12.0 + (k as f64 * 23.0) % 51.0])
                .map(|[x, y]| Path::open(vec![[x, y], [x + 8.0 - y / 5.0, y + 6.0]]))
                .collect(),
            |o| (o.side, o.order_choices, o.open_either_way) = (Side::On, None, true),
        ),
        make(OpKind::Pocket, "Pockets, shortest", mill(), 1.0, nested(), |o| {
            o.order_choices = Some(OrderChoices { shortest: true, ..none })
        }),
    ];
    own_job("orders", ops)
}

/// Cuts along lines and round edges asked for in the less usual ways.
pub(crate) fn lines() -> Job {
    let s = Shapes(1.0);
    let vee = || tool(ToolKind::VBit, 12.0);
    let ball = || tool(ToolKind::BallNose, 6.0);
    let profile = || Path::open(vec![[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]]);
    let ops = vec![
        make(OpKind::Engrave, "Engraved, filled with rings", tool(ToolKind::Engraving, 0.5), 0.3, vec![s.five_sides()], |o| {
            (o.fill, o.stepover) = (true, 1.5)
        }),
        make(OpKind::Flute, "Flutes round, ramp at the end only", ball(), 8.0, vec![s.hole(), s.straight()], |o| {
            (o.flute_ends, o.flute_ramp, o.start_depth) = (FluteEnds::End, 40.0, 1.0)
        }),
        make(OpKind::Chamfer, "Chamfer, the way it is drawn", vee(), 3.0, vec![s.outline(), s.wave()], |o| {
            (o.chamfer_width, o.chamfer_direction) = (2.0, false)
        }),
        make(
            OpKind::Thread,
            "Thread of a given depth",
            tool(ToolKind::EndMill, 2.0),
            6.0,
            vec![Path::closed(circle([40.0, 40.0], 5.0))],
            |o| (o.thread_pitch, o.thread_depth, o.thread_passes) = (1.5, 0.7, 3),
        ),
        make(OpKind::Texture, "Texture all over", ball(), 1.5, Vec::new(), |o| {
            (o.tex_cut, o.tex_length, o.stepover, o.raster_angle) = ([0.8, 1.5], [10.0, 20.0], 6.0, 30.0)
        }),
        make(OpKind::Moulding, "Moulding round a closed rail", tool(ToolKind::BallNose, 3.0), 4.0, vec![s.five_sides(), profile()], |o| {
            (o.stepover, o.moulding_auto, o.gap) = (2.0, false, 0.5)
        }),
    ];
    own_job("lines", ops)
}

/// Toolpaths merged in the remaining ways: part by part in the toolpaths' own order, and by the
/// shortest way, whole parts or cut by cut.
pub(crate) fn parts() -> Job {
    let s = Shapes(1.0);
    let mill = || tool(ToolKind::EndMill, 3.0);
    let made: Vec<Vec<Move>> = [
        make(OpKind::Drill, "Holes", mill(), 5.0, s.spots(), |o| (o.peck, o.retract_gap) = (true, 1.0)),
        make(OpKind::Profile, "Inside", mill(), 6.0, vec![s.hole(), s.slot()], |o| o.side = Side::Inside),
        make(OpKind::Pocket, "Pocket", mill(), 3.0, vec![s.blob()], |_| {}),
        make(OpKind::Profile, "Outside", mill(), 12.0, vec![s.outline()], |_| {}),
        make(OpKind::Profile, "Lines", mill(), 2.0, vec![s.wave()], |o| o.side = Side::On),
    ]
    .iter()
    .map(|op| generate(op, MACHINE, &SMALL, None).expect("a part to merge"))
    .collect();
    let lists: Vec<&[Move]> = made.iter().map(|m| m.as_slice()).collect();
    let none = OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    let merged = |choices: OrderChoices, by_part: bool| toolpath::merged_moves(&lists, choices, by_part, MACHINE, true);
    let given = vec![
        (0, toolpath::merged_moves(&[lists[0], lists[1], lists[4], lists[2]], none, true, MACHINE, true), None),
        (1, merged(OrderChoices { shortest: true, ..none }, false), None),
        (2, merged(OrderChoices { shortest: true, ..none }, true), None),
    ];
    let ops = ["Merged, parts in their own order", "Merged, shortest", "Merged, one part by the shortest way"]
        .map(|name| make(OpKind::Profile, name, mill(), 12.0, Vec::new(), |_| {}))
        .into();
    Job { given, ..own_job("parts", ops) }
}
