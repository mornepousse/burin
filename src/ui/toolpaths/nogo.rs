//! No-go zones: places on the machine's table (clamps, fixtures, a jig) that fast moves must go
//! round, as the person asked. Kept with the job as closed outlines in its coordinates. A fast
//! move whose way crosses one goes round it instead, at the same height, the tool's radius and a
//! gap clear of it, by the shorter side; the machine file, the time and the 3D view all show that
//! way. Cutting inside a zone is pointed out by the checks before cutting.

use crate::cam::toolpath::Move;
use crate::geom::{Field, Path, P};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog;
use egui::RichText;
use std::borrow::Cow;

/// The zones grown by `by`: the outlines the tool's centre has to stay outside of. Zones that
/// overlap become one.
fn grown(zones: &[Path], by: f64) -> Vec<Vec<P>> {
    let closed: Vec<Path> = zones.iter().filter(|z| z.closed && z.pts.len() >= 3).cloned().collect();
    if closed.is_empty() {
        return Vec::new();
    }
    let Some(field) = Field::build(&closed, by.max(0.0) * 1.5 + 1e-3, 500) else { return Vec::new() };
    // Just outside the grown edge, so the way round stays clear of it.
    field.contours(-(by.max(0.0) + field.cell))
}

/// The way from `a` to `b` in the plan, round every loop in its way: the points in between.
/// Ends inside a loop can't go round it and are left straight.
pub(crate) fn way_round(a: P, b: P, loops: &[Vec<P>]) -> Vec<P> {
    if loops.is_empty() || inside(loops, a) || inside(loops, b) {
        return Vec::new();
    }
    let mut way = vec![a, b];
    // A way round one zone may cross another: each crossing is taken in turn, a few times over.
    for _ in 0..(4 * loops.len()).max(4) {
        let mut changed = false;
        'search: for i in 0..way.len() - 1 {
            for l in loops {
                if let Some(round) = round_one(way[i], way[i + 1], l) {
                    way.splice(i + 1..i + 1, round);
                    changed = true;
                    break 'search;
                }
            }
        }
        if !changed {
            break;
        }
    }
    // Points the outline repeats would only make moves of no length.
    way.dedup_by(|a, b| (a[0] - b[0]).hypot(a[1] - b[1]) < crate::geom::SAME);
    if way.len() < 2 {
        return Vec::new();
    }
    way[1..way.len() - 1].to_vec()
}

/// The way from `a` to `b` round one loop, by its shorter side, when the straight way crosses it:
/// the points in between, or None when it doesn't cross.
fn round_one(a: P, b: P, l: &[P]) -> Option<Vec<P>> {
    let n = l.len();
    let mut hits: Vec<(f64, usize)> = (0..n).filter_map(|i| crossing(a, b, l[i], l[(i + 1) % n]).map(|t| (t, i))).collect();
    if hits.len() < 2 {
        return None;
    }
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    let ((t1, i1), (t2, i2)) = (hits[0], hits[hits.len() - 1]);
    let at = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    let (q1, q2) = (at(t1), at(t2));
    // Forward along the loop from the edge it enters by to the edge it leaves by, or back.
    let mut forward = vec![q1];
    let mut k = (i1 + 1) % n;
    while k != (i2 + 1) % n {
        forward.push(l[k]);
        k = (k + 1) % n;
    }
    forward.push(q2);
    let mut back = vec![q1];
    let mut k = i1;
    while k != i2 {
        back.push(l[k]);
        k = (k + n - 1) % n;
    }
    back.push(q2);
    Some(if crate::geom::polyline_length(&forward) <= crate::geom::polyline_length(&back) { forward } else { back })
}

/// The moves with every fast move that would cross a zone sent round it, at the height of the
/// higher of its two ends.
pub(crate) fn detour(moves: &[Move], loops: &[Vec<P>]) -> Vec<Move> {
    let mut out = Vec::with_capacity(moves.len());
    for (i, m) in moves.iter().enumerate() {
        if i > 0 && m.rapid {
            let a = moves[i - 1].p;
            let z = a[2].max(m.p[2]);
            for q in way_round([a[0], a[1]], [m.p[0], m.p[1]], loops) {
                out.push(Move { p: [q[0], q[1], z], rapid: true, join: false });
            }
        }
        out.push(*m);
    }
    out
}

