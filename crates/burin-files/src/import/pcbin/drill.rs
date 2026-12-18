//! An Excellon drill file: its holes as circles and its slots, one layer per drill size.

use super::loops::{arc_points, combine, round, stadium};
use super::{coordinate, stem_of, Board, ROUNDNESS_MM};
use crate::import::Budget;
use crate::import::{SizeDoubt, Weight};
use burin_geometry::geom::{Path, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::{BTreeMap, HashMap};

/// How numbers may be written, when the file doesn't say: digits before the point and after it,
/// the usual one first.
const METRIC_FORMATS: [(usize, usize); 3] = [(3, 3), (4, 2), (2, 4)];
const INCH_FORMATS: [(usize, usize); 3] = [(2, 4), (3, 3), (1, 5)];
/// The most holes one line repeats.
const MOST_REPEATS: usize = 10_000;
/// The most holes of a file.
const MOST_HOLES: usize = 500_000;
/// The points made from one file, slots routed and the circles of holes together: beyond, it is
/// damaged or made to fill the memory.
#[cfg(not(test))]
const POINT_BUDGET: usize = 20_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const POINT_BUDGET: usize = 1_000_000;

/// Where the reading of a drill file stands: how its numbers are written, its drill sizes, the
/// tool in hand, and the holes and slots found so far.
struct Drill {
    per_mm: f64,
    metric: bool,
    format: Option<(usize, usize)>,
    /// Which of the formats is taken when the file says none, and whether one had to be.
    choice: usize,
    guessed: bool,
    /// Excellon's LZ means the leading zeros are written, so the trailing ones may be left out.
    lead_omitted: bool,
    tools: HashMap<u32, f64>,
    tool: u32,
    at: P,
    routing: bool,
    down: bool,
    route: Vec<P>,
    holes: Vec<(u32, P)>,
    slots: Vec<(u32, Vec<P>)>,
    /// Places are counted from the last one.
    incremental: bool,
    /// Where the file's places are counted from (G93).
    zero: P,
    /// The next place is where some words are drilled.
    words: bool,
    /// The holes of a pattern to be repeated, first and last, and how far its last copy went.
    pattern: Option<(usize, usize)>,
    pattern_shift: P,
    /// The points that may still be made.
    budget: Budget,
}

impl Drill {
    fn new(per_mm: f64, choice: usize) -> Drill {
        Drill {
            per_mm,
            metric: false,
            format: None,
            choice,
            guessed: false,
            lead_omitted: true,
            tools: HashMap::new(),
            tool: 0u32,
            at: [0.0, 0.0],
            routing: false,
            down: false,
            route: Vec::new(),
            holes: Vec::new(),
            slots: Vec::new(),
            incremental: false,
            zero: [0.0, 0.0],
            words: false,
            pattern: None,
            pattern_shift: [0.0, 0.0],
            budget: Budget::of_points(POINT_BUDGET),
        }
    }

    /// One line of the file: a comment, the unit, a tool, the pen going down or up, or a place.
    fn line(&mut self, raw: &str) {
        let line = raw.trim();
        if let Some(comment) = line.strip_prefix(';') {
            self.comment(comment);
            return;
        }
        let upper = line.to_ascii_uppercase();
        if self.unit(&upper) || self.tool_line(&upper) || self.pen(&upper) || self.counting(&upper) || self.repeat(&upper) {
            return;
        }
        if std::mem::take(&mut self.words) {
            return;
        }
        if upper.starts_with("G00") {
            self.routing = true;
        } else if upper.starts_with("G05") || upper.starts_with("G81") {
            self.routing = false;
        }
        self.place(&upper);
    }

    /// A comment may say how the numbers are written.
    fn comment(&mut self, comment: &str) {
        // Altium writes FILE_FORMAT=2:4, KiCad FORMAT={3:3/ absolute / metric / ...}.
        let comment = comment.trim();
        if let Some(f) = comment.strip_prefix("FILE_FORMAT=").or_else(|| comment.strip_prefix("FORMAT={")) {
            let mut it = f.split('/').next().unwrap_or("").split(':').filter_map(|v| v.trim().parse::<usize>().ok());
            if let (Some(a), Some(b)) = (it.next(), it.next()) {
                self.format = Some((a, b));
            }
        }
    }

    /// The line that gives the unit, which zeros are left out and maybe the digits. False for any other.
    fn unit(&mut self, upper: &str) -> bool {
        if !(upper.starts_with("METRIC") || upper.starts_with("INCH") || upper == "M71" || upper == "M72") {
            return false;
        }
        self.metric = upper.starts_with("METRIC") || upper == "M71";
        for part in upper.split(',').skip(1) {
            match part {
                "LZ" => self.lead_omitted = false,
                "TZ" => self.lead_omitted = true,
                pattern if pattern.contains('.') && pattern.bytes().all(|b| b == b'0' || b == b'.') => {
                    let (a, b) = pattern.split_once('.').unwrap_or((pattern, ""));
                    self.format = Some((a.len(), b.len()));
                }
                _ => {}
            }
        }
        true
    }

    /// Millimetres in the file's unit.
    fn to_mm(&self) -> f64 {
        if self.metric {
            1.0
        } else {
            25.4
        }
    }

    /// Tools: T1C0.8 defines one (in the header or the body); T1 alone picks it. False for any other line.
    fn tool_line(&mut self, upper: &str) -> bool {
        let to_mm = self.to_mm();
        if let Some(rest) = upper.strip_prefix('T') {
            let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(number) = n.parse::<u32>() {
                if let Some(c) = rest.find('C') {
                    let size: String = rest[c + 1..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                    if let Ok(d) = size.parse::<f64>() {
                        self.tools.insert(number, d * to_mm);
                    }
                } else {
                    self.tool = number;
                }
                return true;
            }
        }
        false
    }

    /// The tool going down to rout a slot (M15) or coming up (M16, M17). False for any other line.
    fn pen(&mut self, upper: &str) -> bool {
        match upper {
            "M15" => {
                self.down = true;
                self.route = vec![self.at];
                true
            }
            "M16" | "M17" => {
                if self.down && self.route.len() >= 2 {
                    self.slots.push((self.tool, std::mem::take(&mut self.route)));
                }
                self.down = false;
                true
            }
            _ => false,
        }
    }

    /// How places are counted: from the zero or from the last place, and where the zero is.
    /// False for any other line.
    fn counting(&mut self, upper: &str) -> bool {
        match upper {
            "G90" | "ICI,OFF" | "ICI OFF" => self.incremental = false,
            "G91" | "ICI,ON" | "ICI ON" | "ICI" => self.incremental = true,
            _ if upper.starts_with("G93") || upper.starts_with("G92") => {
                self.zero = [0.0, 0.0];
                self.zero = self.offset(upper);
            }
            _ if upper.starts_with("M97") || upper.starts_with("M98") => self.words = true,
            _ => return false,
        }
        true
    }

    /// Holes drilled again: R5X.. five more in a row, a step from one to the next; or a pattern,
    /// the holes between M25 and M01 drilled again further on at each M02X..Y... False for any
    /// other line.
    fn repeat(&mut self, upper: &str) -> bool {
        if upper.starts_with("M25") {
            self.pattern = Some((self.holes.len(), self.holes.len()));
            self.pattern_shift = [0.0, 0.0];
        } else if upper.starts_with("M01") {
            if let Some((_, end)) = &mut self.pattern {
                *end = self.holes.len();
            }
        } else if upper.starts_with("M02") && upper.contains(['X', 'Y']) {
            let (Some((from, end)), step) = (self.pattern, self.offset(upper)) else { return true };
            self.pattern_shift = [self.pattern_shift[0] + step[0], self.pattern_shift[1] + step[1]];
            for k in from..end.min(from + MOST_REPEATS) {
                let (tool, p) = self.holes[k];
                self.holes.push((tool, [p[0] + self.pattern_shift[0], p[1] + self.pattern_shift[1]]));
            }
        } else if let Some(rest) = upper.strip_prefix('R').filter(|r| r.starts_with(|c: char| c.is_ascii_digit())) {
            let count: String = rest.chars().take_while(char::is_ascii_digit).collect();
            let step = self.offset(rest);
            for _ in 0..count.parse().unwrap_or(0).min(MOST_REPEATS) {
                self.at = [self.at[0] + step[0], self.at[1] + step[1]];
                self.holes.push((self.tool, self.at));
            }
        } else {
            return false;
        }
        true
    }

    /// The numbers after X and Y as a distance, each nought when left out.
    fn offset(&self, s: &str) -> P {
        ['X', 'Y'].map(|axis| self.number(s, axis).unwrap_or(0.0))
    }

    /// How the numbers may be written when the file doesn't say.
    fn formats(&self) -> [(usize, usize); 3] {
        if self.metric {
            METRIC_FORMATS
        } else {
            INCH_FORMATS
        }
    }

    /// The number after a letter, in the job's unit.
    fn number(&self, s: &str, letter: char) -> Option<f64> {
        let (digits, decimals) = self.format.unwrap_or(self.formats()[self.choice]);
        let i = s.find(letter)?;
        let v: String = s[i + 1..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')).collect();
        Some(coordinate(&v, digits, decimals, self.lead_omitted)? * self.to_mm() * self.per_mm)
    }

    /// The place some text gives (X.. Y..), starting from `at` for what it leaves out.
    fn point(&self, s: &str, at: P) -> Option<P> {
        let mut p = at;
        let mut found = false;
        for (axis, k) in [('X', 0), ('Y', 1)] {
            if let Some(v) = self.number(s, axis) {
                p[k] = v + if self.incremental { at[k] } else { self.zero[k] };
                found = true;
            }
        }
        found.then_some(p)
    }

    /// Coordinates: X..Y.., maybe with G85 and a slot's other end. A hole, a slot, or a move.
    fn place(&mut self, upper: &str) {
        let (first, second) = match upper.find("G85") {
            Some(i) => (&upper[..i], Some(&upper[i + 3..])),
            None => (upper, None),
        };
        let Some(p) = self.point(first, self.at) else { return };
        self.guessed |= self.format.is_none() && !upper.contains('.');
        if let Some(end) = second {
            let q = self.point(end, p).unwrap_or(p);
            self.slots.push((self.tool, vec![p, q]));
            self.at = q;
        } else if self.routing || upper.starts_with("G01") || upper.starts_with("G00") {
            if self.down && !upper.starts_with("G00") {
                self.route_to(upper, p);
            }
            self.at = p;
        } else {
            self.holes.push((self.tool, p));
            self.at = p;
        }
    }

    /// The tool routs to `p`: straight, or round an arc (G02, G03) of the radius or the centre given.
    fn route_to(&mut self, upper: &str, p: P) {
        let clockwise = upper.starts_with("G02");
        let centre = (clockwise || upper.starts_with("G03")).then(|| match self.number(upper, 'A') {
            Some(r) => round_centre(self.at, p, r, clockwise),
            None => [self.at[0] + self.number(upper, 'I').unwrap_or(0.0), self.at[1] + self.number(upper, 'J').unwrap_or(0.0)],
        });
        let line = match centre {
            Some(c) => arc_points(self.at, p, c, clockwise, ROUNDNESS_MM * self.per_mm),
            None => vec![p],
        };
        if self.budget.take_points(line.len()) {
            self.route.extend(line);
        }
    }

    /// What to say of the holes' places when the file doesn't say how its numbers are written.
    fn doubt(&self) -> Option<SizeDoubt> {
        let formats = self.formats();
        let (before, after) = formats[self.choice];
        let said = tf!("The file doesn't say where the point goes in its numbers: they were taken with {} digits after it.", after);
        let choices = formats.map(|(b, a)| (tf!("{} digits before the point, {} after", b, a), 10f64.powi(b as i32)));
        self.guessed.then(|| SizeDoubt::new(said, Weight::Real, choices.to_vec(), 10f64.powi(before as i32)))
    }

    /// The bands a drill of radius `r` leaves along a routed line, each taken from the budget
    /// before it is kept; none once the budget is spent.
    fn bands(&mut self, line: &[P], r: f64, tol: f64) -> Option<Vec<Vec<P>>> {
        let mut loops: Vec<Vec<P>> = Vec::new();
        for w in line.windows(2) {
            let band = stadium(w[0], w[1], 2.0 * r, tol);
            if !self.budget.take_points(band.len()) {
                return None;
            }
            loops.push(band);
        }
        Some(loops)
    }

    /// What was read, as circles and slots on a layer per drill size named after `stem`.
    fn finish(mut self, stem: &str, tol: f64) -> Board {
        let size_doubt = self.doubt();
        let per_mm = self.per_mm;
        let mut unknown_tool = 0usize;
        // The holes and slots of each drill size, the smallest number first, each in its order.
        let mut by_tool: BTreeMap<u32, (Vec<P>, Vec<Vec<P>>)> = BTreeMap::new();
        for (t, c) in std::mem::take(&mut self.holes) {
            by_tool.entry(t).or_default().0.push(c);
        }
        for (t, line) in std::mem::take(&mut self.slots) {
            by_tool.entry(t).or_default().1.push(line);
        }
        let mut board = Board { size_doubt, ..Default::default() };
        for (t, (holes, slots)) in by_tool {
            let Some(&d) = self.tools.get(&t) else {
                unknown_tool += holes.len() + slots.len();
                continue;
            };
            let r = d * per_mm / 2.0;
            let layer = format!("{stem} {}", size_name(d, per_mm));
            for c in holes {
                let circle = round(c, r, tol);
                if self.budget.take_points(circle.len()) {
                    board.objects.push((layer.clone(), vec![Path::closed(circle)]));
                }
            }
            let slot_layer = tf!("{} slots {}", stem, size_name(d, per_mm));
            for line in slots {
                let Some(loops) = self.bands(&line, r, tol) else { continue };
                for l in combine(&[], &loops, OverlayRule::Union) {
                    board.objects.push((slot_layer.clone(), vec![Path::closed(l)]));
                }
            }
        }
        if self.budget.is_used_up() {
            board.notes.push(burin_base::i18n::tr("The file draws more than Burin can take in: part of it was left out.").to_string());
        }
        if unknown_tool > 0 {
            board.notes.push(tn!(
                unknown_tool,
                "{} hole uses a drill size the file doesn't give: it was left out.",
                "{} holes use a drill size the file doesn't give: they were left out.",
                unknown_tool
            ));
        }
        board
    }
}

/// An Excellon drill file: its holes and slots. `choice` is how its numbers are taken when it doesn't say.
pub(super) fn read_drill(name: &str, text: &str, per_mm: f64, choice: usize) -> Board {
    let mut drill = Drill::new(per_mm, choice.min(METRIC_FORMATS.len() - 1));
    for raw in text.lines() {
        if drill.holes.len() > MOST_HOLES {
            break;
        }
        drill.line(raw);
    }
    drill.finish(&stem_of(name), ROUNDNESS_MM * per_mm)
}

/// The centre of the arc of radius `r` from `a` to `b` that turns less than half round.
fn round_centre(a: P, b: P, r: f64, clockwise: bool) -> P {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let chord = dx.hypot(dy).max(burin_geometry::geom::NIL);
    let back = (r * r - chord * chord / 4.0).max(0.0).sqrt() * if clockwise { -1.0 } else { 1.0 };
    [(a[0] + b[0]) / 2.0 - dy / chord * back, (a[1] + b[1]) / 2.0 + dx / chord * back]
}

/// The size a layer is named after, in the job's unit.
fn size_name(diameter_mm: f64, per_mm: f64) -> String {
    if (per_mm - 1.0).abs() < burin_geometry::geom::SAME {
        format!("Ø{:.2} mm", diameter_mm)
    } else {
        format!("Ø{:.4} in", diameter_mm / 25.4)
    }
}
