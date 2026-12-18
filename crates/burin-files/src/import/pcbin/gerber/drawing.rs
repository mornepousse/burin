//! Drawing what Gerber commands say: contours, strokes and flashes, and the board they make.

use super::*;

impl Gerber {
    /// The region's contour so far becomes a filled area.
    pub(super) fn close_contour(&mut self) {
        if self.contour.len() >= 3 {
            self.batch.push(anticlockwise(std::mem::take(&mut self.contour)));
            self.regions += 1;
        }
        self.contour.clear();
    }

    /// The aperture in hand, made in the unit in force.
    pub(super) fn aperture_in_hand(&mut self, unit: f64) -> Option<Aperture> {
        let found = self.aperture.and_then(|n| aperture_of(n, &self.defined, &self.macros, &mut self.made, unit, self.tol));
        let Some(found) = found else {
            self.no_aperture += 1;
            return None;
        };
        if self.mirror == [1.0, 1.0] && self.turn == 0.0 && self.grow == 1.0 {
            return Some(found);
        }
        let ((s, c), [mx, my]) = (self.turn.to_radians().sin_cos(), self.mirror.map(|m| m * self.grow));
        Some(found.changed([c * mx, s * mx, -s * my, c * my]))
    }

    /// The centre of the arc from the pen to `next`, from the offsets the command gave.
    pub(super) fn arc_centre(&self, next: P, offset: P) -> P {
        let at = self.at;
        let mut centre = [at[0] + offset[0], at[1] + offset[1]];
        if self.single_quadrant {
            // The offsets come without their signs: the centre is the one equally far from both ends.
            let mut best = f64::MAX;
            for (si, sj) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let c = [at[0] + si * offset[0].abs(), at[1] + sj * offset[1].abs()];
                let miss = ((at[0] - c[0]).hypot(at[1] - c[1]) - (next[0] - c[0]).hypot(next[1] - c[1])).abs();
                if miss < best {
                    best = miss;
                    centre = c;
                }
            }
        }
        centre
    }

    /// A drawing move (D01): a region's side, or a line and the band the aperture leaves along it.
    /// Each point is taken from the budget before it is kept; past it, the move is left out.
    pub(super) fn draw(&mut self, target: &Target, unit: f64) {
        if self.budget.is_used_up() {
            return;
        }
        let (at, next) = (self.at, target.next);
        // The points the move goes through, after `at`.
        let path: Vec<P> =
            if self.mode == 1 { vec![next] } else { arc_points(at, next, self.arc_centre(next, target.offset), self.mode == 2, self.tol) };
        if self.region {
            if !self.budget.take_points(path.len() + usize::from(self.contour.is_empty())) {
                return;
            }
            if self.contour.is_empty() {
                self.contour.push(at);
            }
            self.contour.extend(path);
            return;
        }
        if !self.budget.take_points(path.len() + 1) {
            return;
        }
        // Each move on its own, joined at the end (programs draw some twice).
        self.lines.push(std::iter::once(at).chain(path.iter().copied()).collect());
        if self.outline {
            return;
        }
        let Some(ap) = self.aperture_in_hand(unit) else { return };
        let mut from = at;
        for p in path {
            let band = ap.stroke(from, p, self.tol);
            if !self.budget.take_points(points(&band)) {
                return;
            }
            self.batch.extend(band);
            from = p;
        }
    }

    /// A flash (D03): the aperture's shape put down at `next`.
    pub(super) fn flash(&mut self, next: P, unit: f64) {
        if self.budget.is_used_up() {
            return;
        }
        let Some(ap) = self.aperture_in_hand(unit) else { return };
        if !self.budget.take_points(points(&ap.loops) + ap.loops.len()) {
            return;
        }
        if self.outline {
            // A flash on an outline file is a hole or a mark: kept as its outline.
            for l in ap.loops {
                let mut moved: Vec<P> = l.into_iter().map(|p| [p[0] + next[0], p[1] + next[1]]).collect();
                moved.push(moved[0]);
                self.lines.push(moved);
            }
        } else {
            self.batch.extend(ap.loops.iter().map(|l| l.iter().map(|p| [p[0] + next[0], p[1] + next[1]]).collect::<Vec<P>>()));
            self.flashes += 1;
        }
    }

    /// What was read, as objects on the layer `stem`.
    pub(super) fn finish(mut self, stem: &str) -> Board {
        self.close_contour();
        while !self.blocks.is_empty() {
            self.end_block();
        }
        let mut board = Board::default();
        // Only lines, with no pads or filled areas (an outline, a drawing): they come as lines.
        if self.outline || (self.flashes == 0 && self.regions == 0 && !self.lines.is_empty()) {
            for p in joined_lines(self.lines, self.tol) {
                board.objects.push((stem.to_string(), vec![p]));
            }
        } else {
            let acc = combine(&self.acc, &self.batch, polarity_rule(self.dark));
            // Each outline with the holes inside it is one object.
            let mut current: Vec<Path> = Vec::new();
            for l in acc {
                if signed_area(&l) > 0.0 && !current.is_empty() {
                    board.objects.push((stem.to_string(), std::mem::take(&mut current)));
                }
                current.push(Path::closed(l));
            }
            if !current.is_empty() {
                board.objects.push((stem.to_string(), current));
            }
        }
        if self.no_aperture > 0 {
            board.notes.push(tn!(
                self.no_aperture,
                "{} line or pad is drawn with a pen the file doesn't give: check that nothing is missing.",
                "{} lines or pads are drawn with a pen the file doesn't give: check that nothing is missing.",
                self.no_aperture
            ));
        }
        if self.budget.is_used_up() {
            board.notes.push(burin_base::i18n::tr("The file draws more than Burin can take in: part of it was left out.").to_string());
        }
        if self.old_settings {
            board.notes.push(burin_base::i18n::tr("The file moves, scales or reverses its whole drawing the old way, which Burin doesn't follow: check its size and place.").to_string());
        }
        board
    }
}
