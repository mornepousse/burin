//! A pocket's offset rings: one level's, or every level as a tree cut from the inside out, with the strokes along the middle.

use super::types::{LeftPieces, Link, Pass, RingKin, RingLevels, Tree};
use super::*;

/// How far, in stepovers, the next ring's start may be for the tool to go straight there
/// whatever lies between (the distance under the stepover times 1.001).
pub(in crate::cam::toolpath) const RING_LINK_STEPS: f64 = 1.001;

/// An innermost pocket ring smaller than this share of the tool's diameter, across its widest, is
/// left to the passes around it. Burin's choice: its distance grid made such specks where a
/// stroke's middle just touches a level. Its rings now come from exact offsets,
/// which keep a real small ring: a round pocket's last ring is a circle of a few tenths at its
/// middle (the saved lock pockets: 0.21 mm). So only true specks, under 2% of the tool, are left
/// (it was 25%: those circles went uncut).
const TINY_RING_SHARE: f64 = 0.02;

/// How much of the way on, in stepovers, is left out at each end when looking for crossings
/// (the stepover times 0.01).
const RING_LINK_TRIM: f64 = 0.01;

/// What cutting a pocket's rings needs: its settings, the distance field of its shapes, the
/// stepover, how far from the walls the tool's middle stays, and the exact outlines when every
/// shape is closed.
pub(super) struct Rings<'a> {
    pub(super) op: &'a Op,
    pub(super) field: &'a Field,
    pub(super) step: f64,
    pub(super) radius: f64,
    pub(super) exact: Option<&'a [Vec<P>]>,
}

