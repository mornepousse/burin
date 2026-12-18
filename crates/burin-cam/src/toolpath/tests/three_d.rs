//! Tests of 3D toolpaths: roughing and finishing a model, photo carving, mouldings.

use super::*;
use burin_geometry::geom::{circle, rect};

/// A dome on a flat ground, its top at the top of the material.
fn dome() -> Grid {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            model.data[iy * model.nx + ix] = (0.4 * (1.0 - ((x - 5.0).hypot(y - 5.0) / 3.0).powi(2)).max(0.0)) as f32;
        }
    }
    model
}

#[test]
fn three_d_finish_follows_the_model() {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell - 5.0, iy as f64 * model.cell - 5.0);
            model.data[iy * model.nx + ix] = (0.4 - (x * x + y * y) * 0.05).max(0.0) as f32;
        }
    }
    let mut o = op(OpKind::Finish3D, vec![]);
    o.tool = tool("Ball Nose (0.125 inch)");
    let cut = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(cut.iter().all(|p| p[2] <= 1e-6));
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.4).abs() < 0.03, "{lowest}");
    let mut rough = op(OpKind::Rough3D, vec![]);
    rough.allowance = 0.02;
    assert!(!cuts(&generate(&rough, M, &J, Some(&model)).unwrap()).is_empty());
    assert!(generate(&rough, M, &SHEET, None).is_err());
}

/// 3D finishing after a larger tool, as the person asked: the smaller ball nose only works
/// where the larger one couldn't reach, here a narrow groove across a flat model.
#[test]
fn three_d_rest_finishing_works_only_where_the_larger_tool_couldnt_reach() {
    let mut model = Grid::new(10.0, 10.0, 40_000, 0.3);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let y = iy as f64 * model.cell;
            if (y - 5.0).abs() < 0.06 {
                model.data[iy * model.nx + ix] = 0.1;
            }
        }
    }
    let mut o = op(OpKind::Finish3D, vec![]);
    o.raster = true;
    o.tool = tool("Ball Nose (0.125 inch)");
    o.tool.dia = 0.0625;
    o.stepover = 0.02;
    let whole = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    let mut big = o.tool.clone();
    big.dia = 0.5;
    o.clearance_tool = Some(big);
    o.rest_only = true;
    let rest = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(!rest.is_empty(), "something is left in the groove");
    assert!(rest.len() * 5 < whole.len(), "far less than the whole: {} of {}", rest.len(), whole.len());
    // Only along the groove, its half width and the tool's radius around it, and a cell or two.
    let reach = 0.06 + 0.0625 / 2.0 + 2.0 * model.cell;
    assert!(
        rest.iter().all(|p| (p[1] - 5.0).abs() <= reach + 1e-9),
        "{:?}",
        rest.iter().map(|p| p[1]).fold(0.0, |m: f64, y| m.max((y - 5.0).abs()))
    );
    // And down to its bottom, 0.2 below the flat, where the larger ball reaches 0.007 at most.
    let lowest = rest.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.2).abs() < 0.01, "{lowest}");
}

/// Roughing after a larger tool: a dish the larger one clears and a slot it doesn't fit in; the
/// smaller one roughs the slot down its levels and leaves the dish, but for the corner round its foot.
#[test]
fn three_d_roughing_after_a_larger_tool_keeps_to_what_it_left() {
    let mut model = Grid::new(10.0, 10.0, 40_000, 0.5);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            let dish = (x - 3.0).abs() < 2.0 && (y - 5.0).abs() < 2.0;
            let slot = (x - 8.0).abs() < 0.3 && (y - 5.0).abs() < 2.0;
            if dish || slot {
                model.data[iy * model.nx + ix] = 0.1;
            }
        }
    }
    for (z_level, depth_first) in [(true, false), (true, true), (false, false)] {
        let mut o = op(OpKind::Rough3D, vec![]);
        (o.z_level, o.depth_first, o.boundary, o.allowance) = (z_level, depth_first, Boundary::Material, 0.0);
        o.tool = tool("End Mill (0.25 inch)");
        o.tool.pass_depth = 0.1;
        let whole = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
        let mut big = o.tool.clone();
        big.dia = 1.0;
        o.clearance_tool = Some(big);
        o.rest_only = true;
        let rest = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
        let low = |p: &[f64; 3]| p[2] < -0.05;
        let in_dish = |p: &&[f64; 3]| low(p) && (p[0] - 3.0).abs() < 1.2 && (p[1] - 5.0).abs() < 1.2;
        assert!(whole.iter().filter(in_dish).count() > 20);
        assert_eq!(rest.iter().filter(in_dish).count(), 0, "the dish is done: {z_level} {depth_first}");
        let in_slot = |p: &&[f64; 3]| low(p) && (p[0] - 8.0).abs() < 0.4;
        assert!(rest.iter().filter(in_slot).count() > 10, "the slot isn't: {z_level} {depth_first}");
        let deepest = rest.iter().map(|p| p[2]).fold(0.0, f64::min);
        assert!((deepest + 0.4).abs() < 0.01, "{deepest}");
    }
}

