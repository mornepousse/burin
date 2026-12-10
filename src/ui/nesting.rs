//! Nesting: laying the chosen parts out on the sheet, or in an outline, with the least waste.

use crate::app::{App, Datum, LeftForm, Units, Vector, Xform, XformForm};
use crate::edit::Block;
use crate::geom::{self, Path, P};
use crate::nest::{
    self, box_fits_in, hole_spot, search_step, sort_tallest_first, turned, BoxPart, Settings, Shape, ShapeLaid, Sheet, INCH_PER_MM,
    MOST_FILL, NO_TURN, RESOLUTION_MM,
};

/// The sheet nesting lays the parts out on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnSheet {
    /// The one showing.
    #[default]
    Shown,
    Number(usize),
    New,
}

/// Where nesting lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Where {
    pub sheet: OnSheet,
    /// Keeps clear of the shapes that are on the sheet already.
    pub around: bool,
    /// The 3D shapes a part holds, and what's drawn on the other face of it, go along with it.
    pub along: bool,
}

impl Default for Where {
    fn default() -> Self {
        Where { sheet: OnSheet::Shown, around: false, along: true }
    }
}

/// The sheet being filled: which of the job's, and its room.
struct Space {
    sheet: usize,
    room: Sheet,
}

/// What goes along with a part: the 3D shapes over it, and the shapes on the job's other face.
#[derive(Clone, Debug, Default)]
struct Company {
    /// By a part's first shape.
    by_part: std::collections::HashMap<u64, (Vec<usize>, Vec<u64>)>,
}

impl Company {
    fn of(&self, ids: &[u64]) -> (Vec<usize>, Vec<u64>) {
        ids.iter().find_map(|id| self.by_part.get(id)).cloned().unwrap_or_default()
    }
}

/// The corner of the sheet nesting starts in, from the form's anchor: whether it is a right one,
/// and whether a top one.
fn start_corner(anchor: Datum) -> (bool, bool) {
    match anchor {
        Datum::BottomRight => (true, false),
        Datum::TopLeft => (false, true),
        Datum::TopRight => (true, true),
        _ => (false, false),
    }
}

/// What a nesting run is told besides the parts: the sheet, the outline to nest in when one was
/// chosen, what fills the room left, and the form's settings.
struct NestJob<'a> {
    space: &'a Space,
    outline: Option<&'a Path>,
    fill: &'a [u64],
    set: Settings,
}

/// The form's settings as the nester takes them, with its `resolution`.
fn nest_settings(f: &XformForm, resolution: f64) -> Settings {
    let (from_right, from_top) = start_corner(f.anchor);
    Settings {
        border: nest_value(f.border),
        clear: nest_value(f.tool_dia) + nest_value(f.clearance),
        from_right,
        from_top,
        along_x: f.along_x,
        turn_step: if f.nest_turn { nest_value(f.nest_step) } else { 0.0 },
        mirror: f.nest_mirror,
        part_in_part: f.part_in_part,
        resolution,
    }
}

/// Whether a part is one that fills the room left, the ones in `fill`.
fn fills_room(fill: &[u64], ids: &[u64]) -> bool {
    ids.iter().any(|id| fill.contains(id))
}

/// What nesting would lay out, as `nest_parts` finds it.
#[derive(Default)]
pub(crate) struct NestParts {
    pub parts: usize,
    pub left_out: usize,
    pub outlines: Vec<Path>,
    pub holes: Vec<Path>,
    /// The outline to nest in, when one was chosen.
    pub sheet: Option<Vec<Path>>,
}

impl App {
    /// Makes the extra copies the chosen parts ask for (their nesting copies), so they're laid
    /// out with the rest, and adds them to the selection. A piece is copied whole, as a new
    /// piece. The counts go back to one once the copies are made, so nesting again doesn't
    /// multiply them.
    fn make_nest_copies(&mut self, boundary: Option<u64>, company: &mut Company) {
        let items: Vec<Vector> = self.selection_in_click_order().into_iter().filter(|v| Some(v.id) != boundary).collect();
        for b in self.blocks(&items, None) {
            let copies = b.ids.iter().filter_map(|id| self.doc.nest_copies.get(id)).copied().max().unwrap_or(1);
            for id in &b.ids {
                self.doc.nest_copies.remove(id);
            }
            for _ in 1..copies {
                self.copy_part(&b.ids, company);
            }
        }
    }

