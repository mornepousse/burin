//! A click on a corner rounded before: it comes back as it was, or is rounded another way.

use crate::geom::{FilletKind, P};
use crate::i18n::tr;
use crate::ui::app::*;

impl App {
    /// Puts back the corner of mark `m` as it was. Its corner point, or None when it can't be found.
    fn unfillet_inner(&mut self, m: usize) -> Option<P> {
        self.work.doc.fillets.get(m)?.place_in(&self.work.doc.vectors)?;
        self.work.checkpoint();
        self.work.doc.fillets.put_corner_back(&mut self.work.doc.vectors, m)
    }

    /// A click on a corner rounded before: with the same kind and radius set, the corner comes back
    /// as it was; with another, it's rounded again that way. False when no rounded corner is there.
    pub(crate) fn refillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let Some(m) = self.work.doc.fillets.at(&self.work.doc.vectors, self.work.doc.sight(), at, reach) else { return false };
        let mark = self.work.doc.fillets[m].clone();
        let same = mark.kind == kind && (mark.radius - radius).abs() < crate::geom::SAME;
        // The point of the corner it was, nearest the click, to round again.
        let corner = self.work.doc.fillets.preview(&self.work.doc.vectors, m, at).map(|p| p.0);
        let back = self.keep_rules(|a| a.unfillet_inner(m));
        if back.is_none() {
            return false;
        }
        if same {
            self.work.notices.status = tr("Corner put back as it was.").into();
        } else if let Some(c) = corner {
            if self.fillet_at(c, reach, radius, kind) {
                self.work.notices.status = tr("Fillet changed.").into();
            }
        }
        true
    }
}
