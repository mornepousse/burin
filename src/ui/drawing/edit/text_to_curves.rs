//! Convert Text to Curves: a text becomes plain shapes, one per letter.

use crate::geom::{self, Path};
use crate::ui::app::*;

impl App {
    /// Convert Text to Curves: each selected text becomes plain shapes that can be edited point by
    /// point, one per letter (its outline with its holes), the letters of one text grouped.
    pub(crate) fn text_to_curves(&mut self) {
        let texts: Vec<u64> = self.chosen_vectors().filter(|v| matches!(v.prim, Prim::Text { .. })).map(|v| v.id).collect();
        if texts.is_empty() {
            self.status = crate::i18n::tr("Select a text to convert.").into();
            return;
        }
        self.checkpoint();
        let mut now_selected: Vec<u64> = self.selected.iter().copied().filter(|id| !texts.contains(id)).collect();
        for id in texts {
            let Some(at) = self.doc.vectors.iter().position(|v| v.id == id) else { continue };
            let text = self.doc.vectors.remove(at);
            // Each outline with the holes inside it is one letter.
            let paths = text.paths.clone();
            let depth = |k: usize| {
                paths
                    .iter()
                    .enumerate()
                    .filter(|(j, p)| {
                        *j != k && p.closed && paths[k].pts.first().is_some_and(|q| geom::inside_even_odd(std::iter::once(*p), *q))
                    })
                    .count()
            };
            let mut letters: Vec<Vec<Path>> = Vec::new();
            let mut holes: Vec<Path> = Vec::new();
            for (k, p) in paths.iter().enumerate() {
                if p.closed && depth(k) % 2 == 1 {
                    holes.push(p.clone());
                } else {
                    letters.push(vec![p.clone()]);
                }
            }
            for h in holes {
                let inside = letters.iter_mut().find(|l| h.pts.first().is_some_and(|q| geom::inside_even_odd(std::iter::once(&l[0]), *q)));
                match inside {
                    Some(l) => l.push(h),
                    None => letters.push(vec![h]),
                }
            }
            let mut ids = Vec::new();
            for letter in letters {
                let new = self.doc.add_vector(letter, Prim::Free);
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == new) {
                    v.layer = text.layer;
                    v.sheet = text.sheet;
                    v.face = text.face;
                }
                ids.push(new);
            }
            if ids.len() > 1 {
                self.group_now(ids);
                now_selected.extend(self.selected.iter().copied());
            } else {
                now_selected.extend(ids);
            }
        }
        self.selected = now_selected;
        self.status = crate::i18n::tr("Text converted to curves: its points can be edited now.").into();
    }
}
