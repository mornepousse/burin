//! The pieces of a drawing: shapes that stay separate but move together.

use super::Shapes;
use crate::{NextId, Vector};
use burin_base::i18n::tr;
use std::collections::BTreeMap;

/// A piece as the list shows it.
pub struct PieceRow {
    pub id: u64,
    pub name: String,
    pub shapes: Vec<u64>,
}

/// The pieces, to read.
#[derive(Clone, Copy)]
pub struct Pieces<'a> {
    pub(crate) shapes: &'a [Vector],
    /// What each is called, by the mark on its shapes.
    pub(crate) names: &'a BTreeMap<u64, String>,
}

impl Pieces<'_> {
    /// The pieces, in the order they first come in the drawing.
    pub fn rows(self) -> Vec<PieceRow> {
        let mut rows: Vec<PieceRow> = Vec::new();
        for v in self.shapes {
            let Some(id) = v.piece else { continue };
            match rows.iter_mut().find(|r| r.id == id) {
                Some(row) => row.shapes.push(v.id()),
                None => {
                    let name = self.names.get(&id).cloned().unwrap_or_else(|| tf!("Piece {n}", n = rows.len() + 1));
                    rows.push(PieceRow { id, name, shapes: vec![v.id()] });
                }
            }
        }
        rows
    }

    /// What a piece is called.
    pub fn name(self, id: u64) -> String {
        self.rows().into_iter().find(|r| r.id == id).map_or_else(|| tr("Piece").to_string(), |r| r.name)
    }

    /// The first number that no piece is called by.
    pub fn next_name(self) -> String {
        let rows = self.rows();
        let mut n = rows.len() + 1;
        loop {
            let name = tf!("Piece {n}");
            if !rows.iter().any(|r| r.name == name) {
                return name;
            }
            n += 1;
        }
    }
}

/// The pieces, to change.
pub struct PiecesMut<'a> {
    pub(crate) shapes: &'a mut Shapes,
    pub(crate) names: &'a mut BTreeMap<u64, String>,
    pub(crate) next_id: &'a mut NextId,
}

impl PiecesMut<'_> {
    fn read(&self) -> Pieces<'_> {
        Pieces { shapes: self.shapes, names: self.names }
    }

    /// Makes a piece of these shapes.
    pub(crate) fn make(&mut self, ids: &[u64]) {
        let name = self.read().next_name();
        let piece = self.next_id.take();
        self.names.insert(piece, name);
        self.shapes.put_in_piece(ids, Some(piece));
    }

    /// Makes a piece of these shapes, called `name`.
    pub(crate) fn make_named(&mut self, ids: &[u64], name: &str) {
        let piece = self.next_id.take();
        self.names.insert(piece, name.to_string());
        self.shapes.put_in_piece(ids, Some(piece));
    }

    /// One shape left alone isn't a piece any more.
    pub fn tidy(&mut self) {
        fn count(v: &Vector, seen: &mut std::collections::HashMap<u64, usize>) {
            if let Some(piece) = v.piece {
                *seen.entry(piece).or_default() += 1;
            }
            for member in &v.members {
                count(member, seen);
            }
        }
        if self.names.is_empty() && !self.shapes.iter().any(|v| v.piece.is_some()) {
            return;
        }
        let mut seen = std::collections::HashMap::new();
        for v in self.shapes.iter() {
            count(v, &mut seen);
        }
        self.names.retain(|p, _| seen.get(p).copied().unwrap_or(0) >= 2);
        for v in self.shapes.iter_mut() {
            v.each_mut(&mut |v| {
                if v.piece.is_some_and(|p| seen.get(&p).copied().unwrap_or(0) < 2) {
                    v.piece = None;
                }
            });
        }
    }

    /// Copies made together: a whole piece copied is a new piece, but part of one stays in it.
    pub fn sort_out_copies(&mut self, copies: &[u64]) {
        let copied: Vec<u64> = self.shapes.iter().filter(|v| copies.contains(&v.id())).filter_map(|v| v.piece).collect();
        let mut done: Vec<u64> = Vec::new();
        for old in copied {
            if done.contains(&old) {
                continue;
            }
            done.push(old);
            let here = |v: &Vector| v.piece == Some(old);
            let among = self.shapes.iter().filter(|v| here(v) && copies.contains(&v.id())).count();
            let others = self.shapes.iter().filter(|v| here(v) && !copies.contains(&v.id())).count();
            if among == others {
                let name = self.read().next_name();
                let new = self.next_id.take();
                for v in self.shapes.iter_mut().filter(|v| v.piece == Some(old) && copies.contains(&v.id())) {
                    v.piece = Some(new);
                }
                self.names.insert(new, name);
            }
        }
    }
}

impl Shapes {
    /// What's in the same piece as these shapes, these included.
    pub fn with_their_pieces(&self, ids: &[u64]) -> Vec<u64> {
        let ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let pieces: std::collections::HashSet<u64> = self.iter().filter(|v| ids.contains(&v.id())).filter_map(|v| v.piece).collect();
        self.iter().filter(|v| ids.contains(&v.id()) || v.piece.is_some_and(|p| pieces.contains(&p))).map(|v| v.id()).collect()
    }

    /// Puts these shapes in a piece, or in none.
    pub fn put_in_piece(&mut self, ids: &[u64], piece: Option<u64>) {
        for v in self.iter_mut().filter(|v| ids.contains(&v.id())) {
            v.piece = piece;
        }
    }

    /// The piece all of these shapes are in, if they share one.
    pub fn shared_piece(&self, ids: &[u64]) -> Option<u64> {
        let mut found = self.iter().filter(|v| ids.contains(&v.id())).map(|v| v.piece);
        let first = found.next()??;
        found.all(|p| p == Some(first)).then_some(first)
    }

    /// The shape on the sheet that this is, or that holds it.
    pub fn top_of(&self, id: u64) -> Option<u64> {
        self.iter().find(|v| v.holds(id)).map(|v| v.id())
    }

    /// The pieces these shapes are in come apart: their shapes stay, and no longer move together.
    pub fn release_pieces(&mut self, ids: &[u64]) {
        let ids = self.with_their_pieces(ids);
        for v in self.iter_mut().filter(|v| ids.contains(&v.id())) {
            v.piece = None;
        }
    }
}
