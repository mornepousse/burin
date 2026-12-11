//! Toolpaths made of others: what merging them keeps, and what the copies are called.

use crate::project::Doc;

impl Doc {
    /// The first free name, stopping at 99.
    pub fn next_array_name(&self) -> String {
        let named = |n: u32| tf!("Toolpath Array {}", n);
        (1..100).map(named).find(|name| !self.toolpaths.iter().any(|t| t.op.name.starts_with(name.as_str()))).unwrap_or_else(|| named(99))
    }

    /// The first free name, stopping at 99.
    pub fn next_merged_name(&self) -> String {
        let named = |n: u32| tf!("Merged Toolpath {}", n);
        (1..100).map(named).find(|name| !self.toolpaths.iter().any(|t| t.op.name == *name)).unwrap_or_else(|| named(99))
    }

    /// The toolpaths that would be merged have different rates: only the first's are kept.
    pub fn merge_rates_differ(&self) -> Option<String> {
        let mut seen = self.toolpaths.iter().filter(|t| t.visible && self.side().has_toolpath(t)).map(|t| &t.op.tool);
        let first = seen.next()?;
        seen.any(|t| t.feed != first.feed || t.plunge != first.plunge || t.rpm != first.rpm).then(|| first.name.clone())
    }

    /// The shapes the chosen toolpaths were made from, each once.
    pub fn merged_sources(&self, chosen: &[usize]) -> Vec<u64> {
        let mut source: Vec<u64> = Vec::new();
        for id in chosen.iter().flat_map(|i| self.toolpaths[*i].op.source.iter().copied()) {
            if !source.contains(&id) {
                source.push(id);
            }
        }
        source
    }
}
