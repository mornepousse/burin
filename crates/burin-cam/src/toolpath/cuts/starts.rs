//! The other places a cut can start: round closed loops at one height, or from a stroke's other end.

use super::*;

/// The most starts tried on one cut.
const MOST_STARTS: usize = 48;
/// The longest stroke, in points, that a pocket's ring is looked for at the end of.
const LONGEST_STROKE: usize = 400;
/// How much longer the way from one ring to the next may get, as a share.
const LINK_SLACK: f64 = 1.1;

/// A cut started elsewhere: where the tool comes down, where it is when it is done, and how.
#[derive(Clone, Debug)]
pub struct CutStart {
    pub entry: P,
    pub exit: P,
    /// The point each loop starts from, by its place in the loop.
    loops: Vec<usize>,
}

/// What a cut is made of.
enum Piece {
    /// Straight down.
    Down(Move),
    /// A line from where the tool is, cut before anything else.
    Stroke(Vec<Move>),
    /// A closed loop back to where the tool is, after the move that leads to it if there is one.
    Loop { link: Option<Move>, moves: Vec<Move> },
}

impl Cut {
    /// The other places this cut can start without cutting anything else. None for one with ramps,
    /// leads or tabs. With `strokes`, a line cut before a loop round it can also be cut from its
    /// other end: for pockets only, where it can't be a lead.
    pub fn other_starts(&self, strokes: bool) -> Vec<CutStart> {
        let Some(pieces) = self.pieces(strokes) else { return Vec::new() };
        if pieces.iter().any(|p| matches!(p, Piece::Stroke(_))) {
            return self.started_at(&pieces, 0).into_iter().collect();
        }
        let first = pieces.iter().find_map(|p| if let Piece::Loop { moves, .. } = p { Some(moves.len()) } else { None });
        let Some(n) = first else { return Vec::new() };
        (0..n).step_by(n.div_ceil(MOST_STARTS)).filter_map(|k| self.started_at(&pieces, k)).collect()
    }

    /// This cut started there. `strokes` as it was given to `other_starts`.
    pub fn started(&self, start: &CutStart, strokes: bool) -> Cut {
        let Some(pieces) = self.pieces(strokes) else { return self.clone() };
        let mut at = start.entry;
        let moved = |m: &Move, p: P| Move { p: [p[0], p[1], m.p[2]], ..*m };
        let mut moves = vec![moved(&self.moves[0], at)];
        let mut loops = start.loops.iter();
        for piece in &pieces {
            match piece {
                Piece::Down(m) => moves.push(moved(m, at)),
                Piece::Stroke(line) => {
                    let mut points: Vec<P> = line.iter().rev().skip(1).map(|m| flat(m.p)).collect();
                    points.push(flat(self.moves[0].p));
                    moves.extend(points.iter().map(|p| moved(&line[0], *p)));
                    at = points[points.len() - 1];
                }
                Piece::Loop { link, moves: round } => {
                    let Some(&k) = loops.next() else { return self.clone() };
                    at = flat(round[k].p);
                    moves.extend(link.iter().map(|m| moved(m, at)));
                    moves.extend(round[k + 1..].iter().chain(&round[..=k]));
                }
            }
        }
        Cut { moves, ..self.clone() }
    }

    /// This cut started from this place on its loops, between two of their points if need be. None
    /// when it can't start there.
    pub fn started_at_place(&self, place: P) -> Option<Cut> {
        let cut = self.with_point(place);
        let pieces = cut.pieces(false)?;
        let round = pieces.iter().find_map(|p| if let Piece::Loop { moves, .. } = p { Some(moves) } else { None })?;
        let k = round.iter().position(|m| distance(flat(m.p), place) < burin_geometry::geom::NEAR)?;
        let start = cut.started_at(&pieces, k)?;
        Some(cut.started(&start, false))
    }

    /// The same cut with a point at `place` wherever it goes through there.
    fn with_point(&self, place: P) -> Cut {
        let mut moves: Vec<Move> = Vec::with_capacity(self.moves.len() + 1);
        for m in &self.moves {
            if let Some(from) = moves.last().map(|b| b.p) {
                let ends = distance(flat(from), place).min(distance(flat(m.p), place));
                let on_the_way = burin_geometry::geom::dist2_seg(place, flat(from), flat(m.p)) < burin_geometry::geom::NEAR.powi(2);
                if !m.rapid && level(from, m.p) && on_the_way && ends > burin_geometry::geom::NEAR {
                    moves.push(Move { p: [place[0], place[1], m.p[2]], ..*m });
                }
            }
            moves.push(*m);
        }
        Cut { moves, ..self.clone() }
    }

