//! The pieces of a project: shapes that stay separate but move together.

use super::{Doc, Vector};

impl Doc {
    /// What's in the same piece as these shapes, these included.
    pub(in crate::ui) fn with_their_pieces(&self, ids: &[u64]) -> Vec<u64> {
        let ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let pieces: std::collections::HashSet<u64> = self.vectors.iter().filter(|v| ids.contains(&v.id)).filter_map(|v| v.piece).collect();
        self.vectors.iter().filter(|v| ids.contains(&v.id) || v.piece.is_some_and(|p| pieces.contains(&p))).map(|v| v.id).collect()
    }

    pub(in crate::ui) fn put_in_piece(&mut self, ids: &[u64], piece: Option<u64>) {
        for v in self.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = piece;
        }
    }

    /// The piece all of these shapes are in, if they share one.
    pub(in crate::ui) fn shared_piece(&self, ids: &[u64]) -> Option<u64> {
        let mut found = self.vectors.iter().filter(|v| ids.contains(&v.id)).map(|v| v.piece);
        let first = found.next()??;
        found.all(|p| p == Some(first)).then_some(first)
    }

    /// One shape left alone isn't a piece any more.
    pub(in crate::ui) fn tidy_pieces(&mut self) {
        fn count(v: &Vector, seen: &mut std::collections::HashMap<u64, usize>) {
            if let Some(piece) = v.piece {
                *seen.entry(piece).or_default() += 1;
            }
            for member in &v.members {
                count(member, seen);
            }
        }
        if self.piece_names.is_empty() && !self.vectors.iter().any(|v| v.piece.is_some()) {
            return;
        }
        let mut seen = std::collections::HashMap::new();
        for v in &self.vectors {
            count(v, &mut seen);
        }
        self.piece_names.retain(|p, _| seen.get(p).copied().unwrap_or(0) >= 2);
        for v in &mut self.vectors {
            v.each_mut(&mut |v| {
                if v.piece.is_some_and(|p| seen.get(&p).copied().unwrap_or(0) < 2) {
                    v.piece = None;
                }
            });
        }
    }

    /// Copies made together: a whole piece copied is a new piece, but part of one stays in it.
    pub(in crate::ui) fn sort_out_copied_pieces(&mut self, copies: &[u64]) {
        let copied: Vec<u64> = self.vectors.iter().filter(|v| copies.contains(&v.id)).filter_map(|v| v.piece).collect();
        let mut done: Vec<u64> = Vec::new();
        for old in copied {
            if done.contains(&old) {
                continue;
            }
            done.push(old);
            let here = |v: &Vector| v.piece == Some(old);
            let among = self.vectors.iter().filter(|v| here(v) && copies.contains(&v.id)).count();
            let others = self.vectors.iter().filter(|v| here(v) && !copies.contains(&v.id)).count();
            if among == others {
                let name = self.next_piece_name();
                let new = self.new_id();
                for v in self.vectors.iter_mut().filter(|v| v.piece == Some(old) && copies.contains(&v.id)) {
                    v.piece = Some(new);
                }
                self.piece_names.insert(new, name);
            }
        }
    }

    /// The shape on the sheet that this is, or that holds it.
    pub(in crate::ui) fn top_of(&self, id: u64) -> Option<u64> {
        self.vectors.iter().find(|v| v.holds(id)).map(|v| v.id)
    }
}
