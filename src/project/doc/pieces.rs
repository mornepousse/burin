//! The pieces of a project: shapes that stay separate but move together.

use super::Doc;
use crate::base::i18n::tr;
use crate::project::Vector;

/// A piece as the list shows it.
pub struct PieceRow {
    pub id: u64,
    pub name: String,
    pub shapes: Vec<u64>,
}

impl Doc {
    /// What's in the same piece as these shapes, these included.
    pub fn with_their_pieces(&self, ids: &[u64]) -> Vec<u64> {
        let ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let pieces: std::collections::HashSet<u64> = self.vectors.iter().filter(|v| ids.contains(&v.id)).filter_map(|v| v.piece).collect();
        self.vectors.iter().filter(|v| ids.contains(&v.id) || v.piece.is_some_and(|p| pieces.contains(&p))).map(|v| v.id).collect()
    }

    pub fn put_in_piece(&mut self, ids: &[u64], piece: Option<u64>) {
        for v in self.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = piece;
        }
    }

    /// The piece all of these shapes are in, if they share one.
    pub fn shared_piece(&self, ids: &[u64]) -> Option<u64> {
        let mut found = self.vectors.iter().filter(|v| ids.contains(&v.id)).map(|v| v.piece);
        let first = found.next()??;
        found.all(|p| p == Some(first)).then_some(first)
    }

    /// One shape left alone isn't a piece any more.
    pub fn tidy_pieces(&mut self) {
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
    pub fn sort_out_copied_pieces(&mut self, copies: &[u64]) {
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
    pub fn top_of(&self, id: u64) -> Option<u64> {
        self.vectors.iter().find(|v| v.holds(id)).map(|v| v.id)
    }

    /// The pieces, in the order they first come in the drawing.
    pub fn pieces(&self) -> Vec<PieceRow> {
        let mut rows: Vec<PieceRow> = Vec::new();
        for v in &self.vectors {
            let Some(id) = v.piece else { continue };
            match rows.iter_mut().find(|r| r.id == id) {
                Some(row) => row.shapes.push(v.id),
                None => {
                    let name = self.piece_names.get(&id).cloned().unwrap_or_else(|| tf!("Piece {n}", n = rows.len() + 1));
                    rows.push(PieceRow { id, name, shapes: vec![v.id] });
                }
            }
        }
        rows
    }

    pub fn piece_name(&self, id: u64) -> String {
        self.pieces().into_iter().find(|r| r.id == id).map_or_else(|| tr("Piece").to_string(), |r| r.name)
    }

    /// The first number that no piece is called by.
    pub fn next_piece_name(&self) -> String {
        let rows = self.pieces();
        let mut n = rows.len() + 1;
        loop {
            let name = tf!("Piece {n}");
            if !rows.iter().any(|r| r.name == name) {
                return name;
            }
            n += 1;
        }
    }

    /// A copy in a piece is cut by the same toolpaths as what it was copied from. They then count
    /// as out of date, as for any change of shape, until Recalculate. A copied text on a curve
    /// follows the copy of the curve.
    pub fn join_copies_to_toolpaths(&mut self, pairs: &[(u64, u64)]) {
        for v in self.vectors.iter_mut().filter(|v| pairs.iter().any(|(_, copy)| *copy == v.id)) {
            if let Some(on) = &mut v.on_curve {
                on.curve = pairs.iter().find(|(of, _)| *of == on.curve).map_or(on.curve, |(_, copy)| *copy);
            }
        }
        let in_piece: Vec<(u64, u64)> =
            pairs.iter().copied().filter(|(_, copy)| self.vectors.iter().any(|v| v.id == *copy && v.piece.is_some())).collect();
        for t in &mut self.toolpaths {
            for (original, copy) in &in_piece {
                if t.op.source.contains(original) && !t.op.source.contains(copy) {
                    t.op.source.push(*copy);
                }
            }
        }
    }
}
