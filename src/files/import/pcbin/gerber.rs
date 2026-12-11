//! A Gerber file read command by command: where the reading stands, and what it has drawn.

use super::aperture::{aperture_of, Aperture};
use super::block::{copied, places, Block, Use};
use super::loops::{anticlockwise, arc_points, combine, moved};
use super::{coordinate, ending, stem_of, Board, ROUNDNESS_MM};
use crate::geometry::geom::{signed_area, Path, P};
use i_overlay::core::overlay_rule::OverlayRule;
use std::collections::HashMap;

/// Gerber endings that mean the board's outline.
const OUTLINE_ENDINGS: &[&str] = &["gko", "gm1", "gml", "gm"];

/// How deep parts drawn on their own go one in another.
const DEEPEST_BLOCK: usize = 8;

/// Where a command sends the pen: the place, the offsets to an arc's centre, and whether the
/// command gave a place at all.
struct Target {
    next: P,
    offset: P,
    moved: bool,
}

/// Where the reading of a Gerber file stands: how its numbers are written, its apertures, the pen,
/// and what has been drawn so far.
struct Gerber {
    per_mm: f64,
    tol: f64,
    /// The file is the board's outline: it comes as lines.
    outline: bool,
    digits: usize,
    decimals: usize,
    lead_omitted: bool,
    absolute: bool,
    to_mm: f64,
    macros: HashMap<String, Vec<String>>,
    defined: HashMap<u32, (String, Vec<f64>)>,
    made: HashMap<u32, Aperture>,
    aperture: Option<u32>,
    at: P,
    /// 1 for straight moves, 2 and 3 for arcs (clockwise, anticlockwise).
    mode: u32,
    single_quadrant: bool,
    region: bool,
    contour: Vec<P>,
    /// 1 draws, 2 moves, 3 flashes the aperture.
    operation: u32,
    dark: bool,
    /// What the file has drawn up to the last change of polarity.
    acc: Vec<Vec<P>>,
    /// What it has drawn since, in the polarity in force.
    batch: Vec<Vec<P>>,
    lines: Vec<Vec<P>>,
    /// The parts being drawn on their own, the innermost last.
    blocks: Vec<Block>,
    /// How an aperture is mirrored, turned and enlarged before it is put down.
    mirror: [f64; 2],
    turn: f64,
    grow: f64,
    /// Drawn with an aperture the file doesn't give.
    no_aperture: usize,
    /// Old settings of the whole drawing that aren't followed.
    old_settings: bool,
    flashes: usize,
    regions: usize,
}

impl Gerber {
    fn new(outline: bool, per_mm: f64) -> Gerber {
        Gerber {
            per_mm,
            tol: ROUNDNESS_MM * per_mm,
            outline,
            digits: 3,
            decimals: 4,
            lead_omitted: true,
            absolute: true,
            to_mm: 25.4,
            macros: HashMap::new(),
            defined: HashMap::new(),
            made: HashMap::new(),
            aperture: None,
            at: [0.0, 0.0],
            mode: 1,
            single_quadrant: false,
            region: false,
            contour: Vec::new(),
            operation: 0,
            dark: true,
            acc: Vec::new(),
            batch: Vec::new(),
            lines: Vec::new(),
            blocks: Vec::new(),
            mirror: [1.0, 1.0],
            turn: 0.0,
            grow: 1.0,
            no_aperture: 0,
            old_settings: false,
            flashes: 0,
            regions: 0,
        }
    }

    /// The commands between two '%' signs: an aperture macro's definition, or settings.
    fn extended(&mut self, block: &str) {
        let commands: Vec<&str> = block.split('*').map(str::trim).filter(|c| !c.is_empty()).collect();
        let Some(first) = commands.first() else { return };
        if let Some(name) = first.strip_prefix("AM") {
            self.macros.insert(name.to_string(), commands[1..].iter().map(|c| c.to_string()).collect());
            return;
        }
        for c in commands {
            self.setting(c);
        }
    }

