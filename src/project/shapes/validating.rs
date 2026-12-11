//! The vector validator: repeated points, duplicated lines and crossings, and the fix for the first.

use super::Shapes;
use crate::geometry::geom::{lerp, segment_cross, P};
use crate::project::{Job, Vector};

/// The most problems the vector validator lists before it stops looking, as a count.
const MOST_ISSUES: usize = 200;

/// A problem found by the vector validator, with where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IssueKind {
    ZeroLength,
    Overlap,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    pub at: P,
}

/// Looks for repeated points, duplicated lines and crossings: points nearer than `tol` are one.
pub fn issues(scope: &[&Vector], tol: f64) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut segments: Vec<(P, P, usize)> = Vec::new();
    let mut owner = 0;
    for v in scope {
        for path in &v.paths {
            for (a, b) in path.segments() {
                if (a[0] - b[0]).hypot(a[1] - b[1]) <= tol {
                    issues.push(Issue { kind: IssueKind::ZeroLength, at: a });
                } else {
                    segments.push((a, b, owner));
                }
            }
            owner += 1;
        }
    }
    let same = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]) <= tol;
    'outer: for i in 0..segments.len() {
        let (a, b, oa) = segments[i];
        for &(c, d, ob) in &segments[i + 1..] {
            if (same(a, c) && same(b, d)) || (same(a, d) && same(b, c)) {
                issues.push(Issue { kind: IssueKind::Overlap, at: lerp(a, b, 0.5) });
            } else if same(a, c) || same(a, d) || same(b, c) || same(b, d) {
                continue;
            } else if let Some(t) = segment_cross(a, b, c, d) {
                let _ = (oa, ob);
                issues.push(Issue { kind: IssueKind::Intersection, at: lerp(a, b, t) });
            }
            if issues.len() >= MOST_ISSUES {
                break 'outer;
            }
        }
    }
    issues
}

impl Shapes {
    /// Takes out the points that repeat the one before.
    pub fn drop_repeated_points(&mut self, job: &Job) {
        let tol = job.width.max(job.height) * 1e-5;
        for v in self.iter_mut() {
            for p in &mut v.paths {
                p.pts.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) <= tol);
                if p.closed && p.pts.len() > 1 {
                    let (f, l) = (p.pts[0], p.pts[p.pts.len() - 1]);
                    if (f[0] - l[0]).hypot(f[1] - l[1]) <= tol {
                        p.pts.pop();
                    }
                }
            }
        }
    }
}
