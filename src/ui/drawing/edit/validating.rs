//! The vector validator: repeated points, duplicated lines and crossings, and the fix for the first.

use crate::geom::{lerp, segment_cross, P};
use crate::project::Vector;
use crate::ui::app::*;
use crate::ui::drawing::types::{Issue, IssueKind};

/// The most problems the vector validator lists before it stops looking, as a count.
const MOST_ISSUES: usize = 200;

impl App {
    /// Looks for repeated points, duplicated lines and crossings.
    pub(crate) fn validate(&mut self) {
        let scope: Vec<&Vector> = if self.selected.is_empty() {
            self.doc.vectors.iter().filter(|v| self.doc.shows(v)).collect()
        } else {
            self.chosen_vectors().collect()
        };
        let tol = self.doc.job.width.max(self.doc.job.height) * 1e-5;
        let mut issues = Vec::new();
        let mut segments: Vec<(P, P, usize)> = Vec::new();
        let mut owner = 0;
        for v in &scope {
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
        self.status = tn!(issues.len(), "Found {} issue.", "Found {} issues.", issues.len());
        self.issues = issues;
    }

    pub(in crate::ui::drawing) fn fix_zero_length(&mut self) {
        self.keep_rules(App::fix_zero_inner);
    }

    fn fix_zero_inner(&mut self) {
        let tol = self.doc.job.width.max(self.doc.job.height) * 1e-5;
        self.checkpoint();
        for v in &mut self.doc.vectors {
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
        self.issues.retain(|i| i.kind != IssueKind::ZeroLength);
    }
}
