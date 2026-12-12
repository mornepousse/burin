//! A grid of copies of the visible toolpaths: the same cuts repeated in rows and columns, to make
//! several of a part from one set of toolpaths.

use crate::{Doc, Toolpath};
use burin_cam::toolpath::{self, Move, OrderChoices};
use burin_geometry::geom::P;
use std::sync::Arc;

/// Rows and columns are each kept to this many, as a count: past it the moves would only be slow to show.
pub const MOST_ROWS_OR_COLUMNS: u32 = 100;

/// A new toolpath of copies before it is made: the toolpath it copies, its name, and the cuts of
/// each copy it holds.
type ArrayCuts = (usize, String, Vec<Vec<Move>>);

/// A grid of copies: how many, how far apart, and in which order they are cut.
#[derive(Clone, Copy, Debug)]
pub struct ArrayGrid {
    pub rows: u32,
    pub columns: u32,
    /// The step measured as the gap between copies, rather than from one copy to the next.
    pub gap: bool,
    pub x: f64,
    pub y: f64,
    /// Each toolpath's copies one after the other (one new toolpath each), rather than every copy
    /// finished before the next one starts.
    pub fewer_tool_changes: bool,
}

impl Doc {
    /// Where each copy goes, in the order they are cut: row by row from the bottom, along each row
    /// one way then back the other, so the tool doesn't run back across the sheet between rows.
    pub fn array_offsets(&self, grid: &ArrayGrid) -> Vec<P> {
        let (w, h) = self.box_of_visible_cuts().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]));
        let (dx, dy) = if grid.gap { (w + grid.x, h + grid.y) } else { (grid.x, grid.y) };
        let mut out = Vec::new();
        for r in 0..grid.rows.clamp(1, MOST_ROWS_OR_COLUMNS) {
            let cols: Vec<u32> = if r % 2 == 0 {
                (0..grid.columns.clamp(1, MOST_ROWS_OR_COLUMNS)).collect()
            } else {
                (0..grid.columns.clamp(1, MOST_ROWS_OR_COLUMNS)).rev().collect()
            };
            for c in cols {
                out.push([c as f64 * dx, r as f64 * dy]);
            }
        }
        out
    }

    /// Adds the toolpaths of copies of `sources` at `offsets`, named after `name`, and hides the
    /// toolpaths copied so the first copy (where they were) isn't cut twice. Gives how many
    /// toolpaths it made.
    pub fn add_toolpath_array(&mut self, grid: &ArrayGrid, sources: &[usize], offsets: &[P], name: &str) -> usize {
        let machine = self.machine_on_job();
        let made = array_cuts(self, grid, sources, offsets, name);
        let count = made.len();
        for (from, title, lists) in made {
            add_array_toolpath(self, from, title, &lists, machine);
        }
        for i in sources {
            self.toolpaths[*i].visible = false;
        }
        count
    }
}

/// Each new toolpath: a source's settings, and the cuts of the copies it holds in turn.
fn array_cuts(doc: &Doc, grid: &ArrayGrid, sources: &[usize], offsets: &[P], name: &str) -> Vec<ArrayCuts> {
    let moved = |moves: &[Move], at: P| -> Vec<Move> {
        moves.iter().map(|m| Move { p: [m.p[0] + at[0], m.p[1] + at[1], m.p[2]], rapid: m.rapid, join: m.join }).collect()
    };
    // Each new toolpath: a source's settings, and the cuts of the copies it holds in turn.
    let mut made: Vec<ArrayCuts> = Vec::new();
    let label = |src: &str| if sources.len() == 1 { name.to_string() } else { format!("{name} - {src}") };
    if grid.fewer_tool_changes || sources.len() == 1 {
        for &i in sources {
            let t = &doc.toolpaths[i];
            made.push((i, label(&t.op.name), offsets.iter().map(|at| moved(t.moves(), *at)).collect()));
        }
    } else {
        // A copy at a time; toolpaths next to each other with the same tool stay one toolpath.
        for (k, at) in offsets.iter().enumerate() {
            let mut group: Vec<usize> = Vec::new();
            let flush = |group: &mut Vec<usize>, made: &mut Vec<ArrayCuts>| {
                if let Some(&first) = group.first() {
                    let lists = group.iter().map(|i| moved(doc.toolpaths[*i].moves(), *at)).collect();
                    made.push((first, format!("{} {}", label(&doc.toolpaths[first].op.name), k + 1), lists));
                }
                group.clear();
            };
            for &i in sources {
                let same = group.last().is_some_and(|g| doc.toolpaths[*g].op.tool.same_cutter(&doc.toolpaths[i].op.tool));
                if !same {
                    flush(&mut group, &mut made);
                }
                group.push(i);
            }
            flush(&mut group, &mut made);
        }
    }
    made
}

