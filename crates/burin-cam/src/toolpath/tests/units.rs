//! Tests of units: tools and settings from one unit to the other, and a tool's name from its pattern.

use super::*;
use burin_geometry::geom::rect;
use serde_json::Value;

/// The fields of a toolpath's settings that are lengths or places on the job, and nothing else.
const LENGTHS: [&str; 26] = [
    "passes",
    "ramp_angle_limit",
    "lead_radius",
    "overcut",
    "chamfer_width",
    "start_depth",
    "cut_depth",
    "allowance",
    "last_allowance",
    "tab_length",
    "tab_thickness",
    "thread_pitch",
    "thread_depth",
    "tab_spots",
    "ramp_distance",
    "lead_distance",
    "flat_depth",
    "last_thickness",
    "raster_allowance",
    "stepover",
    "retract_gap",
    "boundary_offset",
    "tex_cut",
    "tex_length",
    "gap",
    "paths",
];

/// Settings with something in every field: no length at zero, no list empty, nothing left out
/// of the saved form.
fn op_with_every_field_set() -> Op {
    let mm = |label: &str| tool(label).in_units(true);
    let mut cutter = mm("End Mill (0.25 inch)");
    (cutter.flute_length, cutter.clear_step) = (22.0, 0.8);
    cutter.for_materials = vec![crate::rates::MaterialRates {
        material: "oak".into(),
        machine: String::new(),
        feed: 900.0,
        plunge: 300.0,
        rpm: 16000.0,
        pass_depth: 2.5,
        stepover: 0.4,
    }];
    let mut o = blank_op(
        OpKind::Thread,
        "t".into(),
        cutter,
        7.0,
        vec![Path::closed(rect([10.0, 20.0], 30.0, 40.0, 0.0)), Path::open(vec![[1.5, 2.5], [3.5, 4.5]])],
    );
    o.passes = vec![1.25, 2.5, 7.0];
    (o.ramp_angle, o.ramp_angle_limit, o.lead_angle, o.lead_radius, o.lead_sweep, o.overcut) = (17.0, 31.0, 45.0, 3.25, 60.0, 0.75);
    (o.flute_ramp, o.chamfer_width, o.start_depth, o.allowance, o.last_allowance) = (30.0, 1.75, 0.5, 0.2, 0.1);
    (o.tab_length, o.tab_thickness, o.thread_pitch, o.thread_depth) = (6.0, 1.5, 1.5, 0.92);
    o.tab_spots = vec![[10.0, 35.0], [25.0, 20.0]];
    o.tabs_by_hand = true;
    (o.ramp_distance, o.lead_distance, o.flat_depth, o.raster_angle, o.last_thickness, o.raster_allowance) =
        (12.0, 4.0, 3.0, 33.0, 0.4, 0.3);
    (o.stepover, o.retract_gap, o.dwell, o.boundary_offset, o.gap) = (2.2, 1.1, 0.5, 0.6, 0.05);
    (o.tex_cut, o.tex_length, o.tex_variation) = ([2.0, 4.0], [5.0, 10.0], 0.45);
    o.clearance_tool = Some(mm("End Mill (0.5 inch)"));
    o.more_clearance = vec![mm("End Mill (0.125 inch)"), tool("End Mill (0.25 inch)")];
    o.order_choices = Some(OrderChoices::default());
    o.selector = Some(VectorFilter { diameter: 8.0, tolerance: 0.1, layers: vec![2], ..VectorFilter::default() });
    o.photo = Some(crate::photo::PhotoSource {
        file: "p".into(),
        at: [12.0, 24.0],
        size: [96.0, 72.0],
        angle: 15.0,
        contrast: 1.3,
        detail: 0.7,
        ..crate::photo::PhotoSource::default()
    });
    o.source = vec![3, 4];
    o.notes = "n".into();
    o.formulas.cut_depth = "{thick}/2".into();
    (o.open_either_way, o.moulding_auto, o.merged, o.imported, o.even_rings) = (true, true, true, true, true);
    o
}