impl Rings<'_> {
    /// Cuts one ring from its point nearest the tool. With `may_link`, the tool goes on at depth from
    /// the ring before, as a ring is linked to the next: when
    /// the start is within 1.001 stepovers, or further when the straight way crosses none of `walls`.
    /// Never closer to a wall than the tool's radius.
    /// `at`: where the ring is to start, its point nearest there; None for its point nearest the tool.
    fn cut_ring(&self, e: &mut Emit, ring: Vec<P>, pass: Pass, link: Link, walls: &[&[P]], at: Option<P>) {
        let (z, from) = (pass.z, pass.from);
        let ramp = (self.op.ramp && self.op.ramp_distance > 0.0).then_some(from);
        let last = e.last();
        let mut pts = oriented(ring, self.op.climb);
        match at {
            Some(target) => start_loop_near_point(&mut pts, target),
            None => self.start_near_tool(&mut pts, last, link, walls),
        }
        let stays_down = ramp.is_none()
            && (last[2] - z).abs() < crate::geometry::geom::SAME
            && self.goes_on(last, pts[0], link, walls)
            && self.in_reach_across(last, pts[0]);
        // Starting the next depth down: the depth above has just been cleared, so a way that stays
        // inside what the tool reaches goes across at that depth, then down, without lifting.
        let clear_way = |at_z: f64| (last[2] - at_z).abs() < crate::geometry::geom::SAME && self.in_reach_across(last, pts[0]);
        let next_depth = self.op.fewer_lifts && !self.op.rest_only && from > z + crate::geometry::geom::SAME && clear_way(from);
        if stays_down {
            e.feed(pts[0][0], pts[0][1], z);
        } else if next_depth {
            e.feed(pts[0][0], pts[0][1], from);
            if ramp.is_none() {
                e.feed(pts[0][0], pts[0][1], z);
            }
        } else {
            e.go_to(pts[0][0], pts[0][1], ramp.unwrap_or(z));
        }
        // The points only put in to choose the start from go again, its start kept.
        let pts = without_straight_points(pts);
        walk(e, &pts, true, z, self.op, ramp, None);
    }

    /// Turns the ring to start at its point nearest the tool, at `last`, or at one about as near
    /// that the tool can go on to.
    fn start_near_tool(&self, pts: &mut [P], last: [f64; 3], link: Link, walls: &[&[P]]) {
        let far = |q: &P| (q[0] - last[0]).hypot(q[1] - last[1]);
        let nearest = (0..pts.len()).min_by(|a, b| far(&pts[*a]).total_cmp(&far(&pts[*b]))).unwrap_or(0);
        // Of the points about as near as the nearest (within half a stepover more),
        // one the tool can go on to without crossing a ring: worked-out rings put their
        // corners a hair apart on either side of a straight slot, and the nearest by a
        // hair can be the one across the ring just cut.
        let tie = far(&pts[nearest]) + 0.5 * self.step;
        // Of those, a node if there is one: the rings are lines and arcs, and a
        // ring starts where one of them does (it picks among span starts). The
        // points only put in along a straight stretch are passed over.
        let n = pts.len();
        let node = |k: usize| {
            let (a, p, b) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            len <= 0.0 || ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / len >= crate::geometry::geom::NEAR
        };
        let candidates: Vec<usize> = (0..n)
            .filter(|k| far(&pts[*k]) <= tie && !matches!(link, Link::No))
            .filter(|k| !crosses_rings([last[0], last[1]], pts[*k], walls, self.step * RING_LINK_TRIM))
            .collect();
        let closest = |ks: &mut dyn Iterator<Item = usize>| ks.min_by(|a, b| far(&pts[*a]).total_cmp(&far(&pts[*b])));
        // A node only where the tool still goes on to it without lifting.
        let goes_on = |k: usize| !matches!(link, Link::Near) || far(&pts[k]) <= self.step * RING_LINK_STEPS;
        let reachable = closest(&mut candidates.iter().copied().filter(|k| node(*k) && goes_on(*k)))
            .or_else(|| closest(&mut candidates.iter().copied()));
        pts.rotate_left(reachable.unwrap_or(nearest));
    }

    /// Whether the ring starting at `to` is linked to what the tool, at `last`, has just cut:
    /// near enough, or with a straight way that crosses none of `walls`, as `link` asks.
    fn goes_on(&self, last: [f64; 3], to: P, link: Link, walls: &[&[P]]) -> bool {
        let across = (to[0] - last[0]).hypot(to[1] - last[1]);
        let near = across <= self.step * RING_LINK_STEPS;
        match link {
            Link::No => false,
            Link::Near => near,
            Link::Clear => near || !crosses_rings([last[0], last[1]], to, walls, self.step * RING_LINK_TRIM),
        }
    }

    /// Whether the straight way from the tool, at `last`, to `to` stays where the tool's middle
    /// may be, within half a cell.
    fn in_reach_across(&self, last: [f64; 3], to: P) -> bool {
        let across = (to[0] - last[0]).hypot(to[1] - last[1]);
        let steps = ((across / self.field.cell).ceil() as usize).max(1);
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            self.field.sample(last[0] + (to[0] - last[0]) * t, last[1] + (to[1] - last[1]) * t) >= self.radius - self.field.cell * 0.5
        })
    }

    /// One level's rings, nearest first; only the first may go on from what came before.
    pub(super) fn ring(&self, e: &mut Emit, level: f64, pass: Pass) {
        let mut rings = area_contours(self.field, level, toolpath_tolerance(self.op), self.exact);
        let inner = area_contours(self.field, level + self.step, toolpath_tolerance(self.op), self.exact);
        // Kept apart from `rings`, which empties as they're cut.
        let owned: Vec<Vec<P>> = rings.iter().chain(&inner).cloned().collect();
        let walls: Vec<&[P]> = owned.iter().map(|w| w.as_slice()).collect();
        let mut first = true;
        while !rings.is_empty() {
            let i = nearest_of(e, &rings.iter().collect::<Vec<_>>());
            self.cut_ring(e, rings.swap_remove(i), pass, if first { Link::Clear } else { Link::No }, &walls, None);
            first = false;
        }
    }

    /// Every level at once, as a tree: each ring's parent is the ring of the level around it that
    /// turns the same way and lies nearest. Each branch is cut from the inside out and a ring right
    /// after one of its own, so the tool goes on from the last child to its parent and lifts only to
    /// start another branch, as rings chain from parent to child.
    pub(super) fn ring_tree(&self, e: &mut Emit, levels: &[f64], pass: Pass) {
        let (mut rings, leftovers) = self.rings_with_ears(levels);
        let stroke_from = self.add_middle_strokes(&mut rings, &leftovers, levels);
        let (children, after) = ring_parents(&rings, &stroke_from);
        if rings.is_empty() {
            return;
        }
        let starts = self.branch_starts(&rings, &children);
        let tree = Tree { rings, children, after, starts };
        let top = &tree.rings[0];
        let mut roots: Vec<usize> = (0..top.len()).collect();
        while !roots.is_empty() {
            let r = roots.swap_remove(nearest_of(e, &roots.iter().map(|k| &top[*k]).collect::<Vec<_>>()));
            self.cut_branch(e, &tree, r, pass);
        }
    }

    /// The rings at each level, and the pieces each ring after the first leaves for strokes of
    /// their own.
    /// Each ring after the first reaches into its sharp corners, out to where the ring before
    /// stopped clearing (saved jobs: ears 1.96 mm long at the corners of a slot's second ring
    /// with a 94% stepover, their tips 3.18 from the walls, the first ring's level and the
    /// tool's radius).
    fn rings_with_ears(&self, levels: &[f64]) -> (RingLevels, Vec<LeftPieces>) {
        let mut rings: Vec<Vec<Vec<P>>> =
            levels.iter().map(|l| area_contours(self.field, *l, toolpath_tolerance(self.op), self.exact)).collect();
        // The pieces each ring after the first leaves for strokes of their own.
        let mut leftovers: Vec<Vec<(Vec<P>, Vec<P>)>> = vec![Vec::new(); levels.len()];
        if let Some(loops) = self.exact {
            let tolerance = toolpath_tolerance(self.op);
            for i in 1..levels.len() {
                let target = levels[i - 1] + self.op.tool.dia / 2.0;
                if target >= levels[i] {
                    continue;
                }
                // The middle line's branch into a corner, where it bends (a corner meeting a round
                // end): the sharp corners of the exact offsets at levels between, outermost last.
                let between: Vec<Vec<Vec<P>>> = (1..=EAR_LEVELS)
                    .map(|j| {
                        let level = levels[i] - (levels[i] - target) * j as f64 / EAR_LEVELS as f64;
                        let engine = tolerance * OFFSET_TOLERANCE_SHARE;
                        crate::geometry::geom::regions::shrunk(
                            loops,
                            level,
                            (8.0 * engine / level.max(self.field.cell)).sqrt().clamp(0.02, 0.5),
                        )
                    })
                    .collect();
                let mut pieces = leftover_pieces(self.field, loops, levels[i - 1], levels[i], self.op.tool.dia / 2.0, tolerance);
                for r in rings[i].iter_mut() {
                    *r = with_corner_ears(
                        std::mem::take(r),
                        levels[i] - target,
                        &between,
                        &mut pieces,
                        self.op.tool.dia / 2.0 + self.field.cell,
                        self.field.cell,
                    );
                }
                leftovers[i] = pieces;
            }
        }
        (rings, leftovers)
    }

    /// Adds the strokes along the middle to the rings, each among the rings of the level after
    /// the one that leaves it. Returns, per level, where the strokes begin among its rings.
    /// Where a ring leaves material, further from the walls than its level and the tool's
    /// radius, in a part too narrow for the next ring, the tool runs along the middle of
    /// what's left, out and back (saved jobs: a bend in a band, rings at 1.59 and 4.55 mm from
    /// the walls, a 16 mm stroke where the middle is 3.18 to 3.44 mm in; the meeting of three
    /// arms in a logo, a 0.8 mm stroke where they're 5.18 to 5.39 mm in; a single plunge in
    /// the middle of a round pocket). That level's loops with no next ring inside give it,
    /// drawn in onto the middle line; it is cut as one of the next level's rings, so the tree
    /// chains it as it does them.
    fn add_middle_strokes(&self, rings: &mut RingLevels, leftovers: &[LeftPieces], levels: &[f64]) -> Vec<usize> {
        // Per level, where the strokes along the middle begin among its rings.
        let mut stroke_from: Vec<usize> = vec![usize::MAX; rings.len()];
        for i in 0..levels.len() {
            let half = levels[i] + self.op.tool.dia / 2.0;
            let whole = self.loops_left_whole(half, rings.get(i + 1));
            let strokes = self.strokes_along(&whole);
            // Where there is a next ring: the pieces the ring before leaves and the next ring's
            // tool doesn't reach either, each cut along its middle (a desk drawn by
            // the person: a curved stroke 8 mm long in a slot's rounded corner, where the second
            // ring doesn't go, its ends 3.20 from the walls). The pieces at the next ring's
            // corners are left to its ears, which clear them.
            let mut strokes = strokes;
            if let (Some(next), Some(pieces)) = (rings.get(i + 1).filter(|_| self.exact.is_some()), leftovers.get(i + 1)) {
                strokes.extend(leftover_strokes(self.field, pieces, self.op.tool.dia / 2.0, next, &whole));
            }
            if strokes.is_empty() {
                continue;
            }
            if i + 1 == rings.len() {
                rings.push(Vec::new());
            }
            stroke_from.resize(rings.len(), usize::MAX);
            stroke_from[i + 1] = stroke_from[i + 1].min(rings[i + 1].len());
            rings[i + 1].extend(strokes);
        }
        stroke_from
    }

    /// The loops a ring's tool leaves uncut inside it (`half`: the ring's level and the tool's
    /// radius), with none of the next level's rings (`next`) inside or round them.
    fn loops_left_whole(&self, half: f64, next: Option<&Vec<Vec<P>>>) -> Vec<Vec<P>> {
        // Exact when the shapes are closed: the loop's corners, where the strokes' ears end,
        // are sharp there and rounded off on the grid (a desk drawn by the person: a
        // stroke round a corner of the slot 0.35 and 0.53 mm short at its two ends).
        area_contours(self.field, half, toolpath_tolerance(self.op), self.exact)
            .into_iter()
            .filter(|l| l.len() >= 3 && encloses_higher(self.field, l, half))
            .filter(|l| {
                let around = [Path::closed(l.clone())];
                // No next ring inside it, nor round it (with a stepover under the tool's
                // radius the next ring lies between this one and the loop, and clears it).
                next.is_none_or(|next| {
                    !next
                        .iter()
                        .any(|n| inside_even_odd(around.iter(), n[0]) || inside_even_odd(std::iter::once(&Path::closed(n.clone())), l[0]))
                })
            })
            .collect()
    }

    /// Those loops drawn in onto the middle line, each a stroke out and back.
    fn strokes_along(&self, whole: &[Vec<P>]) -> Vec<Vec<P>> {
        whole
            .iter()
            .map(|l| {
                // Into the corners too, as the saved jobs' strokes do: the loop's corners lie on the
                // middle line's branches into the corners, where the ring before stops
                // clearing (its level and the tool's radius in), and stay there.
                without_repeats(
                    crate::geometry::geom::simplify_loop(
                        &middle_line_of(self.field, l, self.exact.is_some()),
                        self.field.cell * STROKE_THIN_CELLS,
                    ),
                    self.field.cell,
                )
            })
            .collect()
    }

    /// Where a branch's first ring starts, as in the saved jobs: the start of the shape is carried
    /// in from ring to ring (each at its point nearest the start of the one around it), so the
    /// innermost ring starts on the side of the shape's start. The rings cut after it start where
    /// the tool is, so the starts run in a line from the middle out to the shape's start.
    fn branch_starts(&self, rings: &[Vec<Vec<P>>], children: &[Vec<Vec<usize>>]) -> Vec<Vec<P>> {
        let shape_starts: Vec<P> = self.op.paths.iter().filter(|p| p.closed && !p.pts.is_empty()).map(|p| p.pts[0]).collect();
        let nearest_point = |ring: &[P], q: P| {
            let mut pts = ring.to_vec();
            if pts.len() >= 2 {
                start_loop_near_point(&mut pts, q);
            }
            pts.first().copied().unwrap_or(q)
        };
        let mut starts: Vec<Vec<P>> = rings.iter().map(|r| vec![[0.0, 0.0]; r.len()]).collect();
        for (j, ring) in rings[0].iter().enumerate() {
            let line = Path::closed(ring.clone());
            let target = shape_starts
                .iter()
                .copied()
                .min_by(|a, b| distance_to_path(*a, &line).total_cmp(&distance_to_path(*b, &line)))
                .unwrap_or(ring[0]);
            starts[0][j] = nearest_point(ring, target);
        }
        for i in 0..rings.len().saturating_sub(1) {
            for j in 0..rings[i].len() {
                for &c in &children[i][j] {
                    starts[i + 1][c] = nearest_point(&rings[i + 1][c], starts[i][j]);
                }
            }
        }
        starts
    }

    /// One branch of the tree, from the top ring `r` down: its rings from the inside out, each
    /// after its own inner rings and strokes, then the plunges left waiting.
    fn cut_branch(&self, e: &mut Emit, tree: &Tree, r: usize, pass: Pass) {
        let (rings, children) = (&tree.rings, &tree.children);
        let mut stack: Vec<(usize, usize, Vec<usize>)> = vec![(0, r, children[0][r].clone())];
        let mut first_ring = true;
        // The branch's strokes, cut once all its rings are.
        let mut waiting: Vec<(usize, usize)> = Vec::new();
        while let Some(at) = stack.len().checked_sub(1) {
            let (i, j) = (stack[at].0, stack[at].1);
            if stack[at].2.is_empty() {
                stack.pop();
                // What the way on mustn't cross: this ring and its own inner rings, the last of
                // which was just cut (the two rings and the outer one's
                // other inner rings are looked at).
                let walls: Vec<&[P]> =
                    std::iter::once(&rings[i][j]).chain(children[i][j].iter().map(|c| &rings[i + 1][*c])).map(|w| w.as_slice()).collect();
                let (strokes, plunges) = self.strokes_and_plunges(tree, i, j);
                waiting.extend(plunges.iter().map(|s| (i + 1, *s)));
                self.cut_strokes(e, tree, i + 1, &strokes, pass);
                let link = if !strokes.is_empty() || children[i][j].is_empty() { Link::Near } else { Link::Clear };
                if !self.is_speck(tree, i, j) {
                    // Only the first ring of a branch starts on the side of the shape's start;
                    // every ring after it starts where the tool is.
                    let at = first_ring.then_some(tree.starts[i][j]);
                    first_ring = false;
                    self.cut_ring(e, rings[i][j].clone(), pass, link, &walls, at);
                }
            } else {
                let rest = &stack[at].2;
                let pick = nearest_of(e, &rest.iter().map(|c| &rings[i + 1][*c]).collect::<Vec<_>>());
                let c = stack[at].2.swap_remove(pick);
                stack.push((i + 1, c, children[i + 1][c].clone()));
            }
        }
        while !waiting.is_empty() {
            let k = nearest_of(e, &waiting.iter().map(|(i, j)| &rings[*i][*j]).collect::<Vec<_>>());
            let (i, j) = waiting.swap_remove(k);
            self.cut_ring(e, rings[i][j].clone(), pass, Link::Near, &[rings[i][j].as_slice()], None);
        }
    }

    /// The strokes along the middle that follow ring `j` of level `i`, in two lots: those with
    /// some length, and the single plunges.
    /// Only a parent's last child goes on into it (no next sibling,
    /// the parent not taken yet, both closed and turning the same way). A ring
    /// with a stroke along its middle has that stroke as its last child, so its
    /// inner ring lifts before it, as in the saved band pockets.
    /// A stroke along the middle with some length is the ring's last child: it is
    /// cut now, after the ring's other children, and the ring goes on from it. A
    /// single plunge isn't a closed ring and never goes on into one: it waits for
    /// the end of the branch.
    fn strokes_and_plunges(&self, tree: &Tree, i: usize, j: usize) -> (Vec<usize>, Vec<usize>) {
        tree.after[i][j].iter().partition(|s| {
            let ring = &tree.rings[i + 1][**s];
            ring.iter().any(|q| (q[0] - ring[0][0]).hypot(q[1] - ring[0][1]) > self.field.cell)
        })
    }

    /// Cuts these strokes among the rings of level `i`, the nearest to the tool first, each on its own.
    fn cut_strokes(&self, e: &mut Emit, tree: &Tree, i: usize, strokes: &[usize], pass: Pass) {
        let rings = &tree.rings;
        let mut left = strokes.to_vec();
        while !left.is_empty() {
            let k = left.swap_remove(nearest_of(e, &left.iter().map(|s| &rings[i][*s]).collect::<Vec<_>>()));
            self.cut_ring(e, rings[i][k].clone(), pass, Link::No, &[rings[i][k].as_slice()], None);
        }
    }

    /// An innermost ring that is hardly more than a point, where the grid meets a level
    /// at the very middle of a stroke, isn't cut on its own: the passes around it
    /// reach it, and whatever they leave is cleaned from them afterwards (`tuck_spots`).
    /// Not the first ring at the wall, which has no passes around it: in a hole
    /// hardly wider than the tool it is the whole pocket (the saved lock pockets'
    /// 3.6 mm holes with a 3.175 mm tool: a circle of 0.21 mm at each depth).
    fn is_speck(&self, tree: &Tree, i: usize, j: usize) -> bool {
        i > 0
            && tree.children[i][j].is_empty()
            && crate::geometry::geom::bbox(std::iter::once(&Path::closed(tree.rings[i][j].clone())))
                .is_some_and(|(lo, hi)| (hi[0] - lo[0]).max(hi[1] - lo[1]) < TINY_RING_SHARE * self.op.tool.dia)
    }
}