/// Two dishes apart in a flat model: roughed depth first, each is cut to the bottom before
/// the tool goes to the other, so it crosses between them once instead of at every level.
/// The same material comes off either way.
#[test]
fn three_d_roughing_depth_first_finishes_one_area_before_the_next() {
    let mut model = Grid::new(10.0, 10.0, 20_000, 0.5);
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell, iy as f64 * model.cell);
            for c in [[2.5, 5.0], [7.5, 5.0]] {
                let r2 = (x - c[0]).powi(2) + (y - c[1]).powi(2);
                if r2 < 1.5 * 1.5 {
                    model.data[iy * model.nx + ix] = (0.5 - (1.5 * 1.5 - r2) * 0.2).max(0.0) as f32;
                }
            }
        }
    }
    let mut o = op(OpKind::Rough3D, vec![]);
    (o.z_level, o.boundary, o.allowance) = (true, Boundary::Material, 0.0);
    o.tool = tool("End Mill (0.25 inch)");
    o.tool.pass_depth = 0.1;
    let side = |p: &[f64; 3]| p[0] > 5.0;
    let crossings = |moves: &[Move]| {
        let cut: Vec<&Move> = moves.iter().filter(|m| !m.rapid && m.p[2] < 0.0).collect();
        cut.windows(2).filter(|w| side(&w[0].p) != side(&w[1].p)).count()
    };
    let level_by_level = generate(&o, M, &J, Some(&model)).unwrap();
    o.depth_first = true;
    let first = generate(&o, M, &J, Some(&model)).unwrap();
    assert!(crossings(&first) <= 1, "depth first crosses once: {}", crossings(&first));
    assert!(crossings(&level_by_level) > crossings(&first), "{}", crossings(&level_by_level));
    let lowest = |m: &[Move]| m.iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(&first) - lowest(&level_by_level)).abs() < 1e-9, "both down to the bottom");
}

#[test]
fn moulding_follows_the_cross_section_along_the_rail() {
    let rail = Path::open(vec![[1.0, 5.0], [9.0, 5.0]]);
    let profile = Path::open(vec![[0.0, 0.0], [0.5, 0.25], [1.0, 0.0]]);
    let mut o = op(OpKind::Moulding, vec![rail, profile]);
    o.tool = tool("Ball Nose (0.125 inch)");
    o.stepover = 0.1;
    let cut = cuts(&generate(&o, M, &SHEET, None).unwrap());
    let lowest = cut.iter().map(|p| p[2]).fold(0.0, f64::min);
    assert!((lowest + 0.25).abs() < 0.03, "edges are lowest: {lowest}");
    let middle = cut.iter().filter(|p| (p[1] - 5.0).abs() < 0.06).map(|p| p[2]).fold(-9.0, f64::max);
    assert!(middle > -0.03, "the crown is at the top: {middle}");
    let alone = op(OpKind::Moulding, vec![Path::open(vec![[1.0, 5.0], [9.0, 5.0]])]);
    assert!(generate(&alone, M, &SHEET, None).unwrap_err().contains("rail"));
}

#[test]
fn model_boundary_limits_the_finish_pass() {
    let mut model = Grid::new(10.0, 10.0, 10_000, 0.0);
    let shape = vec![Path::closed(circle([5.0, 5.0], 2.0))];
    for iy in 0..model.ny {
        for ix in 0..model.nx {
            let (x, y) = (ix as f64 * model.cell - 5.0, iy as f64 * model.cell - 5.0);
            model.data[iy * model.nx + ix] = (0.2 - (x * x + y * y) * 0.05).max(0.0) as f32;
        }
    }
    let mut o = op(OpKind::Finish3D, shape);
    o.tool = tool("Ball Nose (0.125 inch)");
    o.raster = true;
    let cut = cuts(&generate(&o, M, &J, Some(&model)).unwrap());
    assert!(!cut.is_empty());
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.05), "stays on the model");
}

#[test]
fn gap_below_seats_the_model_on_the_bottom() {
    let m = M.with_gap_below(Some(0.1));
    assert!((m.model_top(0.5, 0.2) - 0.4).abs() < 1e-9);
    let above = M.with_gap_above(0.05);
    assert!((above.model_top(0.5, 0.2) - 0.25).abs() < 1e-9);
}