    /// One setting: the numbers' format, the unit, an aperture, the polarity, a repeat, the
    /// file's purpose.
    fn setting(&mut self, c: &str) {
        if let Some(fs) = c.strip_prefix("FS") {
            self.number_format(fs);
        } else if c == "MOMM" {
            self.to_mm = 1.0;
        } else if c == "MOIN" {
            self.to_mm = 25.4;
        } else if let Some(def) = c.strip_prefix("ADD") {
            self.define_aperture(def);
        } else if c == "LPD" || c == "LPC" {
            let now_dark = c == "LPD";
            if now_dark != self.dark {
                self.settle();
                self.dark = now_dark;
            }
        } else if let Some(sr) = c.strip_prefix("SR") {
            // One step and repeat ends where the next begins.
            if matches!(self.blocks.last(), Some(Block { becomes: Use::Copies { .. }, .. })) {
                self.end_block();
            }
            if let Some(copies) = Use::copies(sr, self.to_mm * self.per_mm) {
                self.start_block(copies);
            }
        } else if let Some(ab) = c.strip_prefix("AB") {
            match ab.strip_prefix('D').and_then(|n| n.parse().ok()) {
                Some(n) => self.start_block(Use::Aperture(n)),
                None => self.end_block(),
            }
        } else if self.aperture_change(c) {
        } else if c == "IPNEG"
            || ["MI", "SF", "OF", "AS", "IR"]
                .iter()
                .any(|old| c.strip_prefix(*old).is_some_and(|n| is_set(n, if *old == "SF" { 1.0 } else { 0.0 })))
        {
            self.old_settings = true;
        } else if c.starts_with("TF.FileFunction") && c.contains("Profile") {
            self.outline = true;
        }
    }

    /// How apertures are put down from here on: mirrored, turned, enlarged. False for any other setting.
    fn aperture_change(&mut self, c: &str) -> bool {
        if let Some(m) = c.strip_prefix("LM") {
            self.mirror = ['X', 'Y'].map(|axis| if m.contains(axis) { -1.0 } else { 1.0 });
        } else if let Some(degrees) = c.strip_prefix("LR") {
            self.turn = degrees.parse().unwrap_or(0.0);
        } else if let Some(k) = c.strip_prefix("LS") {
            self.grow = k.parse().ok().filter(|k| *k > 0.0).unwrap_or(1.0);
        } else {
            return false;
        }
        true
    }

    /// What has been drawn in the polarity in force joins the rest.
    fn settle(&mut self) {
        self.acc = combine(&self.acc, &std::mem::take(&mut self.batch), polarity_rule(self.dark));
    }

    /// From here on what is drawn is kept on its own.
    fn start_block(&mut self, becomes: Use) {
        if self.blocks.len() >= DEEPEST_BLOCK {
            return;
        }
        self.settle();
        let block = Block { becomes, before: std::mem::take(&mut self.acc), lines_before: self.lines.len(), dark_before: self.dark };
        self.dark = true;
        self.blocks.push(block);
    }

    /// The part drawn on its own ends: it is copied, or becomes an aperture.
    fn end_block(&mut self) {
        let Some(block) = self.blocks.pop() else { return };
        self.settle();
        let area = std::mem::replace(&mut self.acc, block.before);
        let from = block.lines_before.min(self.lines.len());
        match block.becomes {
            Use::Copies { columns, rows, step } => {
                let all = copied(&area, columns, rows, step);
                self.acc = combine(&self.acc, &all, OverlayRule::Union);
                let own: Vec<Vec<P>> = self.lines[from..].to_vec();
                for at in places(columns, rows, step).skip(1) {
                    self.lines.extend(own.iter().map(|l| moved(l, at)));
                }
            }
            Use::Aperture(n) => {
                self.lines.truncate(from);
                self.made.insert(n, Aperture { loops: area, width: None });
            }
        }
        self.dark = block.dark_before;
    }

    /// How coordinates are written: which zeros are left out, absolute or not, how many digits.
    fn number_format(&mut self, fs: &str) {
        self.lead_omitted = !fs.starts_with('T');
        self.absolute = fs.chars().nth(1) != Some('I');
        if let Some(i) = fs.find('X') {
            let b = fs.as_bytes();
            let digit = |k: usize| b.get(k).filter(|c| c.is_ascii_digit()).map(|c| (c - b'0') as usize);
            if let (Some(a), Some(d)) = (digit(i + 1), digit(i + 2)) {
                (self.digits, self.decimals) = (a, d);
            }
        }
    }

    /// An aperture's number, kind and sizes, kept until it is first used.
    fn define_aperture(&mut self, def: &str) {
        let n: String = def.chars().take_while(|c| c.is_ascii_digit()).collect();
        let rest = &def[n.len()..];
        let (kind, values) = rest.split_once(',').unwrap_or((rest, ""));
        let values: Vec<f64> = values.split('X').filter_map(|v| v.trim().parse().ok()).collect();
        if let Ok(n) = n.parse() {
            self.defined.insert(n, (kind.to_string(), values));
            self.made.remove(&n);
        }
    }