/// Whether the straight way from `a` to `b` crosses one of these loops anywhere but at its ends.
fn crosses_rings(a: P, b: P, loops: &[&[P]], trim: f64) -> bool {
    let r = [b[0] - a[0], b[1] - a[1]];
    let len = r[0].hypot(r[1]);
    if len < crate::geometry::geom::SAME {
        return false;
    }
    // The ends lie on rings themselves: crossings this close to them don't count. The way
    // is shortened by 1% of the stepover at each end.
    let end = (trim.max(crate::geometry::geom::NEAR) / len).max(crate::geometry::geom::NEAR);
    loops.iter().any(|l| {
        (0..l.len()).any(|i| {
            let (c, d) = (l[i], l[(i + 1) % l.len()]);
            let s = [d[0] - c[0], d[1] - c[1]];
            let den = r[0] * s[1] - r[1] * s[0];
            if den.abs() < crate::geometry::geom::NIL {
                return false;
            }
            let q = [c[0] - a[0], c[1] - a[1]];
            let t = (q[0] * s[1] - q[1] * s[0]) / den;
            let u = (q[0] * r[1] - q[1] * r[0]) / den;
            t > end && t < 1.0 - end && (0.0..=1.0).contains(&u)
        })
    })
}

/// Each ring's parent, the ring of the level around it that turns the same way and lies nearest,
/// as two lists per parent: its inner rings, and the strokes along the middle that follow it.
/// The strokes are cut once the ring is: after the rings round
/// a round pocket's centre, after the ring round a band's bend, as in the saved jobs (the
/// tree of rings is walked from the outside in, a stroke starting
/// a chain of its own).
fn ring_parents(rings: &[Vec<Vec<P>>], stroke_from: &[usize]) -> (RingKin, RingKin) {
    let is_stroke = |i: usize, j: usize| stroke_from.get(i).is_some_and(|from| j >= *from);
    let mut children: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    let mut after: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    for i in 1..rings.len() {
        let turns: Vec<bool> = rings[i - 1].iter().map(|r| signed_area(r) > 0.0).collect();
        for (j, ring) in rings[i].iter().enumerate() {
            let p = ring[0];
            let gap = |k: &usize| rings[i - 1][*k].iter().map(|q| (q[0] - p[0]).hypot(q[1] - p[1])).fold(f64::MAX, f64::min);
            let turn = signed_area(ring) > 0.0;
            let all = (0..rings[i - 1].len()).filter(|k| !is_stroke(i - 1, *k));
            let parent = all
                .clone()
                .filter(|k| turns[*k] == turn)
                .min_by(|a, b| gap(a).total_cmp(&gap(b)))
                .or_else(|| all.min_by(|a, b| gap(a).total_cmp(&gap(b))));
            if let Some(k) = parent {
                if is_stroke(i, j) {
                    after[i - 1][k].push(j);
                } else {
                    children[i - 1][k].push(j);
                }
            }
        }
    }
    (children, after)
}

/// The nearest of these rings to where the tool is.
fn nearest_of(e: &Emit, rings: &[&Vec<P>]) -> usize {
    let last = e.last();
    let near = |pts: &Vec<P>| pts.iter().map(|q| (q[0] - last[0]).hypot(q[1] - last[1])).fold(f64::MAX, f64::min);
    (0..rings.len()).min_by(|a, b| near(rings[*a]).total_cmp(&near(rings[*b]))).unwrap_or(0)
}