/// The saved form of some settings, field by field.
fn fields(o: &Op) -> serde_json::Map<String, Value> {
    match serde_json::to_value(o).unwrap() {
        Value::Object(m) => m,
        _ => panic!("settings are saved as named fields"),
    }
}

/// `v` with every number in it multiplied by `k`.
fn every_number_times(v: &Value, k: f64) -> Value {
    match v {
        Value::Number(n) => Value::from(n.as_f64().unwrap() * k),
        Value::Array(a) => Value::Array(a.iter().map(|x| every_number_times(x, k)).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(name, x)| (name.clone(), every_number_times(x, k))).collect()),
        other => other.clone(),
    }
}

fn close(a: &Value, b: &Value, at: &str) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            assert!((x - y).abs() <= 1e-9 * x.abs().max(1.0), "{at}: {x} became {y}");
        }
        (Value::Array(x), Value::Array(y)) => {
            assert_eq!(x.len(), y.len(), "{at}");
            x.iter().zip(y).for_each(|(x, y)| close(x, y, at));
        }
        (Value::Object(x), Value::Object(y)) => {
            assert_eq!(x.len(), y.len(), "{at}");
            x.iter().for_each(|(name, v)| close(v, &y[name], &format!("{at}.{name}")));
        }
        _ => assert_eq!(a, b, "{at}"),
    }
}

/// A tool's name made from its pattern, with its own fields and variables.
#[test]
fn a_tool_is_named_from_its_pattern() {
    let mut t = tool("End Mill (0.25 inch)");
    assert_eq!(t.name_from_pattern(), None, "no pattern: the name typed");
    t.name_format = "{kind} {dia} {unit} {maker} {coating} {other}".into();
    t.name_values = "maker = Acme\ncoating=TiN\nnot a line".into();
    assert_eq!(t.name_from_pattern().unwrap(), "End Mill 0.25 inch Acme TiN {other}");
}

#[test]
fn tools_convert_between_units() {
    let inch = tool("End Mill (0.25 inch)");
    let mm = inch.in_units(true);
    assert!((mm.dia - 6.35).abs() < 1e-9 && mm.metric);
    assert_eq!(mm.label(), "End Mill (6.35 mm)");
    assert!((mm.in_units(false).dia - 0.25).abs() < 1e-9);
}

/// Reads G-code back the way a machine would, returning points along the path it follows.
/// A tool says which unit its own numbers are in. One kept in inches in a millimetre job (an old
/// or hand-edited file) has its rates put in millimetres before they are written: as they stand
/// they would be 25.4 times too slow, and a millimetre tool in an inch job 25.4 times too fast.
#[test]
fn a_tool_in_another_unit_than_the_job_is_written_in_the_jobs() {
    let inch = tool("End Mill (0.25 inch)");
    assert!(!inch.metric && inch.feed > inch.plunge);
    let moves = [
        Move { p: [0.0, 0.0, 5.0], rapid: true, join: false },
        Move { p: [0.0, 0.0, -1.0], rapid: false, join: false },
        Move { p: [10.0, 0.0, -1.0], rapid: false, join: false },
    ];
    let written = |tool: &Tool, job_metric: bool, inches: bool, scale: f64| {
        gcode(
            &[PostPath { name: "p", tool, moves: &moves, dwell: 0.0, steps: None, notes: "", slow: None }],
            &PostSettings {
                inches,
                job_metric,
                origin: [0.0, 0.0],
                z_shift: 0.0,
                scale,
                arcs: None,
                blend: None,
                home: M.home(),
                spin_up: 0.0,
            },
        )
    };
    // The rates a file states, in the order it states them: the plunge, then the cut.
    let rates = |text: &str| -> Vec<f64> { text.split_whitespace().filter_map(|w| w.strip_prefix('F')?.parse().ok()).collect() };
    let close = |got: Vec<f64>, plunge: f64, feed: f64| got.len() == 2 && (got[0] - plunge).abs() < 0.06 && (got[1] - feed).abs() < 0.06;
    // An inch tool in a millimetre job, written in millimetres: 25.4 times its own numbers.
    let mm = written(&inch, true, false, 1.0);
    assert!(close(rates(&mm), inch.plunge * 25.4, inch.feed * 25.4), "{mm}");
    // Byte for byte the file of the same tool converted beforehand.
    assert_eq!(mm, written(&inch.in_units(true), true, false, 1.0));
    // The same job written in inches: the tool's own numbers again.
    let back = written(&inch, true, true, 1.0 / 25.4);
    assert!(close(rates(&back), inch.plunge, inch.feed), "{back}");
    // A millimetre tool in an inch job.
    let metric = default_tools().into_iter().find(|t| t.metric && t.kind == ToolKind::EndMill).unwrap();
    let inch_job = written(&metric, false, true, 1.0);
    assert!(close(rates(&inch_job), metric.plunge / 25.4, metric.feed / 25.4), "{inch_job}");
    // A tool in the job's own unit is written as it is.
    assert!(close(rates(&written(&inch, false, true, 1.0)), inch.plunge, inch.feed));
    assert!(close(rates(&written(&metric, true, false, 1.0)), metric.plunge, metric.feed));
}