    /// The cut with its first loop started from its point `k`,
    /// or its stroke from the other end; None when the
    /// tool would then go further from one loop to the next.
    fn started_at(&self, pieces: &[Piece], k: usize) -> Option<CutStart> {
        let began = flat(self.moves[0].p);
        // Where the tool is now, and where it was then.
        let (mut at, mut was) = (began, began);
        let (mut entry, mut loops) = (None, Vec::new());
        for piece in pieces {
            match piece {
                Piece::Down(_) => {}
                Piece::Stroke(line) => {
                    entry = Some(flat(line[line.len() - 1].p));
                    (at, was) = (began, flat(line[line.len() - 1].p));
                }
                Piece::Loop { link, moves } => {
                    let far = |m: &Move| distance(flat(m.p), at);
                    let start =
                        if entry.is_none() { k } else { (0..moves.len()).min_by(|a, b| far(&moves[*a]).total_cmp(&far(&moves[*b])))? };
                    let here = flat(moves[start].p);
                    let allowed = link.as_ref().map_or(0.0, |m| distance(was, flat(m.p))) * LINK_SLACK;
                    if entry.is_some() && distance(at, here) > allowed + burin_geometry::geom::SAME {
                        return None;
                    }
                    entry.get_or_insert(here);
                    (at, was) = (here, flat(moves[moves.len() - 1].p));
                    loops.push(start);
                }
            }
        }
        Some(CutStart { entry: entry?, exit: at, loops })
    }

    /// What the cut is made of; None when it is anything else than straight down and flat loops.
    fn pieces(&self, strokes: bool) -> Option<Vec<Piece>> {
        self.read_pieces(false).or_else(|| strokes.then(|| self.read_pieces(true)).flatten())
    }

    fn read_pieces(&self, stroke_first: bool) -> Option<Vec<Piece>> {
        let m = &self.moves;
        let mut pieces = Vec::new();
        let (mut at, mut i, mut link) = (m[0].p, 1, None);
        let mut stroke_due = stroke_first;
        while i < m.len() {
            if same_place(at, m[i].p) {
                // After a move to a loop, only that same point again.
                if link.is_none() {
                    pieces.push(Piece::Down(m[i]));
                } else if !level(at, m[i].p) {
                    return None;
                }
                at = m[i].p;
                i += 1;
                continue;
            }
            if stroke_due {
                let end = stroke_end(m, i, at)?;
                pieces.push(Piece::Stroke(m[i..end].to_vec()));
                (at, i, stroke_due) = (m[end - 1].p, end, false);
            } else if let Some(end) = loop_end(m, i, at) {
                pieces.push(Piece::Loop { link: link.take(), moves: m[i..=end].to_vec() });
                (at, i) = (m[end].p, end + 1);
            } else if link.is_none() && !nothing_cut(&pieces) && level(at, m[i].p) {
                link = Some(m[i]);
                at = m[i].p;
                i += 1;
            } else {
                return None;
            }
        }
        link.is_none().then_some(pieces)
    }
}

/// Whether nothing has been cut yet: only straight down, so far.
fn nothing_cut(pieces: &[Piece]) -> bool {
    pieces.iter().all(|p| matches!(p, Piece::Down(_)))
}

/// The last move, at the same height since move `i`, that comes back to `at`.
fn loop_end(m: &[Move], i: usize, at: [f64; 3]) -> Option<usize> {
    let flat_until = (i..m.len()).find(|k| !level(at, m[*k].p)).unwrap_or(m.len());
    (i + 1..flat_until).rev().find(|k| same_place(m[*k].p, at))
}

/// Where the stroke that starts with move `i` ends: the first move that leads to a loop going all
/// round the stroke.
fn stroke_end(m: &[Move], i: usize, at: [f64; 3]) -> Option<usize> {
    let mut stroke = Path::open(vec![flat(at)]);
    for k in i..m.len().min(i + LONGEST_STROKE) {
        if !level(at, m[k].p) {
            return None;
        }
        if let Some(end) = loop_end(m, k + 1, m[k].p).filter(|_| k > i) {
            let round = Path::closed(m[k..=end].iter().map(|m| flat(m.p)).collect());
            let ((lo, hi), (a, b)) = (bbox([&round])?, bbox([&stroke])?);
            if (0..2).all(|d| lo[d] < a[d] && b[d] < hi[d]) {
                return Some(k);
            }
        }
        stroke.pts.push(flat(m[k].p));
    }
    None
}

fn flat(p: [f64; 3]) -> P {
    [p[0], p[1]]
}

fn distance(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn level(a: [f64; 3], b: [f64; 3]) -> bool {
    (a[2] - b[2]).abs() < burin_geometry::geom::SAME
}

/// Whether two points are one above the other, or the same.
fn same_place(a: [f64; 3], b: [f64; 3]) -> bool {
    distance(flat(a), flat(b)) < burin_geometry::geom::SAME
}
