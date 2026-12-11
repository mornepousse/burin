//! Sheets with what is on them: copying one, taking one away.

use super::Doc;
use crate::project::{Toolpath, Vector};

impl Doc {
    /// A copy of sheet `k` after the last one: its material and origin, its shapes and its
    /// toolpaths (which work on the copied shapes). Its number.
    pub fn duplicate_sheet(&mut self, k: usize) -> usize {
        self.sheets_mut().keep_active();
        let new = self.sheets().count() as u8;
        let job = self.sheets().job(k).clone();
        let ids = self.copy_sheet_shapes(k, new);
        self.copy_sheet_toolpaths(k, new, &ids);
        self.extra_sheets += 1;
        self.sheet_jobs.push(job);
        let name = tf!("{} (copy)", self.sheets().name(k));
        while self.sheet_names.len() < new as usize {
            self.sheet_names.push(String::new());
        }
        self.sheet_names.push(name);
        new as usize
    }

    /// Copies the shapes of sheet `k` onto sheet `new`, with new ids for the shapes (and what
    /// groups hold), and new pieces, so nothing is shared. Returns each shape's new id by its old one.
    fn copy_sheet_shapes(&mut self, k: usize, new: u8) -> std::collections::HashMap<u64, u64> {
        let mut ids: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut pieces: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        let mut copies: Vec<Vector> = Vec::new();
        for v in self.vectors.clone().into_iter().filter(|v| v.sheet as usize == k) {
            let mut c = v;
            c.each_mut(&mut |m: &mut Vector| {
                let id = self.next_id;
                self.next_id += 1;
                ids.insert(m.id, id);
                m.id = id;
                m.sheet = new;
                if let Some(p) = m.piece {
                    let fresh = *pieces.entry(p).or_insert_with(|| {
                        let id = self.next_id;
                        self.next_id += 1;
                        id
                    });
                    m.piece = Some(fresh);
                }
            });
            copies.push(c);
        }
        for (old, fresh) in &pieces {
            if let Some(name) = self.piece_names.get(old).cloned() {
                self.piece_names.insert(*fresh, name);
            }
        }
        self.vectors.extend(copies);
        ids
    }

    /// Copies the toolpaths of sheet `k` onto sheet `new`, working on the copied shapes.
    fn copy_sheet_toolpaths(&mut self, k: usize, new: u8, ids: &std::collections::HashMap<u64, u64>) {
        let toolpaths: Vec<Toolpath> = self
            .toolpaths
            .iter()
            .filter(|t| t.sheet as usize == k)
            .cloned()
            .map(|mut t| {
                t.sheet = new;
                t.op.source = t.op.source.iter().map(|id| *ids.get(id).unwrap_or(id)).collect();
                t
            })
            .collect();
        self.toolpaths.extend(toolpaths);
    }

    /// Takes away the active sheet, with its shapes and toolpaths; the sheets after it move up one.
    pub fn remove_active_sheet(&mut self) {
        let gone = self.active_sheet;
        self.sheets_mut().remove_active();
        self.vectors.retain(|v| v.sheet != gone);
        self.toolpaths.retain(|t| t.sheet != gone);
        for v in &mut self.vectors {
            if v.sheet > gone {
                v.sheet -= 1;
            }
        }
        for t in &mut self.toolpaths {
            if t.sheet > gone {
                t.sheet -= 1;
            }
        }
    }
}