#[test]
fn a_moulding_finds_its_profile_whatever_order_the_shapes_were_picked_in() {
    let profile = Path::open(vec![[0.0, 0.0], [0.3, 0.2], [0.6, 0.25]]);
    let rail = Path::closed(rect([5.0, 5.0], 6.0, 4.0, 0.0));
    let mut o = op(OpKind::Moulding, vec![profile.clone(), rail.clone()]);
    assert!(o.moulding_auto, "on for a new moulding");
    let (found, rails) = moulding_parts(&o).unwrap();
    assert_eq!(found.pts, profile.pts);
    assert_eq!(rails.len(), 1);
    // Off: the last picked is the profile, as in files from before.
    o.moulding_auto = false;
    assert_eq!(moulding_parts(&o).unwrap().0.pts, rail.pts);
    o.moulding_auto = true;
    // Picked the usual way round, the same moves either way.
    o.paths = vec![rail, profile];
    let auto = generate(&o, M, &SHEET, None).unwrap();
    o.moulding_auto = false;
    assert_eq!(generate(&o, M, &SHEET, None).unwrap(), auto);
    // The strip: the rail's two edges, half the profile's 0.6 width either side.
    let band = moulding_band(&o);
    assert_eq!(band.len(), 1);
    for (side, x) in band[0].iter().zip([2.0 + 0.3, 2.0 - 0.3]) {
        assert!(side.iter().any(|q| (q[0] - x).abs() < 1e-9), "{side:?}");
    }
}

/// 3D roughing with its outline first: the first cut goes once round the boundary, on the
/// model's surface there, before any row.
#[test]
fn three_d_roughing_can_go_round_its_boundary_first() {
    let model = dome();
    let mut o = op(OpKind::Rough3D, vec![Path::closed(circle([5.0, 5.0], 2.0))]);
    (o.z_level, o.boundary, o.allowance, o.profile_pass) = (false, Boundary::Model, 0.0, ProfilePass::First);
    let (moves, found) = made_and_checked(&o, M, &J, Some(&model));
    assert!(found.is_empty(), "{found:?}");
    let passes = runs(&moves);
    let from_middle = |p: &[f64; 3]| (p[0] - 5.0).hypot(p[1] - 5.0);
    assert!(passes[0].iter().all(|p| (from_middle(p) - 2.0).abs() < 0.05), "the first cut is the ring round the boundary");
    assert!(passes[1..].iter().flatten().any(|p| from_middle(p) < 0.5), "the rows come after it");
    o.profile_pass = ProfilePass::None;
    let without = runs(&generate(&o, M, &J, Some(&model)).unwrap());
    assert_eq!(without.len() + 1, passes.len(), "the ring is one more cut");
}

/// A photo carved from the 3D model seen from above: grooves no deeper than asked, inside the
/// chosen shape, each reached from above; and what it can't be carved with is said.
#[test]
fn a_photo_carving_keeps_to_its_depth_and_its_shape() {
    let model = dome();
    let mut vee = tool("End Mill (0.25 inch)");
    (vee.kind, vee.angle, vee.pass_depth) = (ToolKind::VBit, 90.0, 10.0);
    let mut o = blank_op(OpKind::Photo, "t".into(), vee, 0.05, vec![Path::closed(circle([5.0, 5.0], 2.5))]);
    o.photo = Some(crate::photo::PhotoSource { from_model: true, ..crate::photo::PhotoSource::default() });
    o.stepover = 0.1;
    let moves = generate(&o, M, &J, Some(&model)).unwrap();
    let limits = Limits { m: M, tool: &o.tool, deepest: 0.05, on_model: false };
    assert_eq!(faults(&moves, &limits), Vec::<String>::new());
    let cut = cuts(&moves);
    assert!(cut.len() > 100, "{}", cut.len());
    assert!(cut.iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.5 + 0.05), "inside the circle");
    assert!(deepest_move(&moves) > 0.02, "the dark places are carved: {}", deepest_move(&moves));
    // Pencil strokes from the same model hold to the same limits.
    o.photo.as_mut().unwrap().sketch = true;
    let sketch = generate(&o, M, &J, Some(&model)).unwrap();
    assert_eq!(faults(&sketch, &limits), Vec::<String>::new());
    assert!(cuts(&sketch).iter().all(|p| (p[0] - 5.0).hypot(p[1] - 5.0) <= 2.5 + 0.05));
    o.photo.as_mut().unwrap().sketch = false;
    // What it needs.
    assert!(generate(&o, M, &SHEET, None).unwrap_err().contains("3D shape"));
    let mut flat = o.clone();
    flat.tool.kind = ToolKind::EndMill;
    assert!(generate(&flat, M, &J, Some(&model)).unwrap_err().contains("V-bit"));
    let mut shallow = o.clone();
    shallow.start_depth = 0.05;
    assert!(generate(&shallow, M, &J, Some(&model)).unwrap_err().contains("deeper"));
    let mut none = o.clone();
    none.photo = None;
    assert!(generate(&none, M, &J, Some(&model)).unwrap_err().contains("picture"));
}