#[test]
fn settings_change_unit_length_by_length() {
    let before = op_with_every_field_set();
    let k = 1.0 / 25.4;
    let mut after = before.clone();
    after.change_units(k, false);
    let (was, is) = (fields(&before), fields(&after));
    // A field kept out of the saved form when empty would escape the checks below.
    assert_eq!(was.len(), 93, "set every field in `op_with_every_field_set`, and say here whether a new one is a length");
    assert_eq!(is.len(), was.len());
    for (name, old) in &was {
        let new = &is[name];
        let expected = match name.as_str() {
            // Exactly the old number times k: nothing more is done to a length.
            n if LENGTHS.contains(&n) => {
                assert_ne!(every_number_times(old, 2.0), *old, "{name} holds no length to check");
                every_number_times(old, k)
            }
            // Tools turn into the job's unit by their own rule, whichever unit they were in.
            "tool" => serde_json::to_value(before.tool.in_units(false)).unwrap(),
            "clearance_tool" => serde_json::to_value(before.clearance_tool.as_ref().map(|t| t.in_units(false))).unwrap(),
            "more_clearance" => serde_json::to_value(before.more_clearance.iter().map(|t| t.in_units(false)).collect::<Vec<_>>()).unwrap(),
            "selector" => {
                let mut f = before.selector.clone().unwrap();
                (f.diameter, f.tolerance) = (f.diameter * k, f.tolerance * k);
                serde_json::to_value(f).unwrap()
            }
            "photo" => {
                let mut p = before.photo.clone().unwrap();
                (p.at, p.size) = ([p.at[0] * k, p.at[1] * k], [p.size[0] * k, p.size[1] * k]);
                serde_json::to_value(p).unwrap()
            }
            // Angles, shares, seconds, counts, choices, names and typed sums stay.
            _ => old.clone(),
        };
        assert_eq!(*new, expected, "{name}");
    }
    assert!(!after.tool.metric && !after.more_clearance[1].metric);
    assert_eq!(after.more_clearance[1], before.more_clearance[1], "a tool already in the new unit is left alone");
    assert!((after.thread_pitch - 1.5 / 25.4).abs() < 1e-12 && (after.tab_spots[1][0] - 25.0 / 25.4).abs() < 1e-12);
}

#[test]
fn settings_come_back_from_the_other_unit() {
    let mut start = op_with_every_field_set();
    // Tools in the job's unit, as they are in a job: one in another unit would rightly stay converted.
    start.more_clearance[1] = start.more_clearance[1].in_units(true);
    let mut back = start.clone();
    back.change_units(1.0 / 25.4, false);
    assert!((back.cut_depth - 7.0 / 25.4).abs() < 1e-12);
    back.change_units(25.4, true);
    close(&serde_json::to_value(&start).unwrap(), &serde_json::to_value(&back).unwrap(), "op");
}
