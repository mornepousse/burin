//! Nesting: laying the chosen parts out on the sheet, or in an outline, with the least waste.

use crate::app::{App, Datum, Units, Vector, XformForm};
use crate::edit::Block;
use crate::geom::{self, Path, P};

impl App {
    /// Makes the extra copies the chosen parts ask for (their nesting copies), so they're laid
    /// out with the rest, and adds them to the selection. A piece is copied whole, as a new
    /// piece. The counts go back to one once the copies are made, so nesting again doesn't
    /// multiply them.
    fn make_nest_copies(&mut self, boundary: Option<u64>) {
        let items: Vec<Vector> = self.selection_in_click_order().into_iter().filter(|v| Some(v.id) != boundary).collect();
        for b in self.blocks(&items, None) {
            let copies = b.ids.iter().filter_map(|id| self.doc.nest_copies.get(id)).copied().max().unwrap_or(1);
            for id in &b.ids {
                self.doc.nest_copies.remove(id);
            }
            for _ in 1..copies {
                let originals: Vec<Vector> = self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).cloned().collect();
                let piece = originals.iter().find_map(|v| v.piece).map(|_| self.doc.new_id());
                for mut v in originals {
                    v.id = self.doc.new_id();
                    if v.piece.is_some() {
                        v.piece = piece;
                    }
                    self.selected.push(v.id);
                    self.doc.vectors.push(v);
                }
            }
        }
    }

    /// Nests by true shape. The sheet (or the chosen outline) and each part are drawn on a grid of
    /// cells, about 200 across the sheet; a part's cells are those its material touches, grown by
    /// half the tool's gap, so two parts never come closer than the gap. Biggest parts first, each
    /// in every allowed turn (and mirrored, if asked) goes to the first free place from the chosen
    /// corner, in rows along the chosen direction; the turn that lands earliest wins. With part in
    /// part, holes stay free for smaller parts; without, a part is filled in. A part with no room
    /// left starts a new sheet (or, in an outline, stays where it was).
    fn nest_by_shape(&mut self, parts: Vec<Vec<u64>>, f: &XformForm, outline: Option<&Path>, border: f64, clear: f64) {
        let (jw, jh) = (self.doc.job.width, self.doc.job.height);
        let (area_lo, area_hi) = match outline.and_then(|o| geom::bbox(std::slice::from_ref(o))) {
            Some(b) => b,
            None => ([0.0, 0.0], [jw, jh]),
        };
        let span = (area_hi[0] - area_lo[0]).max(area_hi[1] - area_lo[1]);
        let cell = (span / NEST_SHAPE_CELLS).max(1e-4);
        let (nx, ny) = (((area_hi[0] - area_lo[0]) / cell).ceil() as usize + 1, ((area_hi[1] - area_lo[1]) / cell).ceil() as usize + 1);
        let words = nx.div_ceil(64);
        let reach = cell * std::f64::consts::FRAC_1_SQRT_2;
        let pad = clear / 2.0;
        let seg_dist = |p: P, a: P, b: P| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx * dx + dy * dy;
            let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
            (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
        };
        // Cells that can't be used: outside the sheet's border, or outside the outline.
        let blank = |outline: Option<&Path>| -> Vec<Vec<u64>> {
            let mut rows = vec![vec![0u64; words]; ny];
            for (iy, row) in rows.iter_mut().enumerate() {
                for ix in 0..nx {
                    let c = [area_lo[0] + (ix as f64 + 0.5) * cell, area_lo[1] + (iy as f64 + 0.5) * cell];
                    let bad = match outline {
                        Some(o) => {
                            !geom::inside_even_odd(std::iter::once(o), c)
                                || o.segments().any(|(a, b)| seg_dist(c, a, b) <= (border - pad).max(0.0) + reach)
                        }
                        None => c[0] < border + reach || c[1] < border + reach || c[0] > jw - border - reach || c[1] > jh - border - reach,
                    };
                    if bad {
                        row[ix / 64] |= 1 << (ix % 64);
                    }
                }
            }
            rows
        };
        let free = |rows: &[Vec<u64>], y: usize, a: usize, b: usize| -> bool {
            let mut i = a;
            while i < b {
                let (w, bit) = (i / 64, i % 64);
                let n = (64 - bit).min(b - i);
                let mask = if n == 64 { u64::MAX } else { ((1u64 << n) - 1) << bit };
                if rows[y][w] & mask != 0 {
                    return false;
                }
                i += n;
            }
            true
        };
        let fill = |rows: &mut [Vec<u64>], y: usize, a: usize, b: usize| {
            for i in a..b {
                rows[y][i / 64] |= 1 << (i % 64);
            }
        };
        // Each part: its closed outlines, area for the order.
        let mut items: Vec<(Vec<u64>, Vec<Path>, f64)> = parts
            .into_iter()
            .map(|ids| {
                let paths: Vec<Path> = self
                    .doc
                    .vectors
                    .iter()
                    .filter(|v| ids.contains(&v.id))
                    .flat_map(|v| v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned())
                    .collect();
                let area = geom::bbox(&paths).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
                (ids, paths, area)
            })
            .filter(|(_, paths, _)| !paths.is_empty())
            .collect();
        items.sort_by(|a, b| b.2.total_cmp(&a.2));
        let step = nest_value(f.nest_step);
        let step = if f.nest_turn && step > 0.0 { step } else { NEST_NO_TURN };
        let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < NEST_NO_TURN - 1e-9).collect();
        let flips: &[bool] = if f.nest_mirror { &[false, true] } else { &[false] };
        let (from_right, from_top) = match f.anchor {
            Datum::BottomRight => (true, false),
            Datum::TopLeft => (false, true),
            Datum::TopRight => (true, true),
            _ => (false, false),
        };
        let mut sheets: Vec<Vec<Vec<u64>>> = vec![blank(outline)];
        let mut first_new = None;
        let (mut placed, mut left) = (0, 0);
        for (ids, paths, _) in items {
            // A part with no points takes no room.
            let Some((lo, hi)) = geom::bbox(&paths) else { continue };
            let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            // Each way the part may lie: its cells as runs per row, and the transform.
            let mut ways = Vec::new();
            for &turn in &turns {
                for &flip in flips {
                    let (s, k) = turn.to_radians().sin_cos();
                    let map = move |p: P| {
                        let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
                        let (dx, dy) = (x - centre[0], p[1] - centre[1]);
                        [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
                    };
                    let shape: Vec<Path> =
                        paths.iter().map(|p| Path { pts: p.pts.iter().map(|q| map(*q)).collect(), ..p.clone() }).collect();
                    let Some((sl, sh)) = geom::bbox(&shape) else { continue };
                    let origin = [sl[0] - pad - cell, sl[1] - pad - cell];
                    let (pw, ph) = (
                        ((sh[0] - sl[0] + 2.0 * pad) / cell).ceil() as usize + 3,
                        ((sh[1] - sl[1] + 2.0 * pad) / cell).ceil() as usize + 3,
                    );
                    let outer: Vec<&Path> = if f.part_in_part {
                        shape.iter().collect()
                    } else {
                        let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
                        let big = shape.iter().map(size).fold(0.0, f64::max);
                        shape.iter().filter(|p| size(p) >= big).collect()
                    };
                    let mut runs: Vec<(usize, usize, usize)> = Vec::new();
                    for py in 0..ph {
                        let mut start = None;
                        for px in 0..=pw {
                            let on = px < pw && {
                                let c = [origin[0] + (px as f64 + 0.5) * cell, origin[1] + (py as f64 + 0.5) * cell];
                                geom::inside_even_odd(outer.iter().copied(), c)
                                    || shape.iter().any(|p| p.segments().any(|(a, b)| seg_dist(c, a, b) <= pad + reach))
                            };
                            match (on, start) {
                                (true, None) => start = Some(px),
                                (false, Some(a)) => {
                                    runs.push((py, a, px));
                                    start = None;
                                }
                                _ => {}
                            }
                        }
                    }
                    ways.push((turn, flip, origin, pw, ph, runs));
                }
            }
            // The first place for this part on a sheet, over every way it may lie.
            let find = |rows: &[Vec<u64>]| -> Option<(usize, usize, usize)> {
                let mut best: Option<(usize, usize, usize, usize)> = None;
                for (w, (_, _, _, pw, ph, runs)) in ways.iter().enumerate() {
                    if *pw > nx || *ph > ny {
                        continue;
                    }
                    let (mx, my) = (nx - pw, ny - ph);
                    let (outer_n, inner_n) = if f.along_x { (my, mx) } else { (mx, my) };
                    'scan: for o in 0..=outer_n {
                        if best.is_some_and(|b| b.0 < o) {
                            break;
                        }
                        for i in 0..=inner_n {
                            let (ox, oy) = if f.along_x { (i, o) } else { (o, i) };
                            let ox = if from_right { mx - ox } else { ox };
                            let oy = if from_top { my - oy } else { oy };
                            if runs.iter().all(|(y, a, b)| free(rows, oy + y, ox + a, ox + b)) {
                                if best.is_none_or(|b| (o, i) < (b.0, b.1)) {
                                    best = Some((o, i, w, ox * 100_000 + oy));
                                }
                                break 'scan;
                            }
                        }
                    }
                }
                best.map(|(_, _, w, packed)| (w, packed / 100_000, packed % 100_000))
            };
            let mut spot = None;
            for (si, rows) in sheets.iter().enumerate() {
                if let Some(found) = find(rows) {
                    spot = Some((si, found));
                    break;
                }
            }
            if spot.is_none() && outline.is_none() {
                let fresh = blank(None);
                if let Some(found) = find(&fresh) {
                    sheets.push(fresh);
                    spot = Some((sheets.len() - 1, found));
                }
            }
            let Some((si, (w, ox, oy))) = spot else {
                left += 1;
                continue;
            };
            let (turn, flip, origin, _, _, runs) = &ways[w];
            for (y, a, b) in runs {
                fill(&mut sheets[si], oy + y, ox + a, ox + b);
            }
            // Turn and mirror the part as chosen, then move it into place.
            let (s, k) = turn.to_radians().sin_cos();
            let flip = *flip;
            let keep = std::mem::replace(&mut self.selected, ids.clone());
            self.map_selected(|p| {
                let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
                let (dx, dy) = (x - centre[0], p[1] - centre[1]);
                [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
            });
            self.selected = keep;
            let to = [area_lo[0] + ox as f64 * cell, area_lo[1] + oy as f64 * cell];
            self.translate_ids(&ids, to[0] - origin[0], to[1] - origin[1]);
            if si > 0 {
                let base = *first_new.get_or_insert(self.doc.sheet_count());
                let target = (base + si - 1).min(u8::MAX as usize - 1);
                self.doc.extra_sheets = self.doc.extra_sheets.max(target as u8);
                for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
                    v.sheet = target as u8;
                }
                self.selected.retain(|id| !ids.contains(id));
            }
            placed += 1;
        }
        let used = sheets.len();
        self.status = if left > 0 {
            tf!("Nested {placed} parts by shape; {left} didn't fit.")
        } else if used > 1 {
            tf!("Nested {placed} parts by shape on {used} sheets.")
        } else {
            tf!("Nested {placed} parts by shape.")
        };
    }

    /// Fills a chosen outline instead of the sheet: biggest parts first, each at the first place
    /// from the chosen corner where its box, kept the border gap from the outline and the tool's
    /// gap from the parts already in, fits wholly inside. Places are tried at the nester's
    /// resolution, coarser only for a very big outline. Parts that don't fit stay where they were.
    fn nest_in_outline(
        &mut self,
        outline: &Path,
        mut sized: Vec<Block>,
        guests: &[(Vec<u64>, usize)],
        f: &XformForm,
        border: f64,
        clear: f64,
    ) {
        let Some((ol, oh)) = geom::bbox(std::slice::from_ref(outline)) else { return };
        let resolution = if self.doc.job.units == Units::Mm { NEST_RESOLUTION_MM } else { NEST_RESOLUTION_MM * INCH_PER_MM };
        let cells = ((oh[0] - ol[0]) / resolution) * ((oh[1] - ol[1]) / resolution);
        let step = resolution * (cells / 40_000.0).sqrt().max(1.0);
        let order: Vec<usize> = (0..sized.len()).collect();
        let mut by_area = order.clone();
        by_area.sort_by(|a, b| {
            let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
            area(&sized[*b]).total_cmp(&area(&sized[*a]))
        });
        let (from_right, from_top) = match f.anchor {
            Datum::BottomRight => (true, false),
            Datum::TopLeft => (false, true),
            Datum::TopRight => (true, true),
            _ => (false, false),
        };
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
            let mut spot = None;
            // Rows along the nesting direction, from the chosen corner.
            'search: for outer in 0..=(if f.along_x { ny } else { nx }).max(-1) {
                for inner in 0..=(if f.along_x { nx } else { ny }).max(-1) {
                    let p = if f.along_x { at(inner, outer) } else { at(outer, inner) };
                    if fits(p, &taken) {
                        spot = Some(p);
                        break 'search;
                    }
                }
            }
            match spot {
                Some(p) => {
                    let (dx, dy) = (p[0] - lo[0], p[1] - lo[1]);
                    self.translate_ids(&ids, dx, dy);
                    for (gids, _) in guests.iter().filter(|(_, h)| *h == i) {
                        self.translate_ids(gids, dx, dy);
                        placed += 1;
                    }
                    taken.push((p, [p[0] + bw, p[1] + bh]));
                    placed += 1;
                }
                None => left += 1,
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
    fn turn_parts_to_nest(&mut self, items: &[Vector], f: &XformForm) {
        let border = nest_value(f.border);
        let (w, h) = (self.doc.job.width - 2.0 * border, self.doc.job.height - 2.0 * border);
        let (primary, secondary) = if f.along_x { (w, h) } else { (h, w) };
        // Each part gets the form's step when turning is on and the step is above 0, otherwise a
        // full turn (360), which is no turning.
        let step = nest_value(f.nest_step);
        let step = if step > 0.0 { step } else { NEST_NO_TURN };
        // Turns half a turn apart give the same box, so the first half turn is enough.
        let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < (NEST_NO_TURN / 2.0).max(step) - 1e-9).collect();
        for Block { ids, lo, hi } in self.blocks(items, None) {
            // Open lines are never parts, so they aren't turned either.
            if !self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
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
                run <= primary + 1e-9 && depth <= secondary + 1e-9
            };
            let best =
                turns.iter().copied().filter(fits).min_by(|a, b| size(*a).1.total_cmp(&size(*b).1).then(a.total_cmp(b))).or_else(|| {
                    turns.iter().copied().min_by(|a, b| {
                        let (ra, da) = size(*a);
                        let (rb, db) = size(*b);
                        (ra * da).total_cmp(&(rb * db))
                    })
                });
            let Some(a) = best.filter(|a| a.abs() > 1e-9) else { continue };
            let keep = std::mem::replace(&mut self.selected, ids.clone());
            let (s, k) = a.to_radians().sin_cos();
            self.map_selected(|p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
            self.selected = keep;
        }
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
        // With "Last vector is nest boundary", the last shape chosen is the outline to fill.
        // Only shapes on the first sheet are nested.
        if self.doc.active_sheet != 0 {
            self.status = crate::i18n::tr("Only shapes on the first sheet can be nested.").into();
            return;
        }
        // A boundary with an open line in it is refused (string 1086).
        if f.into_boundary && items.last().is_some_and(|v| v.paths.iter().any(|p| !p.closed)) {
            self.status = crate::i18n::tr("Invalid boundary for nesting: the boundary contains open lines.").into();
            return;
        }
        let boundary = if f.into_boundary {
            match items.last().and_then(|v| v.paths.iter().find(|p| p.closed).cloned().map(|p| (v.id, p))) {
                Some(b) if items.len() > 1 => Some(b),
                _ => {
                    self.status = crate::i18n::tr("Select the parts, then the closed outline to nest them in, last.").into();
                    return;
                }
            }
        } else {
            None
        };
        self.checkpoint();
        self.make_nest_copies(boundary.as_ref().map(|b| b.0));
        let keep_selection = self.selected.clone();
        if let Some((bid, _)) = &boundary {
            self.selected.retain(|id| id != bid);
        }
        let items = self.selection_in_click_order();
        if f.nest_turn && !f.by_shape {
            self.turn_parts_to_nest(&items, f);
        }
        let items = self.selection_in_click_order();
        self.selected = keep_selection;
        let nv = nest_value;
        let (border, clear) = (nv(f.border), nv(f.tool_dia) + nv(f.clearance));
        let (w, h) = (self.doc.job.width - 2.0 * border, self.doc.job.height - 2.0 * border);
        let (primary, secondary) = if f.along_x { (w, h) } else { (h, w) };
        let (mut u, mut v, mut row) = (0.0f64, 0.0f64, 0.0f64);
        let mut sheet = 0usize;
        let mut placed = 0;
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        let mut sized = self.blocks(&items, None);
        // Only closed outlines make parts (a contour that is
        // closed and not empty); open lines stay where they are.
        sized.retain(|b| {
            self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2))
        });
        if sized.is_empty() {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        if f.by_shape {
            let parts: Vec<Vec<u64>> = sized.into_iter().map(|b| b.ids).collect();
            self.nest_by_shape(parts, f, boundary.as_ref().map(|b| &b.1), border, clear);
            return;
        }
        sized.sort_by(|a, b| {
            let height = |x: &Block| if f.along_x { x.hi[1] - x.lo[1] } else { x.hi[0] - x.lo[0] };
            height(b).total_cmp(&height(a))
        });
        // Part in part: smaller parts go into the holes of bigger ones first, where they stay as
        // their host moves.
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        if f.part_in_part {
            sized.sort_by(|a, b| {
                let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
                area(b).total_cmp(&area(a))
            });
            let mut taken: Vec<Vec<(P, P)>> = Vec::new();
            let holes_of = |ids: &[u64]| -> Vec<Path> {
                let paths: Vec<Path> = self
                    .doc
                    .vectors
                    .iter()
                    .filter(|v| ids.contains(&v.id))
                    .flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned())
                    .collect();
                let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
                let Some(outer) = paths.iter().map(size).fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.max(s)))) else {
                    return Vec::new();
                };
                paths.into_iter().filter(|p| size(p) < outer).collect()
            };
            let hole_lists: Vec<Vec<Path>> = sized.iter().map(|b| holes_of(&b.ids)).collect();
            for _ in 0..sized.len() {
                taken.push(Vec::new());
            }
            let mut is_guest = vec![false; sized.len()];
            for g in 1..sized.len() {
                let (glo, ghi) = (sized[g].lo, sized[g].hi);
                let (gw, gh) = (ghi[0] - glo[0], ghi[1] - glo[1]);
                // The nester works at a resolution of 0.5 mm; positions in a hole are tried that far apart, coarser only for a
                // very big hole.
                let resolution = if self.doc.job.units == Units::Mm { NEST_RESOLUTION_MM } else { NEST_RESOLUTION_MM * INCH_PER_MM };
                let step_for = |hole: &Path| {
                    let (hl, hh) = geom::bbox(std::slice::from_ref(hole)).unwrap_or(([0.0; 2], [1.0; 2]));
                    let cells = ((hh[0] - hl[0]) / resolution) * ((hh[1] - hl[1]) / resolution);
                    resolution * (cells / 40_000.0).sqrt().max(1.0)
                };
                'hosts: for h in 0..g {
                    if is_guest[h] {
                        continue;
                    }
                    for hole in &hole_lists[h] {
                        let Some((hl, hh)) = geom::bbox(std::slice::from_ref(hole)) else { continue };
                        let step = step_for(hole);
                        let mut y = hl[1] + clear;
                        while y + gh + clear <= hh[1] + 1e-9 {
                            let mut x = hl[0] + clear;
                            while x + gw + clear <= hh[0] + 1e-9 {
                                let (lo, hi) = ([x, y], [x + gw, y + gh]);
                                let free = taken[h].iter().all(|(a, b)| {
                                    hi[0] + clear <= a[0] || lo[0] >= b[0] + clear || hi[1] + clear <= a[1] || lo[1] >= b[1] + clear
                                });
                                if free && box_fits_in(hole, lo, hi, clear) {
                                    let ids = sized[g].ids.clone();
                                    self.translate_ids(&ids, x - glo[0], y - glo[1]);
                                    taken[h].push((lo, hi));
                                    is_guest[g] = true;
                                    guests.push((ids, h));
                                    break 'hosts;
                                }
                                x += step;
                            }
                            y += step;
                        }
                    }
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
            sized.sort_by(|a, b| {
                let height = |x: &Block| if f.along_x { x.hi[1] - x.lo[1] } else { x.hi[0] - x.lo[0] };
                height(b).total_cmp(&height(a))
            });
            // Guests named by their host's shapes, to follow it.
            for (_, h) in guests.iter_mut() {
                let host = &host_ids[*h];
                *h = sized.iter().position(|b| b.ids == *host).unwrap_or(usize::MAX);
            }
        }
        if let Some((_, outline)) = &boundary {
            self.nest_in_outline(outline, sized, &guests, f, border, clear);
            return;
        }
        for (bi, Block { ids, lo, hi }) in sized.into_iter().enumerate() {
            let (bw, bh) = (hi[0] - lo[0], hi[1] - lo[1]);
            let (run, depth) = if f.along_x { (bw, bh) } else { (bh, bw) };
            if u > 0.0 && u + run > primary {
                u = 0.0;
                v += row + clear;
                row = 0.0;
            }
            // No room left on this sheet: start the next one.
            if v > 0.0 && v + depth > secondary {
                sheet += 1;
                u = 0.0;
                v = 0.0;
                row = 0.0;
            }
            let (x, y) = if f.along_x { (u, v) } else { (v, u) };
            // Coordinates from the chosen corner of the sheet.
            let (tx, ty) = match f.anchor {
                Datum::BottomRight => (self.doc.job.width - border - x - bw, border + y),
                Datum::TopLeft => (border + x, self.doc.job.height - border - y - bh),
                Datum::TopRight => (self.doc.job.width - border - x - bw, self.doc.job.height - border - y - bh),
                _ => (border + x, border + y),
            };
            self.translate_ids(&ids, tx - lo[0], ty - lo[1]);
            if run <= primary && depth <= secondary {
                placed += 1;
            }
            // The parts in its holes come along, onto its sheet.
            for (gids, _) in guests.iter().filter(|(_, h)| *h == bi) {
                self.translate_ids(gids, tx - lo[0], ty - lo[1]);
                placed += 1;
                landed.push((gids.clone(), sheet));
            }
            landed.push((ids, sheet));
            u += run + clear;
            row = row.max(depth);
        }
        // The first sheet is the one showing; the others are added after the job's last sheet.
        let first_new = self.doc.sheet_count();
        let sheets = sheet + 1;
        if sheets > 1 {
            let wanted = (first_new + sheets - 1).min(u8::MAX as usize);
            self.doc.extra_sheets = (wanted - 1) as u8;
            for (ids, s) in &landed {
                if *s > 0 {
                    let target = (first_new + s - 1).min(u8::MAX as usize - 1) as u8;
                    for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
                        v.sheet = target;
                    }
                }
            }
            let moved: Vec<u64> = landed.iter().filter(|(_, s)| *s > 0).flat_map(|(ids, _)| ids.iter().copied()).collect();
            self.selected.retain(|id| !moved.contains(id));
        }
        let over = v + row > secondary;
        self.status = if sheets > 1 {
            tf!("Nested {placed} parts on {sheets} sheets.")
        } else if over {
            tf!("Nested {placed} parts, but they run past the sheet.")
        } else {
            tf!("Nested {placed} parts.")
        };
    }
}