    /// Copies a part where it is, with what goes along with it, and adds the copy to the selection:
    /// its shapes.
    fn copy_part(&mut self, ids: &[u64], company: &mut Company) -> Vec<u64> {
        let originals: Vec<Vector> = self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).cloned().collect();
        let piece = originals.iter().find_map(|v| v.piece).map(|_| self.doc.new_id());
        let mut made = Vec::new();
        for mut v in originals {
            v.id = self.doc.new_id();
            if v.piece.is_some() {
                v.piece = piece;
            }
            made.push(v.id);
            self.doc.vectors.push(v);
        }
        self.selected.extend(&made);
        let (comps, others) = company.of(ids);
        if let Some(first) = made.first() {
            let mut along: (Vec<usize>, Vec<u64>) = Default::default();
            for c in comps {
                along.0.push(self.doc.components.len());
                self.doc.components.push(self.doc.components[c].clone());
            }
            for mut v in self.doc.vectors.iter().filter(|v| others.contains(&v.id)).cloned().collect::<Vec<_>>() {
                v.id = self.doc.new_id();
                along.1.push(v.id);
                self.doc.vectors.push(v);
            }
            company.by_part.insert(*first, along);
        }
        made
    }

    /// What goes along with each part: the 3D shapes wholly over it, and the shapes wholly over it
    /// on the other face of a two-sided job.
    fn nest_company(&self, parts: &[Block], f: &XformForm) -> Company {
        let mut out = Company::default();
        if !f.nest.along {
            return out;
        }
        // The smallest part that holds a box: a part may lie in another's hole.
        let holder = |lo: P, hi: P| {
            let e = 1e-6 * (hi[0] - lo[0] + hi[1] - lo[1]);
            parts
                .iter()
                .filter(|b| lo[0] >= b.lo[0] - e && lo[1] >= b.lo[1] - e && hi[0] <= b.hi[0] + e && hi[1] <= b.hi[1] + e)
                .min_by(|a, b| {
                    let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
                    area(a).total_cmp(&area(b))
                })
                .and_then(|b| b.ids.first().copied())
        };
        for (i, c) in self.doc.components.iter().enumerate().filter(|(_, c)| !c.whole) {
            if let Some(id) = geom::bbox(&c.paths).and_then(|(lo, hi)| holder(lo, hi)) {
                out.by_part.entry(id).or_default().0.push(i);
            }
        }
        if self.doc.job.two_sided {
            let chosen: Vec<u64> = parts.iter().flat_map(|b| b.ids.iter().copied()).collect();
            let other = |v: &&Vector| v.sheet == self.doc.active_sheet && v.face != self.doc.active_face && !chosen.contains(&v.id);
            for v in self.doc.vectors.iter().filter(other) {
                let Some((lo, hi)) = geom::bbox(&v.paths) else { continue };
                let (a, b) = (self.through(lo), self.through(hi));
                let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                if let Some(id) = holder(lo, hi) {
                    out.by_part.entry(id).or_default().1.push(v.id);
                }
            }
        }
        out
    }

    /// Moves a part, and what goes along with it.
    fn shift_part(&mut self, ids: &[u64], company: &Company, dx: f64, dy: f64) {
        self.translate_ids(ids, dx, dy);
        let (comps, others) = company.of(ids);
        for c in comps {
            crate::modeltools::shift_component(&mut self.doc.components[c], [dx, dy]);
            self.model_dirty = true;
        }
        let (ox, oy) = if self.doc.job.flip_around_y { (-dx, dy) } else { (dx, -dy) };
        self.translate_ids(&others, ox, oy);
    }

    /// Turns a part, and what goes along with it.
    fn turn_part(&mut self, ids: &[u64], company: &Company, f: impl Fn(P) -> P) {
        let keep = std::mem::replace(&mut self.selected, ids.to_vec());
        self.map_selected(&f);
        let (comps, others) = company.of(ids);
        for c in comps {
            for p in self.doc.components[c].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            self.model_dirty = true;
        }
        self.selected = others;
        let (w, h, around_y) = (self.doc.job.width, self.doc.job.height, self.doc.job.flip_around_y);
        let through = move |p: P| if around_y { [w - p[0], p[1]] } else { [p[0], h - p[1]] };
        self.map_selected(|p| through(f(through(p))));
        self.selected = keep;
    }

    /// Whether a part may be turned: not with a 3D shape made from a picture or a model, whose
    /// heights only go straight along the sheet.
    fn may_turn(&self, ids: &[u64], company: &Company) -> bool {
        company.of(ids).0.iter().all(|c| self.doc.components[*c].surface.is_none())
    }

    /// The sheet the form asks to fill, made if it's a new one, and what's on it besides `parts`.
    fn nest_space(&mut self, f: &XformForm, parts: &[u64]) -> Space {
        self.doc.keep_active_job();
        let sheet = match f.nest.sheet {
            OnSheet::Number(k) if k < self.doc.sheet_count() => k,
            OnSheet::New if self.doc.sheet_count() < u8::MAX as usize => {
                self.doc.extra_sheets += 1;
                self.doc.sheet_jobs.push(self.doc.job.clone());
                self.doc.sheet_count() - 1
            }
            _ => self.doc.active_sheet as usize,
        };
        let there = if f.nest.around {
            let mut there = Vec::new();
            for v in &self.doc.vectors {
                let same_face = !self.doc.job.two_sided || v.face == self.doc.active_face;
                if v.sheet as usize == sheet && same_face && !parts.contains(&v.id) && !v.construction {
                    there.extend(v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned());
                }
            }
            there
        } else {
            Vec::new()
        };
        let job = self.doc.sheet_job(sheet);
        Space { sheet, room: Sheet { w: job.width, h: job.height, there } }
    }

    /// Puts the parts on their sheets: `landed` says each one's, 0 for the sheet being filled and
    /// the others new ones after the job's last.
    fn put_on_sheets(&mut self, landed: &[(Vec<u64>, usize)], space: &Space, company: &Company) {
        let first_new = self.doc.sheet_count();
        let more = landed.iter().map(|l| l.1).max().unwrap_or(0);
        for _ in 0..more {
            if self.doc.sheet_count() < u8::MAX as usize {
                self.doc.extra_sheets += 1;
                self.doc.sheet_jobs.push(self.doc.sheet_job(space.sheet).clone());
            }
        }
        let last = self.doc.sheet_count() - 1;
        for (ids, s) in landed {
            let sheet = if *s == 0 { space.sheet } else { (first_new + s - 1).min(last) };
            let others = company.of(ids).1;
            if sheet != self.doc.active_sheet as usize && !others.is_empty() {
                // The other face of a sheet of another size lies elsewhere.
                let (job, to) = (&self.doc.job, self.doc.sheet_job(sheet));
                let (dx, dy) = if job.flip_around_y { (to.width - job.width, 0.0) } else { (0.0, to.height - job.height) };
                self.translate_ids(&others, dx, dy);
            }
            for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id) || others.contains(&v.id)) {
                v.sheet = sheet as u8;
            }
        }
        let away: Vec<u64> = landed.iter().filter(|(_, s)| *s > 0).flat_map(|(ids, _)| ids.iter().copied()).collect();
        self.selected.retain(|id| !away.contains(id));
        if space.sheet != self.doc.active_sheet as usize {
            let chosen = std::mem::take(&mut self.selected);
            self.show_sheet(space.sheet);
            let here: Vec<u64> = self.doc.vectors.iter().filter(|v| v.sheet as usize == space.sheet).map(|v| v.id).collect();
            self.selected = chosen.into_iter().filter(|id| here.contains(id)).collect();
        }
        self.dirty = true;
    }

    /// The parts as nesting by shape takes them: each one's closed outlines, whether it may turn, and
    /// whether it fills the room left.
    fn nest_shapes(&self, parts: &[Vec<u64>], fill: &[u64], company: &Company) -> Vec<Shape> {
        let shape = |ids: &Vec<u64>| {
            let outlines: Vec<Path> = self
                .doc
                .vectors
                .iter()
                .filter(|v| ids.contains(&v.id))
                .flat_map(|v| v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned())
                .collect();
            Shape { outlines, may_turn: self.may_turn(ids, company), fills: fills_room(fill, ids) }
        };
        parts.iter().map(shape).collect()
    }

    /// Puts a part down at each of its places, the first for itself and the others for copies of
    /// it, turned and mirrored as each place says. Says where each went: its shapes and its sheet.
    fn put_by_shape(&mut self, ids: &[u64], laid: &ShapeLaid, company: &mut Company) -> Vec<(Vec<u64>, usize)> {
        let mut landed = Vec::new();
        let centre = laid.centre;
        // The copies first, while the part is still as it was.
        for (k, place) in laid.places.iter().enumerate().rev() {
            let ids = if k > 0 { self.copy_part(ids, company) } else { ids.to_vec() };
            // Turn and mirror the part as chosen, then move it into place.
            let sc = place.turn.to_radians().sin_cos();
            let flip = place.flip;
            if flip || place.turn != 0.0 {
                self.turn_part(&ids, company, |p| turned(p, centre, flip, sc));
            }
            self.shift_part(&ids, company, place.shift[0], place.shift[1]);
            landed.push((ids, place.sheet));
        }
        landed
    }

    /// Nests by true shape (see `nest::by_shape`): the parts go where it says, a part with no room
    /// left on a new sheet (or, in an outline, it stays where it was).
    fn nest_by_shape(&mut self, parts: Vec<Vec<u64>>, job: &NestJob, company: &mut Company) {
        let shapes = self.nest_shapes(&parts, job.fill, company);
        let found = nest::by_shape(&shapes, &job.space.room, job.outline, &job.set);
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        for laid in &found.laid {
            landed.extend(self.put_by_shape(&parts[laid.part], laid, company));
        }
        self.put_on_sheets(&landed, job.space, company);
        let (placed, left, used) = (landed.len(), found.left_out, found.sheets);
        self.status = if left > 0 {
            tf!("Nested {placed} parts by shape; {left} didn't fit.")
        } else if used > 1 {
            tf!("Nested {placed} parts by shape on {used} sheets.")
        } else {
            tf!("Nested {placed} parts by shape.")
        };
    }

    /// The nester's resolution, in the job's units.
    fn nest_resolution(&self) -> f64 {
        if self.doc.job.units == Units::Mm {
            RESOLUTION_MM
        } else {
            RESOLUTION_MM * INCH_PER_MM
        }
    }

    /// Fills a chosen outline instead of the sheet: biggest parts first, each at the first place
    /// from the chosen corner where its box, kept the border gap from the outline and the tool's
    /// gap from the parts already in, fits wholly inside. Places are tried at the nester's
    /// resolution, coarser only for a very big outline. Parts that don't fit stay where they were.
    fn nest_in_outline(&mut self, mut sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let (fill, border, clear, along_x) = (job.fill, job.set.border, job.set.clear, job.set.along_x);
        let Some(outline) = job.outline else { return };
        let Some((ol, oh)) = geom::bbox(std::slice::from_ref(outline)) else { return };
        let step = search_step(ol, oh, job.set.resolution);
        let mut by_area: Vec<usize> = (0..sized.len()).collect();
        by_area.sort_by(|a, b| {
            let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
            let last = |x: &Block| fills_room(fill, &x.ids);
            last(&sized[*a]).cmp(&last(&sized[*b])).then(area(&sized[*b]).total_cmp(&area(&sized[*a])))
        });
        let (from_right, from_top) = (job.set.from_right, job.set.from_top);
        let mut taken: Vec<(P, P)> = Vec::new();
        let (mut placed, mut left) = (0, 0);
        for i in by_area {
            let Block { ids, lo, hi } = std::mem::replace(&mut sized[i], Block { ids: Vec::new(), lo: [0.0; 2], hi: [0.0; 2] });
            let (bw, bh) = (hi[0] - lo[0], hi[1] - lo[1]);
            let (nx, ny) = (((oh[0] - ol[0] - bw) / step).floor().max(-1.0) as i64, ((oh[1] - ol[1] - bh) / step).floor().max(-1.0) as i64);
            let at = |ix: i64, iy: i64| {
                let x = if from_right { oh[0] - bw - ix as f64 * step } else { ol[0] + ix as f64 * step };
                let y = if from_top { oh[1] - bh - iy as f64 * step } else { ol[1] + iy as f64 * step };
                [x, y]
            };
            let fits = |p: P, taken: &[(P, P)]| {
                let (a, b) = (p, [p[0] + bw, p[1] + bh]);
                taken.iter().all(|(c, d)| b[0] + clear <= c[0] || a[0] >= d[0] + clear || b[1] + clear <= c[1] || a[1] >= d[1] + clear)
                    && box_fits_in(outline, a, b, border)
            };
            let filling = fills_room(fill, &ids);
            // Rows along the nesting direction, from the chosen corner; copies that fill the room
            // left go on from where the one before went.
            let (outer_n, inner_n) = if along_x { (ny, nx) } else { (nx, ny) };
            let (mut outer, mut inner, mut count) = (0, 0, 0);
            'search: while outer <= outer_n {
                while inner <= inner_n {
                    let p = if along_x { at(inner, outer) } else { at(outer, inner) };
                    if fits(p, &taken) {
                        let ids = if count > 0 { self.copy_part(&ids, company) } else { ids.clone() };
                        // A copy starts from where the part was put, with nothing in its holes.
                        let from = if count > 0 { taken[taken.len() - count].0 } else { lo };
                        let (dx, dy) = (p[0] - from[0], p[1] - from[1]);
                        self.shift_part(&ids, company, dx, dy);
                        if count == 0 {
                            for (gids, _) in guests.iter().filter(|(_, h)| *h == i) {
                                self.shift_part(gids, company, dx, dy);
                                placed += 1;
                            }
                        }
                        taken.push((p, [p[0] + bw, p[1] + bh]));
                        placed += 1;
                        count += 1;
                        if !filling || count >= MOST_FILL {
                            break 'search;
                        }
                    }
                    inner += 1;
                }
                inner = 0;
                outer += 1;
            }
            if count == 0 {
                left += 1;
            }
        }
        self.status = if left > 0 {
            tf!("Nested {placed} parts in the outline; {left} didn't fit.")
        } else {
            tf!("Nested {placed} parts in the outline.")
        };
    }

    /// Turns each part, in steps of the form's angle, to the turn that makes its row shallowest
    /// while it still fits across the sheet (the smallest box when no turn fits).
    fn turn_parts_to_nest(&mut self, items: &[Vector], f: &XformForm, space: &Space, company: &Company) {
        let border = nest_value(f.border);
        let (w, h) = (space.room.w - 2.0 * border, space.room.h - 2.0 * border);
        let (primary, secondary) = if f.along_x { (w, h) } else { (h, w) };
        // Each part gets the form's step when turning is on and the step is above 0, otherwise a
        // full turn (360), which is no turning.
        let step = nest_value(f.nest_step);
        let step = if step > 0.0 { step } else { NO_TURN };
        // Turns half a turn apart give the same box, so the first half turn is enough.
        let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < (NO_TURN / 2.0).max(step) - crate::geom::SAME).collect();
        for Block { ids, lo, hi } in self.blocks(items, None) {
            // Open lines are never parts, so they aren't turned either.
            if !self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
                continue;
            }
            if !self.may_turn(&ids, company) {
                continue;
            }
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let pts: Vec<P> = self
                .doc
                .vectors
                .iter()
                .filter(|v| ids.contains(&v.id))
                .flat_map(|v| v.paths.iter().flat_map(|p| p.pts.iter().copied()))
                .collect();
            let size = |a: f64| {
                let (s, k) = a.to_radians().sin_cos();
                let (mut l, mut g) = ([f64::MAX; 2], [f64::MIN; 2]);
                for p in &pts {
                    let (x, y) = (p[0] - c[0], p[1] - c[1]);
                    let q = [x * k - y * s, x * s + y * k];
                    l = [l[0].min(q[0]), l[1].min(q[1])];
                    g = [g[0].max(q[0]), g[1].max(q[1])];
                }
                let (bw, bh) = (g[0] - l[0], g[1] - l[1]);
                if f.along_x {
                    (bw, bh)
                } else {
                    (bh, bw)
                }
            };
            let fits = |a: &f64| {
                let (run, depth) = size(*a);
                run <= primary + crate::geom::SAME && depth <= secondary + crate::geom::SAME
            };
            let best =
                turns.iter().copied().filter(fits).min_by(|a, b| size(*a).1.total_cmp(&size(*b).1).then(a.total_cmp(b))).or_else(|| {
                    turns.iter().copied().min_by(|a, b| {
                        let (ra, da) = size(*a);
                        let (rb, db) = size(*b);
                        (ra * da).total_cmp(&(rb * db))
                    })
                });
            let Some(a) = best.filter(|a| a.abs() > crate::geom::SAME) else { continue };
            let (s, k) = a.to_radians().sin_cos();
            self.turn_part(&ids, company, |p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
        }
    }

    /// What nesting would lay out, for showing before it's done: each part's outlines and its holes,
    /// and how many chosen shapes hold nothing closed.
    pub(crate) fn nest_parts(&self) -> NestParts {
        let mut out = NestParts::default();
        let LeftForm::Xform(f) = &self.left else { return out };
        if f.kind != Xform::Nest {
            return out;
        }
        let mut items = self.selection_in_click_order();
        if f.into_boundary {
            out.sheet = items.pop().map(|v| v.paths);
        }
        for b in self.blocks(&items, None) {
            let shapes = self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id));
            let closed: Vec<&Path> = shapes.flat_map(|v| v.paths.iter()).filter(|p| p.closed && p.pts.len() > 2).collect();
            if closed.is_empty() {
                out.left_out += 1;
                continue;
            }
            out.parts += 1;
            let boxes: Vec<Option<(P, P)>> = closed.iter().map(|p| geom::bbox(std::slice::from_ref(*p))).collect();
            for (k, p) in closed.iter().enumerate() {
                // Inside an odd number of the others, it's a hole.
                let at = p.pts[0];
                let around = closed.iter().enumerate().filter(|(o, q)| {
                    let near = |(lo, hi): (P, P)| at[0] >= lo[0] && at[0] <= hi[0] && at[1] >= lo[1] && at[1] <= hi[1];
                    *o != k && boxes[*o].is_some_and(near) && geom::inside_even_odd(std::iter::once(**q), at)
                });
                if around.count() % 2 == 1 {
                    out.holes.push((*p).clone());
                } else {
                    out.outlines.push((*p).clone());
                }
            }
        }
        out
    }

    /// With "Last vector is nest boundary", the last shape chosen is the outline to fill: gives its
    /// id and its first closed path. Without the option, there is none. A boundary that can't be
    /// nested in says so in the status and gives `Err`.
    fn nest_boundary(&mut self, f: &XformForm, items: &[Vector]) -> Result<Option<(u64, Path)>, ()> {
        if !f.into_boundary {
            return Ok(None);
        }
        // A boundary with an open line in it is refused (string 1086).
        if items.last().is_some_and(|v| v.paths.iter().any(|p| !p.closed)) {
            self.status = crate::i18n::tr("Invalid boundary for nesting: the boundary contains open lines.").into();
            return Err(());
        }
        match items.last().and_then(|v| v.paths.iter().find(|p| p.closed).cloned().map(|p| (v.id, p))) {
            Some(b) if items.len() > 1 => Ok(Some(b)),
            _ => {
                self.status = crate::i18n::tr("Select the parts, then the closed outline to nest them in, last.").into();
                Err(())
            }
        }
    }

    /// The sheet to nest on: the one showing for an outline chosen to nest in, else the form's.
    fn nest_sheet(&mut self, f: &XformForm, boundary: Option<u64>) -> Space {
        if boundary.is_some() {
            let job = &self.doc.job;
            Space { sheet: self.doc.active_sheet as usize, room: Sheet { w: job.width, h: job.height, there: Vec::new() } }
        } else {
            let chosen: Vec<Vector> = self.selection_in_click_order();
            let parts: Vec<u64> = self.blocks(&chosen, None).into_iter().flat_map(|b| b.ids).collect();
            self.nest_space(f, &parts)
        }
    }

    /// The shapes to nest, in the order they were chosen, without the outline to nest in, after
    /// the turn each part gets in the rows (when turning is on, and not by shape).
    fn nest_items(&mut self, f: &XformForm, boundary: Option<u64>, space: &Space, company: &Company) -> Vec<Vector> {
        let keep_selection = self.selected.clone();
        self.selected.retain(|id| Some(*id) != boundary);
        let items = self.selection_in_click_order();
        if f.nest_turn && !f.by_shape {
            self.turn_parts_to_nest(&items, f, space, company);
        }
        let items = self.selection_in_click_order();
        self.selected = keep_selection;
        items
    }

    /// The parts of these shapes. Only closed outlines make parts (a contour that is closed and
    /// not empty); open lines stay where they are.
    fn nest_blocks(&self, items: &[Vector]) -> Vec<Block> {
        let mut sized = self.blocks(items, None);
        sized.retain(|b| {
            self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2))
        });
        sized
    }

    /// The closed outlines of a part inside its biggest: its holes.
    fn holes_of(&self, ids: &[u64]) -> Vec<Path> {
        let paths: Vec<Path> =
            self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned()).collect();
        let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
        let Some(outer) = paths.iter().map(size).fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.max(s)))) else {
            return Vec::new();
        };
        paths.into_iter().filter(|p| size(p) < outer).collect()
    }

    /// Part in part: smaller parts go into the holes of bigger ones first, where they stay as
    /// their host moves. Gives the parts left to lay out, tallest first, and the guests, each
    /// with the place of its host among them.
    fn nest_guests(&mut self, mut sized: Vec<Block>, job: &NestJob, company: &Company) -> (Vec<Block>, Vec<(Vec<u64>, usize)>) {
        let (along_x, clear, resolution) = (job.set.along_x, job.set.clear, job.set.resolution);
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        sized.sort_by(|a, b| {
            let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
            area(b).total_cmp(&area(a))
        });
        let hole_lists: Vec<Vec<Path>> = sized.iter().map(|b| self.holes_of(&b.ids)).collect();
        let mut taken: Vec<Vec<(P, P)>> = vec![Vec::new(); sized.len()];
        let mut is_guest = vec![false; sized.len()];
        // The nester works at a resolution of 0.5 mm; positions in a hole are tried that far apart, coarser only for a
        // very big hole.
        for g in 1..sized.len() {
            // What fills the room left has nothing to do in a hole.
            if fills_room(job.fill, &sized[g].ids) {
                continue;
            }
            let (glo, ghi) = (sized[g].lo, sized[g].hi);
            let size = (ghi[0] - glo[0], ghi[1] - glo[1]);
            let spot = (0..g)
                .filter(|h| !is_guest[*h])
                .find_map(|h| hole_lists[h].iter().find_map(|hole| hole_spot(hole, &taken[h], size, clear, resolution)).map(|at| (h, at)));
            if let Some((h, [x, y])) = spot {
                let ids = sized[g].ids.clone();
                self.shift_part(&ids, company, x - glo[0], y - glo[1]);
                taken[h].push(([x, y], [x + size.0, y + size.1]));
                is_guest[g] = true;
                guests.push((ids, h));
            }
        }
        // The hosts keep their place in the order; guests leave it.
        let host_ids: Vec<Vec<u64>> = sized.iter().map(|b| b.ids.clone()).collect();
        let mut kept = Vec::new();
        for (i, b) in sized.into_iter().enumerate() {
            if !is_guest[i] {
                kept.push(b);
            }
        }
        sized = kept;
        sort_tallest_first(&mut sized, along_x, |b| (b.lo, b.hi));
        // Guests named by their host's shapes, to follow it.
        for (_, h) in guests.iter_mut() {
            let host = &host_ids[*h];
            *h = sized.iter().position(|b| b.ids == *host).unwrap_or(usize::MAX);
        }
        (sized, guests)
    }

    /// Lays the parts out in rows from the chosen corner, around what's on the sheet already (see
    /// `nest::in_rows`). Those with no room go on new sheets, which are made once all are placed.
    fn nest_in_rows(&mut self, sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let parts: Vec<BoxPart> = sized.iter().map(|b| BoxPart { lo: b.lo, hi: b.hi, fills: fills_room(job.fill, &b.ids) }).collect();
        let found = nest::in_rows(&parts, &job.space.room, &job.set);
        let mut placed = 0;
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        for (bi, (Block { ids, lo, .. }, laid)) in sized.iter().zip(&found.laid).enumerate() {
            let (dx, dy) = (laid.to[0] - lo[0], laid.to[1] - lo[1]);
            self.shift_part(ids, company, dx, dy);
            if laid.whole {
                placed += 1;
            }
            // The parts in its holes come along, onto its sheet.
            for (gids, _) in guests.iter().filter(|(_, h)| *h == bi) {
                self.shift_part(gids, company, dx, dy);
                placed += 1;
                landed.push((gids.clone(), laid.on));
            }
            landed.push((ids.clone(), laid.on));
        }
        // The room left on the sheets is filled with copies of the parts that ask for it.
        for copy in &found.copies {
            let at = found.laid[copy.part].to;
            let made = self.copy_part(&sized[copy.part].ids, company);
            self.shift_part(&made, company, copy.to[0] - at[0], copy.to[1] - at[1]);
            landed.push((made, copy.sheet));
        }
        placed += found.copies.len();
        let sheets = landed.iter().map(|l| l.1).max().unwrap_or(0) + 1;
        self.put_on_sheets(&landed, job.space, company);
        self.status = if sheets > 1 {
            tf!("Nested {placed} parts on {sheets} sheets.")
        } else if found.over {
            tf!("Nested {placed} parts, but they run past the sheet.")
        } else {
            tf!("Nested {placed} parts.")
        };
    }

    /// Lays the selected parts out in rows from the chosen corner. Parts that don't fit go onto
    /// new sheets after the others, laid out the same way: a sheet is
    /// offered to the nester up to 999 times, then each part moves to the sheet it landed on and
    /// the sheets that are needed are made.
    pub(crate) fn nest_selected(&mut self, f: &XformForm) {
        let items = self.selection_in_click_order();
        if items.is_empty() {
            return;
        }
        let Ok(boundary) = self.nest_boundary(f, &items) else { return };
        self.checkpoint();
        let bid = boundary.as_ref().map(|b| b.0);
        // What fills the room left; asked for once.
        let fill: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.nest_fill.remove(id) && Some(*id) != bid).collect();
        let parts: Vec<Vector> = items.into_iter().filter(|v| Some(v.id) != bid).collect();
        if !parts.iter().any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let mut company = self.nest_company(&self.blocks(&parts, None), f);
        self.make_nest_copies(bid, &mut company);
        // An outline chosen to nest in is on the sheet showing.
        let space = self.nest_sheet(f, bid);
        let items = self.nest_items(f, bid, &space, &company);
        let mut sized = self.nest_blocks(&items);
        if sized.is_empty() {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let set = nest_settings(f, self.nest_resolution());
        let job = NestJob { space: &space, outline: boundary.as_ref().map(|b| &b.1), fill: &fill, set };
        if f.by_shape {
            let parts: Vec<Vec<u64>> = sized.into_iter().map(|b| b.ids).collect();
            self.nest_by_shape(parts, &job, &mut company);
            return;
        }
        sort_tallest_first(&mut sized, f.along_x, |b| (b.lo, b.hi));
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        if f.part_in_part {
            (sized, guests) = self.nest_guests(sized, &job, &company);
        }
        if job.outline.is_some() {
            self.nest_in_outline(sized, &guests, &job, &mut company);
            return;
        }
        self.nest_in_rows(sized, &guests, &job, &mut company);
    }
}

impl App {
    /// The parts nesting would lay out, and their holes, while its form is open.
    pub(crate) fn paint_nest_parts(&self, painter: &egui::Painter) {
        let found = self.nest_parts();
        let draw = |paths: &[Path], colour: egui::Color32| {
            for p in paths {
                let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                line.push(line[0]);
                painter.add(egui::Shape::line(line, egui::Stroke::new(2.5, colour)));
            }
        };
        draw(&found.outlines, crate::theme::ACCENT);
        draw(&found.holes, crate::theme::NEST_HOLE);
        for p in found.sheet.iter().flatten().filter(|p| p.pts.len() > 1) {
            let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
            line.push(line[0]);
            let stroke = egui::Stroke::new(2.5, crate::theme::MUTED());
            painter.extend(crate::canvas::dashed_within(&line, stroke, 8.0, 5.0, painter.clip_rect()));
        }
    }
}

/// A nesting setting as the form reads it back: anything at or below 0 becomes 0.
pub fn nest_value(v: f64) -> f64 {
    if v > 0.0 {
        v
    } else {
        0.0
    }
}

/// The turn step the nest form starts with, 45 degrees, with turning and part in part ticked,
/// before the saved values are read.
pub const NEST_FORM_STEP: f64 = 45.0;
