//! Clicks on the sheet while the sketch form is open: which element is under the pointer, and what the click does.

use super::body::{arc_fit, body_of, Body};
use super::kind::Kind;
use crate::geom::as_circle;
use crate::geom::{self, P};
use crate::ui::app::*;
use crate::ui::drawing::types::{Elem, Want};

/// Which kinds of element a click may take.
struct Wanted {
    points: bool,
    lines: bool,
    circles: bool,
}

/// The nearest element found so far within reach of a click.
struct Nearest {
    reach: f64,
    best: Option<(f64, Elem)>,
}

impl Nearest {
    /// Takes `e`, `d` away, when it is within reach and nearer than what was found before.
    fn consider(&mut self, d: f64, e: Elem) {
        if d <= self.reach && self.best.is_none_or(|b| d < b.0) {
            self.best = Some((d, e));
        }
    }

    /// A circle: its centre, and the circle itself.
    fn try_circle(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        let Some((c, r)) = as_circle(&v.paths[0]) else { return };
        let d = (at[0] - c[0]).hypot(at[1] - c[1]);
        if wanted.points {
            self.consider(d * 0.5, Elem::Centre { v: v.id });
        }
        if wanted.circles {
            // Anywhere inside counts, so small holes are easy to hit;
            // when the centre can be picked too, a click right on it means the centre.
            let inside = if wanted.points { self.reach * 0.4 } else { 0.0 };
            self.consider(if d <= r { inside } else { d - r }, Elem::Round { v: v.id });
        }
    }

    /// Arcs of one circle: its centre, the ends of each arc, and the circle they lie on.
    fn try_arcs(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        let Some((c, _)) = arc_fit(v) else { return };
        if wanted.points {
            self.consider((at[0] - c[0]).hypot(at[1] - c[1]) * 0.5, Elem::Centre { v: v.id });
            for (pi, path) in v.paths.iter().enumerate() {
                for ni in [0, path.pts.len() - 1] {
                    let q = path.pts[ni];
                    self.consider((q[0] - at[0]).hypot(q[1] - at[1]) * 0.5, Elem::Node { v: v.id, path: pi, node: ni });
                }
            }
        }
        if wanted.circles {
            let gap = v.paths.iter().flat_map(|p| p.segments()).map(|(a, b)| geom::dist2_seg(at, a, b)).fold(f64::MAX, f64::min).sqrt();
            self.consider(gap, Elem::Round { v: v.id });
        }
    }

    /// A shape whose points move one by one: each point, and each side.
    fn try_points_and_lines(&mut self, v: &Vector, at: P, wanted: &Wanted) {
        for (pi, path) in v.paths.iter().enumerate() {
            if wanted.points {
                for (ni, q) in path.pts.iter().enumerate() {
                    self.consider((q[0] - at[0]).hypot(q[1] - at[1]) * 0.5, Elem::Node { v: v.id, path: pi, node: ni });
                }
            }
            if wanted.lines {
                for (si, (a, b)) in path.segments().enumerate() {
                    self.consider(geom::dist2_seg(at, a, b).sqrt(), Elem::Seg { v: v.id, path: pi, seg: si });
                }
            }
        }
    }
}

impl App {
    pub(crate) fn start_constraint_form(&mut self) {
        self.rules.picks.clear();
        self.start_xform(Xform::Constraints);
    }

    /// Opens the sketch form with one tool ready.
    pub(in crate::ui::drawing) fn start_sketch_tool(&mut self, kind: Option<Kind>, smart: bool) {
        self.start_constraint_form();
        if let LeftForm::Xform(f) = &mut self.left {
            f.constraint = kind;
            f.smart = smart;
        }
    }

    /// What a click on the sheet does while the sketch form is open.
    pub(in crate::ui::drawing) fn sketch_click(&mut self, f: &XformForm, at: P, reach: f64) {
        if f.smart {
            let hit = self.pick_element(at, reach, Want::Any);
            match hit {
                Some(e) if !self.rules.picks.contains(&e) => {
                    self.rules.picks.push(e);
                    if self.rules.picks.len() == 2 {
                        let picks = std::mem::take(&mut self.rules.picks);
                        self.make_dimension(&picks, f.dim_mode);
                    }
                }
                Some(_) => {}
                None if self.rules.picks.len() == 1 => {
                    // A click on empty sheet settles for the one thing picked.
                    let picks = std::mem::take(&mut self.rules.picks);
                    self.make_dimension(&picks, f.dim_mode);
                }
                None => self.status = crate::i18n::tr("Click a line, a circle, or two points to dimension them.").into(),
            }
        } else if let Some(kind) = f.constraint {
            self.pick_for_constraint(kind, at, reach);
        } else {
            match self.pick_element(at, reach, Want::Any) {
                Some(e) => {
                    if let Some(i) = self.rules.picks.iter().position(|p| *p == e) {
                        self.rules.picks.remove(i);
                    } else {
                        self.rules.picks.push(e);
                    }
                }
                None => self.rules.picks.clear(),
            }
        }
    }

    /// The element under the pointer that the current rule can use.
    pub(in crate::ui::drawing) fn pick_element(&self, at: P, reach: f64, want: Want) -> Option<Elem> {
        let mut near = Nearest { reach, best: None };
        let wanted = Wanted {
            points: matches!(want, Want::Point | Want::PointOrLine | Want::Any),
            lines: matches!(want, Want::Line | Want::LineOrCircle | Want::PointOrLine | Want::Any),
            circles: matches!(want, Want::Circle | Want::LineOrCircle | Want::Any),
        };
        for v in self.doc.vectors.iter().filter(|v| self.doc.can_pick(v)) {
            match body_of(v) {
                Body::Round => near.try_circle(v, at, &wanted),
                Body::Arc => near.try_arcs(v, at, &wanted),
                Body::Rigid => {
                    if wanted.points {
                        if let Some((lo, hi)) = geom::bbox(&v.paths) {
                            near.consider((at[0] - (lo[0] + hi[0]) / 2.0).hypot(at[1] - (lo[1] + hi[1]) / 2.0), Elem::Centre { v: v.id });
                        }
                    }
                }
                Body::Nodes => near.try_points_and_lines(v, at, &wanted),
            }
        }
        near.best.map(|b| b.1)
    }

    /// Records a click for the rule being made, and adds the rule once it has what it needs.
    pub(super) fn pick_for_constraint(&mut self, kind: Kind, at: P, reach: f64) {
        let Some(want) = kind.want(&self.rules.picks) else { return };
        let Some(e) = self.pick_element(at, reach, want) else {
            self.status = kind.prompt().into();
            return;
        };
        if self.rules.picks.contains(&e) {
            return;
        }
        self.rules.picks.push(e);
        if kind.want(&self.rules.picks).is_none() {
            let items = std::mem::take(&mut self.rules.picks);
            // An angle is a value: its box opens to type it.
            if self.add_constraint(kind, items) && kind.has_value() {
                let i = self.doc.constraints.len() - 1;
                self.open_dimension(i);
                self.dim.just_made = true;
            }
        }
    }
}
