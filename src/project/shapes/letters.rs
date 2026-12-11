//! The outlines of a text sorted into its letters.

use crate::geometry::geom::{self, Path};

/// A text's outlines sorted into letters: each outline with the holes inside it is one letter.
pub fn letters_of(paths: &[Path]) -> Vec<Vec<Path>> {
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