/// The cutting moves that go into a zone, counted.
pub(super) fn cuts_inside(moves: &[Move], zones: &[Path]) -> usize {
    if zones.is_empty() {
        return 0;
    }
    moves.iter().filter(|m| !m.rapid && crate::geom::inside_even_odd(zones, [m.p[0], m.p[1]])).count()
}

impl App {
    /// The zones' outlines for a tool this wide: grown by its radius and the gap.
    pub(crate) fn zone_loops(&self, tool_dia: f64) -> Vec<Vec<P>> {
        grown(&self.work.doc.no_go, tool_dia / 2.0 + self.work.doc.no_go_gap)
    }

    /// A toolpath's moves as the machine makes them: fast moves round the no-go zones.
    pub(crate) fn moves_round_zones<'a>(&self, moves: &'a [Move], tool_dia: f64) -> Cow<'a, [Move]> {
        if self.work.doc.no_go.is_empty() {
            return Cow::Borrowed(moves);
        }
        Cow::Owned(detour(moves, &self.zone_loops(tool_dia)))
    }

    /// Makes the selected closed shapes no-go zones, in place of any there were.
    fn zones_from_selection(&mut self) {
        let paths: Vec<Path> = self.work.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).collect();
        if paths.is_empty() {
            self.work.notices.status = tr("Select closed shapes first: the outlines of the clamps or fixtures.").into();
            return;
        }
        self.work.checkpoint();
        self.work.notices.status = tn!(paths.len(), "{} no-go zone.", "{} no-go zones.", paths.len());
        self.work.doc.no_go = paths;
    }

    pub(crate) fn no_go_window(&mut self, ctx: &egui::Context) {
        if !self.machining.no_go_open {
            return;
        }
        let mut open = true;
        let unit = self.work.doc.job.unit();
        dialog::tool_window_at(tr("No-go zones"), "no-go-zones", &mut open, egui::Align2::RIGHT_TOP, self.beside_card(ctx)).default_width(300.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(RichText::new(tr("Places on the table the machine must keep away from on its fast moves: clamps, fixtures, a jig. Fast moves go round them, the tool's radius and the gap clear.")).size(12.0).color(crate::ui::theme::MUTED()));
            let n = self.work.doc.no_go.len();
            ui.label(RichText::new(if n == 0 { tr("No zone yet.").to_string() } else { tn!(n, "{} zone.", "{} zones.", n) }).strong());
            if crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Select, tr("Use the selected closed shapes")).clicked() {
                self.zones_from_selection();
            }
            let mut gap = self.work.doc.no_go_gap;
            if crate::ui::labelled(ui, tr("Gap"), 60.0, &mut gap, 60.0, unit) {
                self.work.checkpoint();
                self.work.doc.no_go_gap = gap.max(0.0);
            }
            if n > 0 && crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Trash, tr("Remove the zones")).clicked() {
                self.work.checkpoint();
                self.work.doc.no_go.clear();
            }
            ui.label(RichText::new(tr("Shown in red on the drawing. Cutting inside one is pointed out before saving.")).size(11.5).color(crate::ui::theme::MUTED()));
        });
        self.machining.no_go_open = open;
    }

    /// The zones on the 2D drawing: a red outline and a light fill.
    pub(crate) fn paint_zones(&self, painter: &egui::Painter) {
        let red = egui::Color32::from_rgb(220, 60, 60);
        for z in &self.work.doc.no_go {
            let pts: Vec<egui::Pos2> = z.pts.iter().map(|p| self.drawing.view2d.to_screen(*p)).collect();
            if pts.len() < 3 {
                continue;
            }
            let mut ring = pts.clone();
            ring.push(pts[0]);
            painter.add(egui::Shape::line(ring, egui::Stroke::new(2.0, red)));
            // Hatched rather than filled: a concave outline can't be filled as one shape.
            let (lo, hi) = pts.iter().fold((pts[0], pts[0]), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let mut x = lo.x - (hi.y - lo.y);
            while x < hi.x {
                let (a, b) = (egui::pos2(x, hi.y), egui::pos2(x + (hi.y - lo.y), lo.y));
                // The bits of the hatch line inside the zone.
                let mut ts: Vec<f32> = (0..pts.len())
                    .filter_map(|i| {
                        let (c, d) = (pts[i], pts[(i + 1) % pts.len()]);
                        crossing([a.x as f64, a.y as f64], [b.x as f64, b.y as f64], [c.x as f64, c.y as f64], [d.x as f64, d.y as f64])
                            .map(|t| t as f32)
                    })
                    .collect();
                ts.sort_by(f32::total_cmp);
                for pair in ts.as_chunks::<2>().0 {
                    painter.line_segment([a + (b - a) * pair[0], a + (b - a) * pair[1]], egui::Stroke::new(1.0, red.gamma_multiply(0.6)));
                }
                x += 8.0;
            }
        }
    }
}

