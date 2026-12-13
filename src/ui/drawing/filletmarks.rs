//! A click on a rounded corner: it comes back sharp, or is rounded another way. A corner Burin
//! rounded comes back as it was; any other (from a file, or turned or resized since) is found by its shape.

use super::constraints::RulesState;
use super::edit::fillets::fillet_at;
use crate::geom::{FilletKind, P};
use crate::i18n::tr;
use crate::project::shapes::RoundedCornerOf;
use crate::ui::app::*;

/// A click on a corner rounded before: with the same kind and radius set, the corner comes back
/// as it was; with another, it's rounded again that way. False when no rounded corner is there.
pub(in crate::ui) fn refillet_at(work: &mut Work, rules: &mut RulesState, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
    let Some(m) = work.doc.fillets.at(&work.doc.vectors, work.doc.sight(), at, reach) else {
        return reround_at(work, rules, at, reach, radius, kind);
    };
    let mark = work.doc.fillets[m].clone();
    let same = mark.kind == kind && (mark.radius - radius).abs() < crate::geom::SAME;
    // The point of the corner it was, nearest the click, to round again.
    let corner = work.doc.fillets.preview(&work.doc.vectors, m, at).map(|p| p.0);
    let back = rules.keep(work, |work| unfillet(work, m));
    if back.is_none() {
        return false;
    }
    if same {
        work.notices.status = tr("Corner put back as it was.").into();
    } else if let Some(c) = corner {
        if fillet_at(work, rules, c, reach, radius, kind) {
            work.notices.status = tr("Fillet changed.").into();
        }
    }
    true
}

/// Puts back the corner of mark `m` as it was. Its corner point, or None when it can't be found.
fn unfillet(work: &mut Work, m: usize) -> Option<P> {
    work.doc.fillets.get(m)?.place_in(&work.doc.vectors)?;
    work.checkpoint();
    work.doc.fillets.put_corner_back(&mut work.doc.vectors, m)
}

/// A click on a rounded corner Burin has no note of: with the same radius set (and a plain
/// fillet), it is put back sharp; otherwise it is sharpened and rounded again that way. False when
/// no rounded corner is there.
fn reround_at(work: &mut Work, rules: &mut RulesState, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
    let Some(found) = RoundedCornerOf::under(&work.doc.vectors, work.doc.sight(), at, reach) else { return false };
    let same = kind == FilletKind::Normal && (found.radius() - radius).abs() <= (found.radius() * 0.01).max(crate::geom::SAME);
    let corner = rules.keep(work, |work| {
        work.checkpoint();
        Some(found.sharpen(&mut work.doc.vectors))
    });
    let Some(corner) = corner else { return false };
    if same {
        work.notices.status = tr("Corner put back sharp.").into();
    } else if fillet_at(work, rules, corner, reach, radius, kind) {
        work.notices.status = tr("Fillet changed.").into();
    }
    true
}
