//! Dimensions: the one that suits what was clicked, and those typed as sums.

use super::{refresh_references, solve, DimMode, Kind, Pins};
use crate::{Doc, Elem, Prim, Vector};
use burin_base::formula::{evaluate, Context};
use burin_geometry::geom;

/// The dimension that suits what was clicked: its kind, and what it is between.
pub fn dimension_for(picks: &[Elem], mode: DimMode) -> Option<(Kind, Vec<Elem>)> {
    let centre = |e: Elem| if let Elem::Round { v } = e { Elem::Centre { v } } else { e };
    let linear = match mode {
        DimMode::Smart => Kind::Distance,
        DimMode::Horizontal => Kind::DistanceX,
        DimMode::Vertical => Kind::DistanceY,
    };
    let is_line = |e: Elem| matches!(e, Elem::Seg { .. });
    Some(match picks {
        [e] if is_line(*e) => (linear, vec![*e]),
        // Up or across: between two lines, or a line and a point, too (a line by its middle).
        [a, b] if mode != DimMode::Smart => (linear, vec![centre(*a), centre(*b)]),
        [e @ Elem::Round { .. }] => (Kind::Diameter, vec![*e]),
        [a, b] if is_line(*a) && is_line(*b) => (Kind::Angle, vec![*a, *b]),
        [a, b] if is_line(*a) => (Kind::LineDistance, vec![centre(*b), *a]),
        [a, b] if is_line(*b) => (Kind::LineDistance, vec![centre(*a), *b]),
        [a, b] => (linear, vec![centre(*a), centre(*b)]),
        _ => return None,
    })
}

/// The shapes that the first size given to dimension `i` would scale as a whole, as CAD programs
/// do, instead of stretching the one line: the drawing it belongs to (its shapes tied by rules,
/// and the pieces they are in), when nothing in it has a size or a fixed place yet and all of it
/// is free or imported shapes. A rectangle or circle drawn to size keeps its own way. None when
/// the dimension isn't such a first size.
pub fn first_dimension_scales(doc: &Doc, i: usize) -> Option<Vec<u64>> {
    let rule = doc.constraints.get(i)?;
    let length =
        matches!(rule.kind, Kind::Distance | Kind::DistanceX | Kind::DistanceY | Kind::LineDistance | Kind::Diameter | Kind::Radius);
    if !length || rule.driven {
        return None;
    }
    let mut group: Vec<u64> = rule.items.iter().map(|e| e.vector()).collect();
    loop {
        group.sort_unstable();
        group.dedup();
        let before = group.len();
        group = doc.vectors.with_their_pieces(&group);
        let tied: Vec<u64> = doc
            .constraints
            .iter()
            .filter(|c| c.items.iter().any(|e| group.contains(&e.vector())))
            .flat_map(|c| c.items.iter().map(|e| e.vector()))
            .collect();
        group.extend(tied);
        group.sort_unstable();
        group.dedup();
        if group.len() == before {
            break;
        }
    }
    let sized = doc.constraints.iter().enumerate().any(|(j, c)| {
        j != i
            && c.items.iter().any(|e| group.contains(&e.vector()))
            && (c.kind == Kind::Fixed || (c.kind.has_value() && c.kind != Kind::Angle && !c.driven))
    });
    let free = doc.vectors.iter().filter(|v| group.contains(&v.id())).all(|v| matches!(v.prim().kind(), Prim::Free));
    (!sized && free).then_some(group)
}

/// Gives dimension `i` the size `value` by scaling the shapes `group` as a whole, about what stays
/// put when a dimension changes: the last thing it measures (a line by its first end). The scale
/// used, or None when the dimension measures nothing yet.
pub fn scale_to_dimension(doc: &mut Doc, group: &[u64], i: usize, value: f64) -> Option<f64> {
    let rule = doc.constraints.get(i)?;
    let now = rule.measured(doc);
    let stays = match rule.items.last()? {
        line @ Elem::Seg { .. } => line.line_in(doc)?.0,
        e => e.point_in(doc)?,
    };
    if now <= geom::NIL || value <= 0.0 {
        return None;
    }
    let factor = value / now;
    let orig: Vec<Vector> = doc.vectors.iter().filter(|v| group.contains(&v.id())).cloned().collect();
    doc.vectors.stretch_from(&orig, stays, [factor, factor], 0.0);
    doc.constraints[i].value = value;
    refresh_references(doc);
    Some(factor)
}

/// Works out again the dimensions typed as sums, with `context`, and lets the drawing follow.
/// Nothing changes when a sum breaks or the rules can't all be met; it says why.
pub fn work_out_dimensions(doc: &mut Doc, context: &Context, pins: &Pins) -> Result<usize, String> {
    let mut trial = doc.clone();
    let mut changed = 0;
    // Angles typed as seen at their corner.
    let as_rule: Vec<(usize, f64)> = doc
        .constraints
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind == Kind::Angle)
        .filter_map(|(i, c)| c.angle_seen(doc).map(|s| (i, s.1)))
        .collect();
    for (i, c) in trial.constraints.iter_mut().enumerate().filter(|(_, c)| !c.formula.is_empty() && c.kind.has_value() && !c.driven) {
        let v = evaluate(&c.formula, context).map_err(|e| tf!("{} ({}): {}", c.kind.name(), c.formula, e.text()))?;
        let v = match as_rule.iter().find(|(k, _)| *k == i) {
            Some((_, sign)) => (sign * v).rem_euclid(180.0),
            None => v,
        };
        if (v - c.value).abs() > geom::NIL {
            c.value = v;
            changed += 1;
        }
    }
    if changed == 0 {
        return Ok(0);
    }
    if !solve(&mut trial, pins) && !solve(&mut trial, &Pins::default()) {
        return Err(burin_base::i18n::tr("With these values the drawing's rules can't all be met.").into());
    }
    doc.vectors = trial.vectors;
    doc.constraints = trial.constraints;
    Ok(changed)
}