/// One new toolpath of copies: its cuts joined in the order given.
fn add_array_toolpath(doc: &mut Doc, from: usize, title: String, lists: &[Vec<Move>], machine: toolpath::Machine) {
    let src = doc.toolpaths[from].clone();
    let slices: Vec<&[Move]> = lists.iter().map(|l| l.as_slice()).collect();
    // In the order given, each copy's cuts kept together.
    let moves = Arc::new(toolpath::merged_moves(
        &slices,
        OrderChoices { selection: false, left_to_right: false, bottom_to_top: false, grid: false, shortest: false },
        true,
        machine,
        src.op.tool.metric,
    ));
    let mut op = src.op.clone();
    op.name = title;
    op.merged = true;
    op.selector = None;
    let color = doc.toolpaths.next_colour();
    let mut copies = Toolpath::new(op, color, src.face, src.sheet).with_kept_moves(moves);
    copies.group.clone_from(&src.group);
    doc.toolpaths.push(copies);
}

#[cfg(test)]
mod tests {
    use super::*;
    use burin_cam::toolpath::{blank_op, default_tools, OpKind};

    /// A project with one toolpath whose cut spans a 10 by 5 box.
    fn one_cut() -> Doc {
        let mut doc = Doc::default();
        let op = blank_op(OpKind::Profile, "Part".into(), default_tools()[0].clone(), 0.1, Vec::new());
        let cut = |x, y, rapid| Move { p: [x, y, -0.1], rapid, join: false };
        doc.toolpaths.push(Toolpath::new(op, [0, 0, 0], 0, 0).with_moves(vec![
            cut(0.0, 0.0, true),
            cut(0.0, 0.0, false),
            cut(10.0, 5.0, false),
        ]));
        doc
    }

    #[test]
    fn copies_go_along_each_row_and_back_along_the_next() {
        let doc = one_cut();
        let grid = ArrayGrid { rows: 2, columns: 3, gap: true, x: 2.0, y: 1.0, fewer_tool_changes: true };
        let at = doc.array_offsets(&grid);
        assert_eq!(at, [[0.0, 0.0], [12.0, 0.0], [24.0, 0.0], [24.0, 6.0], [12.0, 6.0], [0.0, 6.0]]);
    }

    #[test]
    fn the_copies_are_new_toolpaths_and_the_one_copied_is_hidden() {
        let mut doc = one_cut();
        let grid = ArrayGrid { rows: 1, columns: 2, gap: false, x: 20.0, y: 0.0, fewer_tool_changes: true };
        let offsets = doc.array_offsets(&grid);
        assert_eq!(doc.add_toolpath_array(&grid, &[0], &offsets, "Copies"), 1);
        assert!(!doc.toolpaths[0].visible, "the toolpath copied is hidden");
        let copies = &doc.toolpaths[1];
        assert_eq!(copies.op.name, "Copies");
        let reach = copies.moves().iter().filter(|m| !m.rapid).map(|m| m.p[0]).fold(0.0, f64::max);
        assert!((reach - 30.0).abs() < 1e-9, "the second copy is 20 along: {reach}");
    }
}
