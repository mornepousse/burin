//! The outlines of a text sorted into its letters.

use super::Shapes;
use crate::geometry::geom::{self, Path};
use crate::project::{Doc, Prim};

/// A text's outlines sorted into letters: each outline with the holes inside it is one letter.
fn letters_of(paths: &[Path]) -> Vec<Vec<Path>> {
    let depth = |k: usize| {
        paths
            .iter()
            .enumerate()
            .filter(|(j, p)| *j != k && p.closed && paths[k].pts.first().is_some_and(|q| geom::inside_even_odd(std::iter::once(*p), *q)))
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
    letters
}

impl Doc {
    /// Puts plain shapes, one for each letter, in the place of text `id`. Their numbers.
    pub fn letters_apart(&mut self, id: u64) -> Option<Vec<u64>> {
        let at = self.vectors.iter().position(|v| v.id == id)?;
        let text = self.vectors.remove(at);
        let mut ids = Vec::new();
        for letter in letters_of(&text.paths) {
            let new = self.add_vector(letter, Prim::Free);
            if let Some(v) = self.vectors.iter_mut().find(|v| v.id == new) {
                v.layer = text.layer;
                v.sheet = text.sheet;
                v.face = text.face;
            }
            ids.push(new);
        }
        Some(ids)
    }
}

impl Shapes {
    /// Draws every text written in font `from` again in font `to`, where and how it stands.
    pub fn replace_font(&mut self, from: &str, to: &str) {
        for v in self.iter_mut() {
            let mut uses = false;
            v.each(&mut |m| uses |= m.font() == Some(from));
            if !uses {
                continue;
            }
            v.settle_members();
            v.each_mut(&mut |m| {
                if m.font() == Some(from) {
                    m.set_font(to);
                }
            });
            v.refresh_group_paths();
        }
    }
}
