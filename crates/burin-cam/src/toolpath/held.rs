//! Where the pieces cut free are still held by the material, so that the last of each cut is made
//! there: a piece that ends on a thin strip comes loose with it and is thrown into the tool.

use super::*;

/// A strip this many tool diameters wide holds as well as any: past that, the way there counts.
const WIDE_ENOUGH: f64 = 4.0;
/// How much of the widest strip found another may have and still be as good.
const AS_GOOD: f64 = 0.9;
/// The most places looked at along one side.
const MOST_PLACES: f64 = 200.0;

/// The material left as pieces are cut out of it.
pub struct Held {
    /// How wide and tall the material is.
    board: P,
    /// What has been cut through already: the lines the tool's middle followed, closed, each with
    /// half the width cut away along it.
    cut: Vec<(Path, f64)>,
}

impl Held {
    pub fn new(job: &JobSize) -> Held {
        Held { board: [job.width(), job.height()], cut: Vec::new() }
    }

    /// The tool, this wide, has cut through along this closed line.
    pub fn add(&mut self, line: Vec<P>, tool_dia: f64) {
        self.cut.push((Path::closed(line), tool_dia / 2.0));
    }

    /// Where on the closed line about to be cut to start and end: where the strip beside it is
    /// widest, and of the places as good, the nearest to where the tool is. A point of the line
    /// (a corner, where the mark of the tool shows least) if one is as good as any along it.
    pub fn best_place(&self, line: &[P], tool_dia: f64, at: P) -> Option<P> {
        let around = Path::closed(line.to_vec());
        // What is cut inside the piece isn't what holds it.
        let outside: Vec<&(Path, f64)> =
            self.cut.iter().filter(|(c, _)| !burin_geometry::geom::inside_even_odd([&around], c.pts[0])).collect();
        let measured =
            |places: Vec<P>| -> Vec<(P, f64)> { places.into_iter().map(|p| (p, self.strip_at(p, &outside, tool_dia))).collect() };
        let corners = measured(line.to_vec());
        let sides = measured(along_sides(&around, tool_dia));
        let widest = corners.iter().chain(&sides).map(|(_, w)| *w).fold(0.0, f64::max);
        let far = |p: P| (p[0] - at[0]).hypot(p[1] - at[1]);
        let nearest = |places: &[(P, f64)]| {
            let good = places.iter().filter(|(_, w)| *w >= widest * AS_GOOD).map(|(p, _)| *p);
            good.min_by(|a, b| far(*a).total_cmp(&far(*b)))
        };
        nearest(&corners).or_else(|| nearest(&sides))
    }

    /// How wide the strip is between a cut at `p` and the edge of the material or the cuts made
    /// before; no more than what holds as well as any.
    fn strip_at(&self, p: P, cuts: &[&(Path, f64)], tool_dia: f64) -> f64 {
        let edge = p[0].min(p[1]).min(self.board[0] - p[0]).min(self.board[1] - p[1]);
        let cut = cuts.iter().map(|(c, half)| distance_to_path(p, c) - half);
        (cut.fold(edge, f64::min) - tool_dia / 2.0).clamp(0.0, WIDE_ENOUGH * tool_dia)
    }
}

/// Whether a toolpath cuts pieces free of a material this thick: an outline cut outside its
/// shapes, all the way through.
pub fn cuts_free(op: &Op, thickness: f64) -> bool {
    op.kind == OpKind::Profile
        && op.side == Side::Outside
        && !op.project
        && thickness > 0.0
        && deepest_cut_in(op, thickness) > thickness - burin_geometry::geom::NEAR
}

/// Whether a toolpath's outlines end where the material holds best: those that cut pieces free
/// with no tabs to hold them, when the person left the start to Burin.
pub fn ends_where_held(op: &Op, thickness: f64) -> bool {
    cuts_free(op, thickness) && !(op.tabs && tabs_wanted(op)) && op.start_at == StartAt::Optimize && !op.lead
}

/// Places along the straight sides of a closed line, about a tool diameter apart.
fn along_sides(line: &Path, tool_dia: f64) -> Vec<P> {
    let between = |(a, b): (P, P)| {
        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / tool_dia).min(MOST_PLACES).floor();
        (1..n as usize).map(move |k| {
            let t = k as f64 / n;
            [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
        })
    };
    line.segments().flat_map(between).collect()
}
