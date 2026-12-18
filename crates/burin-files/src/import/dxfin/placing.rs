//! Entities placed in the drawing: on their layer, and through the INSERTs of the blocks they are in.

use super::entity::{draws_nothing, entity_paths, Drawn, Entity};
use super::sections::{key, layer_name, Sections};
use super::Shape;
use crate::import::affine::{apply, enlarging, then, Affine};
use crate::import::{Budget, ImportedText, LeftOut, LeftOuts};
use burin_geometry::geom::{Path, P};

/// How deep blocks within blocks are followed.
const DEEPEST_BLOCK: usize = 8;
/// The most copies an INSERT's rows and columns make.
const MOST_COPIES: usize = 10_000;
/// The most entities drawn, the copies of blocks counted: past it a file is damaged or made to hang programs.
const MOST_DRAWN: usize = 1_000_000;

/// Draws a file's entities into the job, counting what it leaves out.
pub(super) struct Placer<'a> {
    sections: &'a Sections<'a>,
    /// How far a curve's steps may stray from it, in the job's unit.
    sag: f64,
    shapes: Vec<Shape>,
    texts: Vec<ImportedText>,
    left_out: LeftOuts,
    drawn: usize,
    /// What may still be made: points, words and layer names, all copies counted.
    budget: Budget,
}

impl<'a> Placer<'a> {
    pub(super) fn new(sections: &'a Sections<'a>, sag: f64, budget: Budget) -> Placer<'a> {
        Placer { sections, sag, shapes: Vec::new(), texts: Vec::new(), left_out: LeftOuts::default(), drawn: 0, budget }
    }

    pub(super) fn finish(self) -> (Vec<Shape>, Vec<ImportedText>, LeftOuts) {
        (self.shapes, self.texts, self.left_out)
    }

    /// Every entity of the drawing, `scale` times bigger than its numbers. What is drawn on the
    /// printed page is left out, unless there is nothing else.
    pub(super) fn place_all(&mut self, scale: f64) {
        let on_page = |e: &Entity| e.num(67, 0.0) == 1.0;
        let top = &self.sections.top;
        let some_off_page = top.iter().any(|e| !on_page(e));
        for e in top {
            if some_off_page && on_page(e) {
                if e.kind != "VIEWPORT" {
                    self.left_out.add(LeftOut::Paper);
                }
            } else {
                self.place(e, &[scale, 0.0, 0.0, scale, 0.0, 0.0], "0", 0);
            }
        }
    }

    /// An entity's lines placed through `m`, on its own layer (one on layer 0 within a block takes
    /// the INSERT's, as the DXF format says), blocks followed.
    fn place(&mut self, e: &Entity, m: &Affine, outer_layer: &str, depth: usize) {
        // Each copy goes through the entity's pairs again, whatever it draws.
        if !self.budget.take_work(e.weight) {
            self.left_out.add(LeftOut::TooBig);
            return;
        }
        if self.drawn >= MOST_DRAWN {
            self.left_out.add(LeftOut::TooMany);
            return;
        }
        self.drawn += 1;
        let own = layer_name(e.text(8).unwrap_or("0"));
        let layer = if own == "0" || own.is_empty() { outer_layer } else { own };
        let frozen = self.sections.frozen.contains(&key(layer));
        // Invisible itself (60); an INSERT on a layer only turned off still shows its block's other layers.
        if frozen || e.num(60, 0.0) == 1.0 || (e.kind != "INSERT" && self.sections.off.contains(&key(layer))) {
            if !draws_nothing(e.kind) {
                self.left_out.add(LeftOut::Hidden);
            }
            return;
        }
        match e.kind {
            "INSERT" => return self.insert(e, m, layer, depth),
            "DIMENSION" => return self.dimension(e, m, layer, depth),
            _ => {}
        }
        match entity_paths(e, self.sag / enlarging(m), &mut self.budget) {
            Drawn::Lines(paths) => self.lines(paths, m, layer),
            Drawn::Text(text) => {
                if self.budget.take_bytes(text.words.len() + layer.len()) {
                    self.texts.push(ImportedText { layer: layer.to_string(), ..text.placed(m) });
                } else {
                    self.left_out.add(LeftOut::TooBig);
                }
            }
            Drawn::LeftOut(kind) => self.left_out.add(kind),
            Drawn::Nothing => {}
        }
    }

    /// An entity's lines placed through `m`, each with its layer's name, which is counted too.
    fn lines(&mut self, paths: Vec<Path>, m: &Affine, layer: &str) {
        if !self.budget.take_bytes(layer.len().saturating_mul(paths.len())) {
            self.left_out.add(LeftOut::TooBig);
            return;
        }
        self.shapes.extend(paths.into_iter().map(|path| {
            let pts: Vec<P> = path.pts.iter().map(|p| apply(m, *p)).collect();
            Shape { layer: layer.to_string(), path: Path { pts, closed: path.closed } }
        }));
    }

    /// A dimension, drawn by the block it names: its lines, arrows and words, where they are.
    fn dimension(&mut self, e: &Entity, m: &Affine, layer: &str, depth: usize) {
        let sections = self.sections;
        let block = e.text(2).and_then(|n| sections.blocks.get(&key(n)));
        let Some(block) = block.filter(|_| depth < DEEPEST_BLOCK) else {
            self.left_out.add(LeftOut::Dimension);
            return;
        };
        let here = then(&[1.0, 0.0, 0.0, 1.0, -block.base[0], -block.base[1]], m);
        for inner in &block.entities {
            self.place(inner, &here, layer, depth + 1);
        }
    }

    /// A block drawn where an INSERT puts it, in rows and columns.
    fn insert(&mut self, e: &Entity, m: &Affine, layer: &str, depth: usize) {
        let sections = self.sections;
        let Some(block) = e.text(2).and_then(|n| sections.blocks.get(&key(n))) else {
            self.left_out.add(LeftOut::Missing);
            return;
        };
        // An empty block draws nothing, however many times it is placed.
        if block.entities.is_empty() {
            return;
        }
        if depth >= DEEPEST_BLOCK {
            self.left_out.add(LeftOut::TooMany);
            return;
        }
        let at = [e.num(10, 0.0), e.num(20, 0.0)];
        let (sx, sy) = (e.num(41, 1.0), e.num(42, 1.0));
        let (sin, cos) = e.num(50, 0.0).to_radians().sin_cos();
        let (cols, rows) = (e.num(70, 1.0).max(1.0) as usize, e.num(71, 1.0).max(1.0) as usize);
        let (col_step, row_step) = (e.num(44, 0.0), e.num(45, 0.0));
        let mirror: Affine = [if e.seen_from_below() { -1.0 } else { 1.0 }, 0.0, 0.0, 1.0, 0.0, 0.0];
        for r in 0..rows.min(MOST_COPIES) {
            for c in 0..cols.min(MOST_COPIES / rows.max(1)) {
                // Past the allowance the copies left are not gone through one by one.
                if !self.budget.take_work(1) {
                    self.left_out.add(LeftOut::TooBig);
                    return;
                }
                // Moved to the block's base, scaled, then the copy's place in the rows, turned, then moved.
                let (dx, dy) = (c as f64 * col_step, r as f64 * row_step);
                let local: Affine = [sx, 0.0, 0.0, sy, -block.base[0] * sx + dx, -block.base[1] * sy + dy];
                let turned: Affine = [cos, sin, -sin, cos, at[0], at[1]];
                let here = then(&then(&then(&local, &turned), &mirror), m);
                for inner in &block.entities {
                    self.place(inner, &here, layer, depth + 1);
                }
            }
        }
    }
}