    /// A command ending with '*': its codes set the state, then the operation in force is done.
    /// False when the command ends the file.
    fn command(&mut self, block: &str) -> bool {
        let word = block.trim();
        if word.starts_with("G04") || word.is_empty() {
            // Files in the first version of the format say what they are in a comment.
            self.outline |= word.contains("TF.FileFunction,Profile");
            return true;
        }
        if word.starts_with("M02") || word.starts_with("M00") {
            return false;
        }
        let codes = gerber_codes(word);
        let unit = self.to_mm * self.per_mm;
        let target = self.set_codes(&codes, unit);
        let says_operation = codes.iter().any(|(l, v)| *l == 'D' && v.parse::<u32>().is_ok_and(|d| d < 10));
        if !says_operation && !target.moved {
            return true;
        }
        match self.operation {
            1 => self.draw(&target, unit),
            2 if self.region => self.close_contour(),
            3 => self.flash(target.next, unit),
            _ => {}
        }
        self.at = target.next;
        true
    }

    /// What a command's codes set, in the order they are written; gives where the pen is sent.
    fn set_codes(&mut self, codes: &[(char, &str)], unit: f64) -> Target {
        let mut target = Target { next: self.at, offset: [0.0, 0.0], moved: false };
        for (letter, value) in codes {
            match letter {
                'G' => self.g_code(value.parse::<u32>().unwrap_or(0)),
                'X' | 'Y' => {
                    if let Some(v) = coordinate(value, self.digits, self.decimals, self.lead_omitted) {
                        let k = if *letter == 'X' { 0 } else { 1 };
                        target.next[k] = if self.absolute { v * unit } else { self.at[k] + v * unit };
                        target.moved = true;
                    }
                }
                'I' => target.offset[0] = coordinate(value, self.digits, self.decimals, self.lead_omitted).unwrap_or(0.0) * unit,
                'J' => target.offset[1] = coordinate(value, self.digits, self.decimals, self.lead_omitted).unwrap_or(0.0) * unit,
                'D' => {
                    let d = value.parse::<u32>().unwrap_or(0);
                    if d >= 10 {
                        self.aperture = Some(d);
                    } else {
                        self.operation = d;
                    }
                }
                _ => {}
            }
        }
        target
    }

    /// A G code: the kind of move, a region's start and end, the unit, absolute or not.
    fn g_code(&mut self, n: u32) {
        match n {
            1 => self.mode = 1,
            2 => self.mode = 2,
            3 => self.mode = 3,
            36 => {
                self.region = true;
                self.contour.clear();
            }
            37 => {
                self.close_contour();
                self.region = false;
            }
            74 => self.single_quadrant = true,
            75 => self.single_quadrant = false,
            70 => self.to_mm = 25.4,
            71 => self.to_mm = 1.0,
            90 => self.absolute = true,
            91 => self.absolute = false,
            _ => {}
        }
    }

    /// The region's contour so far becomes a filled area.
    fn close_contour(&mut self) {
        if self.contour.len() >= 3 {
            self.batch.push(anticlockwise(std::mem::take(&mut self.contour)));
            self.regions += 1;
        }
        self.contour.clear();
    }