fn inside(loops: &[Vec<P>], p: P) -> bool {
    let paths: Vec<Path> = loops.iter().map(|l| Path::closed(l.clone())).collect();
    crate::geom::inside_even_odd(&paths, p)
}

/// Where segment a-b crosses segment c-d: the share of the way along a-b.
fn crossing(a: P, b: P, c: P, d: P) -> Option<f64> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-15 {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let t = (q[0] * s[1] - q[1] * s[0]) / den;
    let u = (q[0] * r[1] - q[1] * r[0]) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: P, half: f64) -> Path {
        Path::closed(vec![[c[0] - half, c[1] - half], [c[0] + half, c[1] - half], [c[0] + half, c[1] + half], [c[0] - half, c[1] + half]])
    }

    #[test]
    fn a_fast_move_goes_round_a_zone_by_the_shorter_side() {
        // A clamp just above the straight way: going round below it is shorter.
        let loops = grown(&[square([50.0, 52.0], 10.0)], 3.0);
        assert_eq!(loops.len(), 1);
        let way = way_round([0.0, 50.0], [100.0, 50.0], &loops);
        assert!(!way.is_empty(), "it goes round");
        assert!(way.iter().all(|p| p[1] <= 50.0 + 1e-9), "below, the shorter side: {way:?}");
        assert!(way.windows(2).all(|w| w[0] != w[1]), "no point twice in a row");
        // Every piece of the new way stays out of the zone and its margin.
        let mut all = vec![[0.0, 50.0]];
        all.extend(way.iter().copied());
        all.push([100.0, 50.0]);
        for w in all.windows(2) {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let p = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
                // The distance from the clamp's square: the tool's radius (3) at least.
                let away = ((p[0] - 50.0).abs() - 10.0).max(0.0).hypot(((p[1] - 52.0).abs() - 10.0).max(0.0));
                assert!(away > 2.99, "{p:?} is {away} from the clamp");
            }
        }
        // A way that misses it stays straight.
        assert!(way_round([0.0, 0.0], [100.0, 0.0], &loops).is_empty());
    }

    #[test]
    fn only_fast_moves_are_sent_round_and_at_the_higher_end() {
        let loops = grown(&[square([50.0, 50.0], 5.0)], 1.0);
        let m = |x: f64, y: f64, z: f64, rapid: bool| Move { p: [x, y, z], rapid, join: false };
        let moves = vec![m(0.0, 50.0, 5.0, true), m(100.0, 50.0, 8.0, true), m(100.0, 60.0, -1.0, false), m(0.0, 60.0, -1.0, false)];
        let out = detour(&moves, &loops);
        assert!(out.len() > moves.len(), "the fast move went round");
        let added: Vec<&Move> = out.iter().filter(|o| !moves.contains(o)).collect();
        assert!(added.iter().all(|o| o.rapid && o.p[2] == 8.0));
        // Cutting moves are left as they are; one inside a zone is counted.
        assert_eq!(cuts_inside(&moves, &[square([50.0, 50.0], 5.0)]), 0);
        assert_eq!(cuts_inside(&[m(50.0, 50.0, -1.0, false)], &[square([50.0, 50.0], 5.0)]), 1);
    }
}
