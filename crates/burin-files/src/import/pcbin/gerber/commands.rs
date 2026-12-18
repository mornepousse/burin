//! Reading Gerber commands: settings, apertures, blocks, codes and the G codes that set how to draw.

use super::*;

impl Gerber {
    pub(super) fn new(outline: bool, per_mm: f64) -> Gerber {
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
            budget: Budget::of_points(POINT_BUDGET),
        }
    }

    /// The commands between two '%' signs: an aperture macro's definition, or settings.
    pub(super) fn extended(&mut self, block: &str) {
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
    pub(super) fn setting(&mut self, c: &str) {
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
    pub(super) fn aperture_change(&mut self, c: &str) -> bool {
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
    pub(super) fn settle(&mut self) {
        self.acc = combine(&self.acc, &std::mem::take(&mut self.batch), polarity_rule(self.dark));
    }

    /// From here on what is drawn is kept on its own.
    pub(super) fn start_block(&mut self, becomes: Use) {
        if self.blocks.len() >= DEEPEST_BLOCK {
            return;
        }
        self.settle();
        let block = Block { becomes, before: std::mem::take(&mut self.acc), lines_before: self.lines.len(), dark_before: self.dark };
        self.dark = true;
        self.blocks.push(block);
    }

    /// The part drawn on its own ends: it is copied, or becomes an aperture.
    pub(super) fn end_block(&mut self) {
        let Some(block) = self.blocks.pop() else { return };
        self.settle();
        let area = std::mem::replace(&mut self.acc, block.before);
        let from = block.lines_before.min(self.lines.len());
        match block.becomes {
            Use::Copies { columns, rows, step } => {
                let all = copied(&area, columns, rows, step);
                if self.budget.take_points(points(&all)) {
                    self.acc = combine(&self.acc, &all, OverlayRule::Union);
                }
                let own: Vec<Vec<P>> = self.lines[from..].to_vec();
                let copies = places(columns, rows, step).count().saturating_sub(1);
                if self.budget.take_points(points(&own).saturating_mul(copies)) {
                    for at in places(columns, rows, step).skip(1) {
                        self.lines.extend(own.iter().map(|l| moved(l, at)));
                    }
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
    pub(super) fn number_format(&mut self, fs: &str) {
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
    pub(super) fn define_aperture(&mut self, def: &str) {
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
    pub(super) fn command(&mut self, block: &str) -> bool {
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
    pub(super) fn set_codes(&mut self, codes: &[(char, &str)], unit: f64) -> Target {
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
    pub(super) fn g_code(&mut self, n: u32) {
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
}
