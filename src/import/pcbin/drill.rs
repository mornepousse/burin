//! An Excellon drill file: its holes as circles and its slots, one layer per drill size.

use super::loops::{combine, round, stadium};
use super::{coordinate, stem_of, Board, ROUNDNESS_MM};
use crate::geom::{Path, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

/// Where the reading of a drill file stands: how its numbers are written, its drill sizes, the
/// tool in hand, and the holes and slots found so far.
struct Drill {
    per_mm: f64,
    metric: bool,
    format: Option<(usize, usize)>,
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
}

impl Drill {
    fn new(per_mm: f64) -> Drill {
        Drill {
            per_mm,
            metric: false,
            format: None,
            lead_omitted: true,
            tools: HashMap::new(),
            tool: 0u32,
            at: [0.0, 0.0],
            routing: false,
            down: false,
            route: Vec::new(),
            holes: Vec::new(),
            slots: Vec::new(),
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
        if self.unit(&upper) || self.tool_line(&upper) || self.pen(&upper) {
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
        if let Some(f) = comment.trim().strip_prefix("FILE_FORMAT=") {
            let mut it = f.split(':').filter_map(|v| v.trim().parse::<usize>().ok());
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

    /// The place some text gives (X.. Y..), starting from `at` for what it leaves out.
    fn point(&self, s: &str, at: P) -> Option<P> {
        let (digits, decimals) = self.format.unwrap_or(if self.metric { (3, 3) } else { (2, 4) });
        let to_mm = self.to_mm();
        let mut p = at;
        let mut found = false;
        for (axis, k) in [('X', 0), ('Y', 1)] {
            if let Some(i) = s.find(axis) {
                let v: String = s[i + 1..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')).collect();
                if let Some(v) = coordinate(&v, digits, decimals, self.lead_omitted) {
                    p[k] = v * to_mm * self.per_mm;
                    found = true;
                }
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
        if let Some(end) = second {
            let q = self.point(end, p).unwrap_or(p);
            self.slots.push((self.tool, vec![p, q]));
            self.at = q;
        } else if self.routing || upper.starts_with("G01") || upper.starts_with("G00") {
            if self.down && !upper.starts_with("G00") {
                self.route.push(p);
            }
            self.at = p;
        } else {
            self.holes.push((self.tool, p));
            self.at = p;
        }
    }

    /// What was read, as circles and slots on a layer per drill size named after `stem`.
    fn finish(self, stem: &str, tol: f64) -> Board {
        let (per_mm, holes, slots) = (self.per_mm, self.holes, self.slots);
        let mut unknown_tool = 0usize;
        let mut sizes: Vec<u32> = holes.iter().map(|h| h.0).chain(slots.iter().map(|s| s.0)).collect();
        sizes.sort();
        sizes.dedup();
        let mut board = Board::default();
        for t in sizes {
            let Some(&d) = self.tools.get(&t) else {
                unknown_tool += holes.iter().filter(|h| h.0 == t).count() + slots.iter().filter(|s| s.0 == t).count();
                continue;
            };
            let r = d * per_mm / 2.0;
            let layer = format!("{stem} {}", size_name(d, per_mm));
            for (_, c) in holes.iter().filter(|h| h.0 == t) {
                board.objects.push((layer.clone(), vec![Path::closed(round(*c, r, tol))]));
            }
            let slot_layer = tf!("{} slots {}", stem, size_name(d, per_mm));
            for (_, line) in slots.iter().filter(|s| s.0 == t) {
                let loops: Vec<Vec<P>> = line.windows(2).map(|w| stadium(w[0], w[1], 2.0 * r, tol)).collect();
                for l in combine(&[], &loops, OverlayRule::Union) {
                    board.objects.push((slot_layer.clone(), vec![Path::closed(l)]));
                }
            }
        }
        if unknown_tool > 0 {
            board.notes.push(tf!("{} holes use a drill size the file doesn't give: they were left out.", unknown_tool));
        }
        board
    }
}

/// An Excellon drill file: its holes and slots.
pub(super) fn read_drill(name: &str, text: &str, per_mm: f64) -> Board {
    let mut drill = Drill::new(per_mm);
    for raw in text.lines() {
        drill.line(raw);
    }
    drill.finish(&stem_of(name), ROUNDNESS_MM * per_mm)
}

/// The size a layer is named after, in the job's unit.
fn size_name(diameter_mm: f64, per_mm: f64) -> String {
    if (per_mm - 1.0).abs() < crate::geom::SAME {
        format!("Ø{:.2} mm", diameter_mm)
    } else {
        format!("Ø{:.4} in", diameter_mm / 25.4)
    }
}
