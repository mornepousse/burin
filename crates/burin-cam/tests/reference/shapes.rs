//! The tools, shapes and model the invented jobs are made of.

use super::*;

/// The tool of this kind nearest this diameter, in millimetres.
pub(crate) fn tool(kind: ToolKind, dia: f64) -> Tool {
    tool_in(kind, dia, true)
}

/// The tool of this kind nearest this diameter, among those of this unit.
pub(crate) fn tool_in(kind: ToolKind, dia: f64, metric: bool) -> Tool {
    let off = |t: &Tool| (t.dia - dia).abs();
    let all = default_tools();
    // No engraving tool comes in millimetres: the inch one is converted.
    let own_unit = all.iter().any(|t| t.kind == kind && t.metric == metric);
    all.into_iter()
        .filter(|t| t.kind == kind && (t.metric == metric || !own_unit))
        .map(|t| t.in_units(metric))
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .expect("a tool of this kind")
}

/// A closed outline that waves in and out.
pub(crate) fn wavy(c: P, r: f64, waves: f64, swing: f64) -> Path {
    let at = |k: usize| k as f64 / 240.0 * TAU;
    Path::closed(
        (0..240).map(|k| (at(k), r + swing * (waves * at(k)).sin())).map(|(a, r)| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect(),
    )
}

/// A bent open line.
pub(crate) fn bend() -> Path {
    Path::open((0..=60).map(|k| [30.0 + 4.0 * k as f64, 100.0 + 50.0 * (k as f64 / 9.0).sin()]).collect())
}

/// A plate with an island, a hole and a narrow slot.
pub(crate) fn plate() -> Vec<Path> {
    let mut all = vec![Path::closed(rect([150.0, 100.0], 220.0, 140.0, 0.0)), wavy([110.0, 100.0], 25.0, 5.0, 6.0)];
    all.push(Path::closed(circle([200.0, 120.0], 14.0)));
    all.push(Path::closed(rect([195.0, 70.0], 60.0, 9.0, 0.0)));
    all
}

/// Two rounded hills on a flat ground: each hill's centre, radius and height.
pub(crate) fn hills(job: &JobSize, points: usize, two: [[f64; 4]; 2]) -> Grid {
    let mut g = Grid::new(job.width(), job.height(), points, 0.0);
    for j in 0..g.ny {
        for i in 0..g.nx {
            let (x, y) = (i as f64 * g.cell, j as f64 * g.cell);
            let hill = |[cx, cy, r, h]: [f64; 4]| h * (1.0 - ((x - cx).hypot(y - cy) / r).powi(2)).max(0.0).sqrt();
            g.data[j * g.nx + i] = hill(two[0]).max(hill(two[1])) as f32;
        }
    }
    g
}

pub(crate) fn make(kind: OpKind, name: &str, tool: Tool, depth: f64, paths: Vec<Path>, change: impl Fn(&mut Op)) -> Op {
    let mut op = blank_op(kind, name.into(), tool, depth, paths);
    change(&mut op);
    op
}

// ----- The machine files kept in tests/golden -----

/// Every shape of a small job, by its factor: 1 in millimetres on a 120 by 80 sheet.
pub(crate) struct Shapes(pub(crate) f64);

impl Shapes {
    pub(crate) fn at(&self, p: P) -> P {
        [p[0] * self.0, p[1] * self.0]
    }
    pub(crate) fn scaled(&self, pts: Vec<P>) -> Vec<P> {
        pts.into_iter().map(|p| self.at(p)).collect()
    }
    /// The outside of the plate, with rounded corners.
    pub(crate) fn outline(&self) -> Path {
        Path::closed(self.scaled(rect([60.0, 40.0], 90.0, 56.0, 8.0)))
    }
    /// A blob that waves in and out.
    pub(crate) fn blob(&self) -> Path {
        let mut p = wavy([42.0, 40.0], 12.0, 5.0, 2.5);
        p.pts = self.scaled(p.pts);
        p
    }
    pub(crate) fn hole(&self) -> Path {
        Path::closed(self.scaled(circle([82.0, 50.0], 7.0)))
    }
    pub(crate) fn slot(&self) -> Path {
        Path::closed(self.scaled(rect([80.0, 26.0], 30.0, 6.0, 0.0)))
    }
    pub(crate) fn five_sides(&self) -> Path {
        Path::closed(self.scaled(polygon([84.0, 44.0], 13.0, 5)))
    }
    pub(crate) fn star(&self) -> Path {
        Path::closed(self.scaled(star([40.0, 40.0], 16.0, 7.0, 5)))
    }
    /// An open line that bends.
    pub(crate) fn wave(&self) -> Path {
        Path::open(self.scaled((0..=24).map(|k| [20.0 + 3.5 * k as f64, 62.0 + 7.0 * (k as f64 / 4.0).sin()]).collect()))
    }
    pub(crate) fn straight(&self) -> Path {
        Path::open(self.scaled(vec![[18.0, 14.0], [70.0, 14.0], [104.0, 22.0]]))
    }
    /// Small circles, as holes to drill are drawn.
    pub(crate) fn spots(&self) -> Vec<Path> {
        [[20.0, 20.0], [100.0, 20.0], [100.0, 60.0], [20.0, 60.0], [60.0, 40.0]]
            .iter()
            .map(|c| Path::closed(self.scaled(circle(*c, 2.0))))
            .collect()
    }
    pub(crate) fn plate(&self) -> Vec<Path> {
        vec![self.outline(), self.blob(), self.hole(), self.slot()]
    }
}
