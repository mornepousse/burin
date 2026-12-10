//! `EdgeNet`: the welded edges and how they join, walked into the chains between the points where edges meet.

/// The welded edges, each with the faces it bounds, and for each point the points its edges lead to.
pub(super) struct EdgeNet {
    edges: std::collections::BTreeMap<(usize, usize), u64>,
    around: std::collections::HashMap<usize, Vec<usize>>,
}

impl EdgeNet {
    pub(super) fn of(edges: std::collections::BTreeMap<(usize, usize), u64>) -> EdgeNet {
        let mut around: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
        for &(a, b) in edges.keys() {
            around.entry(a).or_default().push(b);
            around.entry(b).or_default().push(a);
        }
        EdgeNet { edges, around }
    }

    /// The chains that run from a point where edges meet to the next one, each with the faces it
    /// bounds. `used` takes the edges they pass along.
    pub(super) fn open_chains(&self, used: &mut std::collections::HashSet<(usize, usize)>) -> Vec<(Vec<usize>, u64)> {
        let mut ends: Vec<usize> = self.around.keys().copied().filter(|v| !self.inner(*v)).collect();
        ends.sort_unstable();
        let mut chains = Vec::new();
        for v in ends {
            for n in self.around[&v].clone() {
                if !used.contains(&key(v, n)) {
                    let chain = self.walk(v, n, used);
                    let faces = self.edges[&key(chain[0], chain[1])];
                    chains.push((chain, faces));
                }
            }
        }
        chains
    }

    /// What is left are loops nothing meets: each whole, with the faces it bounds.
    pub(super) fn whole_loops(&self, used: &mut std::collections::HashSet<(usize, usize)>) -> Vec<(Vec<usize>, u64)> {
        let rest: Vec<(usize, usize)> = self.edges.keys().copied().filter(|e| !used.contains(e)).collect();
        let mut loops = Vec::new();
        for (a, b) in rest {
            if used.contains(&key(a, b)) {
                continue;
            }
            let mut chain = self.walk(a, b, used);
            if chain.last() == chain.first() {
                chain.pop();
            }
            let faces = self.edges[&key(chain[0], chain[1])];
            loops.push((chain, faces));
        }
        loops
    }

    /// A point a piece passes through: two edges, bounding the same faces.
    fn inner(&self, v: usize) -> bool {
        let n = &self.around[&v];
        n.len() == 2 && self.edges[&key(v, n[0])] == self.edges[&key(v, n[1])]
    }

    /// The points from `from` through `next` and on, as far as a point where edges meet or back to the start.
    fn walk(&self, from: usize, next: usize, used: &mut std::collections::HashSet<(usize, usize)>) -> Vec<usize> {
        let mut chain = vec![from, next];
        used.insert(key(from, next));
        let (mut prev, mut at) = (from, next);
        while at != from && self.inner(at) {
            let Some(&n) = self.around[&at].iter().find(|n| **n != prev && !used.contains(&key(at, **n))) else { break };
            used.insert(key(at, n));
            chain.push(n);
            prev = at;
            at = n;
        }
        chain
    }
}

/// An edge's name, whichever way it is walked.
fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}