/// Whether a box, grown by `clear` all round, lies wholly inside a hole: its corners are in, none
/// of the hole's corners is in it, and no side of the hole crosses it.
fn box_fits_in(hole: &Path, lo: P, hi: P, clear: f64) -> bool {
    // A hair inside, so a box exactly touching the hole's side still counts as in.
    let e = 1e-7;
    let (a, b) = ([lo[0] - clear + e, lo[1] - clear + e], [hi[0] + clear - e, hi[1] + clear - e]);
    let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
    if !corners.iter().all(|c| geom::inside_even_odd(std::iter::once(hole), *c)) {
        return false;
    }
    if hole.pts.iter().any(|p| p[0] > a[0] && p[0] < b[0] && p[1] > a[1] && p[1] < b[1]) {
        return false;
    }
    let cross = |p: P, q: P, r: P, s: P| {
        let d = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let (d1, d2, d3, d4) = (d(r, s, p), d(r, s, q), d(p, q, r), d(p, q, s));
        (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
    };
    let sides = [(corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[3]), (corners[3], corners[0])];
    !hole.segments().any(|(p, q)| sides.iter().any(|(r, t)| cross(p, q, *r, *t)))
}

/// The nester's resolution at first, in millimetres, and its inches per millimetre.
pub const NEST_RESOLUTION_MM: f64 = 0.5;
pub const INCH_PER_MM: f64 = 0.03937007874;

/// A nesting setting as the form reads it back: anything at or below 0 becomes 0.
pub fn nest_value(v: f64) -> f64 {
    if v > 0.0 {
        v
    } else {
        0.0
    }
}

/// How far nesting turns a part at a time when it may turn: a quarter turn, the step each part
/// starts with.
#[allow(dead_code)]
pub const NEST_STEP: f64 = 90.0;
/// The turn step the nest form starts with, 45 degrees, with turning and part in part ticked,
/// before the saved values are read.
pub const NEST_FORM_STEP: f64 = 45.0;
/// How many grid cells nesting by shape lays across the sheet's longer side (Burin's choice, so
/// a nest takes a moment rather than minutes).
pub const NEST_SHAPE_CELLS: f64 = 200.0;

/// The step a part gets when it may not turn: a full turn.
pub const NEST_NO_TURN: f64 = 360.0;
