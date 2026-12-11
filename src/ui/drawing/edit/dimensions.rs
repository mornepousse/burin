//! A measured dimension drawn as shapes: its lines, arrows and text on their own layer.

use crate::geom::{self, P};
use crate::ui::app::*;
use crate::ui::drawing::types::DimKind;

impl App {
    /// Draws a measured dimension with its arrows and text as shapes on a "Dimensions" layer.
    pub(crate) fn add_dimension(&mut self, a: P, b: P, kind: DimKind, f: &XformForm) {
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = match kind {
            DimKind::Length => d[0].hypot(d[1]),
            DimKind::Horizontal => d[0].abs(),
            DimKind::Vertical => d[1].abs(),
        };
        if len < geom::NEAR {
            return;
        }
        let dir = match kind {
            DimKind::Length => [d[0] / len, d[1] / len],
            DimKind::Horizontal => [d[0].signum(), 0.0],
            DimKind::Vertical => [0.0, d[1].signum()],
        };
        let span = crate::ui::drawing::dimhandle::Span { a, b, dir, off: f.distance, size: f.size };
        let mark = crate::ui::drawing::dimhandle::Mark {
            along: kind == DimKind::Length,
            decimals: f.decimals,
            text: f.text.clone(),
            place: [0.0; 2],
        };
        let paths = span.paths(&mark);
        self.checkpoint();
        // Under its English name in the projects made in English.
        let name = crate::i18n::tr("Dimensions");
        let layer = match self.doc.layers.iter().position(|l| l.name == name || l.name == "Dimensions") {
            Some(i) => i,
            None => {
                self.doc.layers.push(Layer::named(name));
                self.doc.layers.len() - 1
            }
        };
        let id = self.doc.new_id();
        self.doc.vectors.push(Vector {
            id,
            paths,
            layer,
            prim: Prim::Free,
            construction: false,
            members: Vec::new(),
            dimension: Some(Box::new(mark)),
            on_curve: None,
            turn: 0.0,
            piece: None,
            face: self.doc.active_face,
            sheet: self.doc.active_sheet,
        });
        self.selected = vec![id];
    }
}