    /// The aperture in hand, made in the unit in force.
    fn aperture_in_hand(&mut self, unit: f64) -> Option<Aperture> {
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
    fn arc_centre(&self, next: P, offset: P) -> P {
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
    fn draw(&mut self, target: &Target, unit: f64) {
        let (at, next) = (self.at, target.next);
        // The points the move goes through, after `at`.
        let path: Vec<P> =
            if self.mode == 1 { vec![next] } else { arc_points(at, next, self.arc_centre(next, target.offset), self.mode == 2, self.tol) };
        if self.region {
            if self.contour.is_empty() {
                self.contour.push(at);
            }
            self.contour.extend(path);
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
            self.batch.extend(ap.stroke(from, p, self.tol));
            from = p;
        }
    }

    /// A flash (D03): the aperture's shape put down at `next`.
    fn flash(&mut self, next: P, unit: f64) {
        let Some(ap) = self.aperture_in_hand(unit) else { return };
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
    fn finish(mut self, stem: &str) -> Board {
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
        if self.old_settings {
            board.notes.push(crate::base::i18n::tr("The file moves, scales or reverses its whole drawing the old way, which Burin doesn't follow: check its size and place.").to_string());
        }
        board
    }
}

/// The two ends of a line of the outline, each in whole steps of a grid four tolerances wide, the
/// lesser first: the same line drawn twice has the same ends.
type SegmentEnds = ((i64, i64), (i64, i64));

/// A Gerber file: copper (and the like) as the outlines of what stays, an outline file as lines.
pub(super) fn read_gerber(name: &str, text: &str, per_mm: f64) -> Board {
    let stem = stem_of(name);
    let lower = name.to_ascii_lowercase();
    let outline =
        OUTLINE_ENDINGS.contains(&ending(name).as_str()) || ["edge", "outline", "profile"].iter().any(|w| stem_of(&lower).contains(w));
    let mut state = Gerber::new(outline, per_mm);
    for (extended, block) in gerber_blocks(text) {
        if extended {
            state.extended(&block);
        } else if !state.command(&block) {
            break;
        }
    }
    state.finish(&stem)
}

/// A board file's commands in order, each with whether it sat between '%' signs (an extended
/// command). The others end with '*'.
fn gerber_blocks(text: &str) -> Vec<(bool, String)> {
    let mut blocks: Vec<(bool, String)> = Vec::new();
    let mut extended = false;
    let mut current = String::new();
    for ch in text.chars() {
        match ch {
            '%' => {
                if extended && !current.trim().is_empty() {
                    blocks.push((true, std::mem::take(&mut current)));
                }
                current.clear();
                extended = !extended;
            }
            '*' if !extended => {
                blocks.push((false, std::mem::take(&mut current)));
            }
            '\r' | '\n' => {}
            c => current.push(c),
        }
    }
    blocks
}

/// The letters of a command and their numbers, in order.
fn gerber_codes(word: &str) -> Vec<(char, &str)> {
    let mut codes: Vec<(char, &str)> = Vec::new();
    let bytes = word.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let letter = bytes[i] as char;
        let start = i + 1;
        let mut j = start;
        while j < bytes.len() && (bytes[j].is_ascii_digit() || matches!(bytes[j], b'-' | b'+' | b'.')) {
            j += 1;
        }
        if letter.is_ascii_alphabetic() {
            codes.push((letter.to_ascii_uppercase(), &word[start..j]));
        }
        i = j.max(i + 1);
    }
    codes
}

/// Whether an old setting's numbers change anything: some other than 0, or than `usual`.
fn is_set(numbers: &str, usual: f64) -> bool {
    numbers.split(|c: char| c.is_ascii_alphabetic()).filter_map(|n| n.trim().parse::<f64>().ok()).any(|n| n != 0.0 && n != usual)
}

/// How what is drawn dark, or clear, joins what the file has drawn so far.
fn polarity_rule(dark: bool) -> OverlayRule {
    if dark {
        OverlayRule::Union
    } else {
        OverlayRule::Difference
    }
}

/// The lines of an outline joined end to end, one copy of each.
fn joined_lines(lines: Vec<Vec<P>>, tol: f64) -> Vec<Path> {
    // Some programs draw parts of the outline twice: one copy of each, or joining goes astray.
    let length = |l: &[P]| l.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>();
    let grid = |p: P| ((p[0] / (4.0 * tol)).round() as i64, (p[1] / (4.0 * tol)).round() as i64);
    let mut seen: HashMap<SegmentEnds, Vec<f64>> = HashMap::new();
    let mut kept: Vec<Vec<P>> = Vec::new();
    for l in lines.into_iter().filter(|l| l.len() >= 2) {
        // Lines shorter than two points were filtered out just above.
        let (a, b, len) = (grid(l[0]), grid(*l.last().unwrap()), length(&l));
        // Specks no longer than the drawing is exact add nothing and would stay alone.
        if len <= 2.0 * tol {
            continue;
        }
        let lengths = seen.entry(if a <= b { (a, b) } else { (b, a) }).or_default();
        if lengths.iter().any(|k| (k - len).abs() <= 4.0 * tol + 0.01 * len) {
            continue;
        }
        lengths.push(len);
        kept.push(l);
    }
    crate::geometry::geom::join_paths(kept.into_iter().map(Path::open).collect(), 2.0 * tol)
}
