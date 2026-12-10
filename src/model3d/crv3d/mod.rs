//! Reads the drawing out of .crv3d project files, so a user's own jobs can come across.
//!
//! The format was worked out only from a user's own project files. Such a file is a
//! compound document holding named streams: the material in one, the vectors in another.

use crate::arcs::Step;
use crate::cam::toolpath::Move;
use crate::geom::{bow_points, Path, P};
use std::collections::HashSet;

/// The kind of a stored move that is a join.
pub const JOIN_KIND: u32 = 18;

/// The marker of a curve cut while going down, on a ramp.
const RAMP_ARC_KIND: u32 = 20;

/// The smallest diameter a tool record holds, in millimetres: under it the bytes are a chance match, not a tool.
const SMALLEST_TOOL: f64 = 1e-3;

/// How many kinds of tool there are (0 ball nose ... 10 radiused flat engraving).
const TOOL_KINDS: u8 = 11;

/// Sector numbers from this one up are marks (end of chain, free, table), not places in the file.
const FIRST_SECTOR_MARK: u32 = 0xFFFF_FFFC;

/// How far apart lines of text are, in font sizes (estimated: on an 18-line text job of the person's the
/// last line then sits on the text box's bottom margin to within 0.3 of 320).
const LINE_PITCH: f64 = 1.5;

/// A layer as the file has it.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    pub color: [u8; 3],
}

/// What could be read from a project file.
#[derive(Clone, Debug)]
pub struct Project {
    /// The material's lowest and highest corners, in the file's coordinates.
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Where the origin is: 0 bottom left, 1 bottom right, 2 top right, 3 top left, 4 centre.
    pub datum: u32,
    /// How many sides the job is cut from: 0 one, 1 two, 2 rotary (version 6 on).
    pub job_type: u32,
    /// How the part is turned over between sides: 0 around X, otherwise around Y.
    pub side_flip: u32,
    pub layers: Vec<LayerInfo>,
    /// Each outline, and the layer it is on.
    pub shapes: Vec<(usize, Path)>,
    /// The mark each shape goes by, which toolpaths refer to it with.
    pub marks: Vec<[u8; 16]>,
    /// The tabs put on each shape, as points on its outline (none for most).
    pub tabs: Vec<Vec<P>>,
    /// The marks of text blocks: their letters, one shape each, make one object.
    pub texts: Vec<[u8; 16]>,
    /// The groups on the sheet, with what is inside each.
    pub groups: Vec<SavedGroup>,
    pub toolpaths: Vec<SavedToolpath>,
    /// The guide lines on the sheet, and whether they were shown.
    pub guides: Vec<SavedGuide>,
    pub guides_shown: bool,
    /// The snap grid, when the file has one.
    pub snap_grid: Option<SavedGrid>,
    /// The name of the look the model is shown with ("Canadian Maple", "MDF"...), when the file has one.
    pub look: Option<String>,
    /// The job's notes (`Notes` among the document's settings).
    pub notes: String,
}

/// A guide line as the file keeps it (version 2): a
/// point it goes through, its direction, its angle in degrees, and its kind (1 up and down, 2
/// across, in the user's files).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedGuide {
    pub point: P,
    pub direction: P,
    angle: f64,
    pub kind: u32,
}

/// The snap grid as the file keeps it (`vcSnapGrid`, version 1):
/// shown (a byte), snapping (a byte), then the spacing (8 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedGrid {
    pub visible: bool,
    pub snap: bool,
    pub spacing: f64,
}

/// A group of shapes in the drawing, on its layer if the file says which.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGroup {
    pub layer: Option<usize>,
    pub items: Vec<SavedItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SavedItem {
    Shape([u8; 16]),
    Group(SavedGroup),
}

/// How a saved toolpath was cut with.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedTool {
    pub name: String,
    /// The tool's kind as the file writes it, just after the class name: 0 ball nose, 1 end
    /// mill, 3 V-bit (seen in saved jobs; the classes are `mcBallNoseTool`, `mcEndMillTool`,
    /// `mcVBitTool`).
    pub kind: u32,
    /// The radius and the height of the tip, as two floats after the kind: 0 for an end mill, the
    /// radius again for a ball nose, the cone's height for a V-bit, whose angle is
    /// 2 × atan(radius / height).
    pub tip: (f32, f32),
    pub number: u32,
    pub dia: f64,
    pub pass_depth: f64,
    pub stepover: f64,
    /// The stepover V-carve passes clear with, written just after the name.
    pub clear_step: f64,
    pub feed: f64,
    pub plunge: f64,
    pub rpm: u32,
}

/// A toolpath as the project saved it, moves included.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedToolpath {
    pub name: String,
    /// "Profile Inside", "Drill", "Pocket" and so on.
    pub kind: String,
    pub tool: Option<SavedTool>,
    pub start_depth: f64,
    pub cut_depth: f64,
    pub allowance: f64,
    pub dwell: f64,
    /// The depth of each pass when the file lists them; empty otherwise.
    pub passes: Vec<f64>,
    pub options: SavedOptions,
    /// Which shapes it was made from.
    pub sources: Vec<[u8; 16]>,
    /// Each move's end, and whether it is a fast one. The first is the home position.
    pub moves: Vec<([f64; 3], bool)>,
    /// The same path with its curves as the true arcs the file records.
    pub steps: Vec<Step>,
    /// How high it travels and how close to the material it comes down fast.
    pub safe_z: f64,
    pub plunge_gap: f64,
    pub home: [f64; 3],
    /// The toolpath's own notes: its `ToolpathNotes` setting, text (type 3), empty when there
    /// are none.
    pub notes: String,
}

/// How a toolpath was set up, as far as this program can do the same. What the file leaves out is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedOptions {
    pub climb: Option<bool>,
    pub tabs: bool,
    pub tab_length: Option<f64>,
    pub tab_thickness: Option<f64>,
    pub tab_count: Option<usize>,
    pub ramp: bool,
    /// 0 a straight slope, 1 zig-zag, 2 spiral.
    pub ramp_kind: Option<u32>,
    pub ramp_distance: Option<f64>,
    pub ramp_by_angle: bool,
    pub ramp_angle: Option<f64>,
    /// The longest a ramp set by its angle may be.
    pub ramp_angle_limit: Option<f64>,
    pub ramp_on_lead: bool,
    pub lead: bool,
    pub lead_circular: bool,
    pub lead_length: Option<f64>,
    pub lead_angle: Option<f64>,
    pub lead_radius: Option<f64>,
    pub lead_out: bool,
    pub overcut: Option<f64>,
    pub last_pass: bool,
    pub last_allowance: Option<f64>,
    pub last_reverse: bool,
    pub sharp_corners: bool,
    pub keep_starts: bool,
    /// Which point of a shape's box the start was moved nearest to, if one was chosen.
    pub nearest_start: Option<u32>,
    pub peck: bool,
    pub retract_gap: Option<f64>,
    pub raster: bool,
    pub raster_angle: Option<f64>,
    /// 0 no outline pass, 1 first, 2 last.
    pub profile_pass: Option<u32>,
    pub raster_allowance: Option<f64>,
    /// A second set of raster rows at the angle + 90 degrees.
    pub raster_second: bool,
    /// What's left for the last pass, if it was asked for.
    pub last_thickness: Option<f64>,
    pub keep_exact: bool,
    pub zigzag_open: bool,
    /// A pocket cleared with a second tool, which makes a toolpath of its own.
    pub area_clear: bool,
    /// The ways of ordering the shapes that were ticked: 10 order of selection, 0 left to right,
    /// 2 bottom to top, 6 grid, 8 shortest path.
    pub sequence: Vec<u32>,
    pub selection_order: bool,
    /// The flat bottom of a V-carve, when it has one.
    pub flat_depth: Option<f64>,
    /// Made in a way this program can't do again: an inlay, a nose cone, engraved or fluted.
    pub special: bool,
}

/// What a run of stored moves holds: small straight moves, the same with true arcs, the longest pause.
struct Stored {
    moves: Vec<([f64; 3], bool)>,
    steps: Vec<Step>,
    dwell: f64,
}

/// A named value among a toolpath's settings.
#[derive(Clone, Debug, PartialEq)]
enum Setting {
    Number(f64),
    Whole(u32),
    Flag(bool),
    Text(String),
}

/// One group of stored moves found in the stream.
struct Group {
    start: usize,
    sources: Vec<[u8; 16]>,
    stored: Stored,
    end: usize,
}

/// A compound document: a small file system inside one file.
struct Compound<'a> {
    bytes: &'a [u8],
    sector: usize,
    mini_sector: usize,
    cutoff: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini: Vec<u8>,
    entries: Vec<Option<Entry>>,
}

impl<'a> Compound<'a> {
    fn sector_data(bytes: &'a [u8], size: usize, index: u32) -> Option<&'a [u8]> {
        // A sector past the end of a cut-short file reads as empty: what remains may still be whole.
        let from = (index as usize + 1).checked_mul(size)?;
        Some(bytes.get(from..(from + size).min(bytes.len())).unwrap_or(&[]))
    }

    /// Follows a chain of sectors, stopping at the end or at a loop in a damaged file.
    fn chain(fat: &[u32], start: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = start;
        while at < FIRST_SECTOR_MARK && out.len() <= fat.len() {
            out.push(at);
            match fat.get(at as usize) {
                Some(next) => at = *next,
                None => break,
            }
        }
        out
    }

    fn open(bytes: &'a [u8]) -> Option<Compound<'a>> {
        if bytes.get(..8)? != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
            return None;
        }
        let sector = 1usize << u16_at(bytes, 30)?.min(16);
        let mini_sector = 1usize << u16_at(bytes, 32)?.min(16);
        let dir_start = u32_at(bytes, 48)?;
        let cutoff = u32_at(bytes, 56)? as u64;
        let mini_fat_start = u32_at(bytes, 60)?;
        let mut difat_at = u32_at(bytes, 68)?;
        let difat_count = u32_at(bytes, 72)?;
        let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(bytes, 76 + i * 4)).collect();
        for _ in 0..difat_count {
            let s = Self::sector_data(bytes, sector, difat_at)?;
            let words: Vec<u32> = s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            let (next, rest) = words.split_last()?;
            fat_sectors.extend_from_slice(rest);
            difat_at = *next;
        }
        let words = |s: &[u8]| s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<u32>>();
        let mut fat = Vec::new();
        for s in fat_sectors.into_iter().filter(|s| *s < FIRST_SECTOR_MARK) {
            fat.extend(words(Self::sector_data(bytes, sector, s)?));
        }
        let mut directory = Vec::new();
        for s in Self::chain(&fat, dir_start) {
            directory.extend_from_slice(Self::sector_data(bytes, sector, s)?);
        }
        let mut entries = Vec::new();
        for e in directory.chunks_exact(128) {
            let len = u16_at(e, 64)? as usize;
            if !(2..=64).contains(&len) {
                entries.push(None);
                continue;
            }
            let name: Vec<u16> = e[..len - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            entries.push(Some(Entry {
                name: String::from_utf16_lossy(&name),
                kind: e[66],
                left: u32_at(e, 68)?,
                right: u32_at(e, 72)?,
                child: u32_at(e, 76)?,
                start: u32_at(e, 116)?,
                size: u32_at(e, 120)? as u64,
            }));
        }
        let mut mini = Vec::new();
        if let Some(Some(root)) = entries.first() {
            for s in Self::chain(&fat, root.start) {
                mini.extend_from_slice(Self::sector_data(bytes, sector, s)?);
            }
        }
        let mut mini_fat = Vec::new();
        for s in Self::chain(&fat, mini_fat_start) {
            mini_fat.extend(words(Self::sector_data(bytes, sector, s)?));
        }
        Some(Compound { bytes, sector, mini_sector, cutoff, fat, mini_fat, mini, entries })
    }

    /// Looks for a name among the siblings under `node`, which are kept as a tree.
    fn find_among(&self, node: u32, name: &str, seen: &mut HashSet<u32>) -> Option<&Entry> {
        if !seen.insert(node) {
            return None;
        }
        let e = self.entries.get(node as usize)?.as_ref()?;
        if e.name == name {
            return Some(e);
        }
        self.find_among(e.left, name, seen).or_else(|| self.find_among(e.right, name, seen))
    }

    /// The contents of the stream at `folder/name`.
    fn stream(&self, folder: &str, name: &str) -> Option<Vec<u8>> {
        let root = self.entries.first()?.as_ref()?;
        let dir = self.find_among(root.child, folder, &mut HashSet::new())?;
        if !matches!(dir.kind, 1 | 5) {
            return None;
        }
        let e = self.find_among(dir.child, name, &mut HashSet::new())?;
        let size = e.size as usize;
        let mut out = Vec::with_capacity(size);
        if e.size < self.cutoff {
            for s in Self::chain(&self.mini_fat, e.start) {
                let from = s as usize * self.mini_sector;
                out.extend_from_slice(self.mini.get(from..(from + self.mini_sector).min(self.mini.len())).unwrap_or(&[]));
            }
        } else {
            for s in Self::chain(&self.fat, e.start) {
                out.extend_from_slice(Self::sector_data(self.bytes, self.sector, s)?);
            }
        }
        out.truncate(size);
        Some(out)
    }
}

#[derive(Clone)]
struct Entry {
    name: String,
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
}

/// One text block: its own mark, its layer's mark, its letters' outlines, and where it starts.
type TextBlock = ([u8; 16], [u8; 16], Vec<Path>, usize);

/// A block's letters being laid along its base line, line under line. Lines go down from the
/// base line, which is the first one's, `LINE_PITCH` times the font size apart (estimated: on an
/// 18-line text job of the person's that puts the last line on the box's bottom margin to within
/// 0.05 of 320).
struct TextLayout<'a> {
    base: &'a Path,
    /// The 2 × 3 matrix the whole block goes through.
    m: &'a [f64],
    justify: u32,
    base_len: f64,
    /// The line being laid, how far down it is, and the font size last read.
    line: usize,
    drop: f64,
    size: f64,
    /// The pen along the line, and whether no letter of the line has been put yet.
    s: f64,
    fresh_line: bool,
    /// The letters of the line being laid: where each middle stands, its outlines and how far
    /// down; and how far the line reaches.
    placed: Vec<(f64, Vec<Path>, f64)>,
    reach: f64,
    paths: Vec<Path>,
}

impl<'a> TextLayout<'a> {
    fn new(base: &'a Path, m: &'a [f64], justify: u32) -> TextLayout<'a> {
        let base_len: f64 = base.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        TextLayout {
            base,
            m,
            justify,
            base_len,
            line: 0,
            drop: 0.0,
            size: 0.0,
            s: 0.0,
            fresh_line: true,
            placed: Vec::new(),
            reach: 0.0,
            paths: Vec::new(),
        }
    }

    /// The place at the distance `s` along the base line, and the way it runs there.
    fn along(&self, s: f64) -> (P, P) {
        let base = self.base;
        let mut left = s;
        for w in base.pts.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = dx.hypot(dy);
            if len > crate::geom::NIL && (left <= len || std::ptr::eq(w.as_ptr(), base.pts[base.pts.len() - 2..].as_ptr())) {
                let u = [dx / len, dy / len];
                return ([w[0][0] + u[0] * left, w[0][1] + u[1] * left], u);
            }
            left -= len;
        }
        (base.pts[0], [1.0, 0.0])
    }

    /// The line being laid is done: its letters go where the block's alignment puts them.
    fn end_line(&mut self) {
        let offset = match self.justify {
            1 => self.base_len - self.reach,
            2 => (self.base_len - self.reach) / 2.0,
            _ => 0.0,
        };
        let m = self.m;
        for (centre, outlines, drop) in std::mem::take(&mut self.placed) {
            let (at, u) = self.along(centre + offset);
            for mut path in outlines {
                for pt in &mut path.pts {
                    let py = pt[1] - drop;
                    let (x, y) = (at[0] + u[0] * pt[0] - u[1] * py, at[1] + u[1] * pt[0] + u[0] * py);
                    *pt = [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]];
                }
                self.paths.push(path);
            }
        }
        self.reach = 0.0;
    }

    /// The letters go on with the line numbered `in_line`, the pen back at its start.
    fn new_line(&mut self, in_line: usize) {
        self.end_line();
        self.drop += (in_line - self.line) as f64 * LINE_PITCH * self.size;
        self.line = in_line;
        self.s = 0.0;
        self.fresh_line = true;
    }

    /// A letter put at the pen: its outlines, the last of which ends at `e`, where the letter's
    /// sizes are written.
    fn put(&mut self, d: &[u8], outlines: Vec<Path>, e: usize) {
        let (lo, hi) = crate::geom::bbox(&outlines).unwrap_or(([0.0; 2], [0.0; 2]));
        let ok = f64_at(d, e + 87) == Some(1.0);
        if ok {
            self.size = f64_at(d, e + 55).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(self.size);
        }
        let width = if ok { f64_at(d, e + 79).unwrap_or(hi[0] - lo[0]) } else { hi[0] - lo[0] };
        // The letter's middle stands past the pen; the line starts at the first letter's left edge.
        let middle = if ok { f64_at(d, e + 39).filter(|v| v.is_finite()).unwrap_or(width / 2.0) } else { width / 2.0 };
        if self.fresh_line {
            self.s -= middle - width / 2.0;
            self.fresh_line = false;
        }
        self.reach = self.reach.max(self.s + middle + width / 2.0);
        self.placed.push((self.s + middle, outlines, self.drop));
    }
}

/// An outline, where it ends in the file, and where each of its pieces starts and ends.
type OutlineSpans = (Path, usize, Vec<(usize, usize)>);

/// Reads what it can from a project file. An error says why nothing could be read.
/// A drawing object as the file records it: its own mark, then its layer's, then eight zeros.
struct Object {
    at: usize,
    mark: [u8; 16],
    layer: [u8; 16],
    /// How many objects follow that belong to this one, when it is a group.
    children: Option<usize>,
}

/// The material as the `MaterialSize` stream gives it: its box, where the origin is, its sides.
struct Material {
    min: [f64; 3],
    max: [f64; 3],
    datum: u32,
    job_type: u32,
    side_flip: u32,
}

/// A layer as the drawing has it: where it is written, its mark, its name and colour.
type FoundLayer = (usize, [u8; 16], LayerInfo);

/// The shapes read so far, each with its layer, and its mark and tabs at the same place in theirs.
#[derive(Default)]
struct Drawn {
    shapes: Vec<(usize, Path)>,
    marks: Vec<[u8; 16]>,
    tabs: Vec<Vec<P>>,
}

/// The layers that hold something, in the order they were first used, and where each of the
/// drawing's layers went among them (`usize::MAX` for one left behind).
struct UsedLayers {
    layers: Vec<LayerInfo>,
    map: Vec<usize>,
}

/// The drawing's stream, with the layers and the objects found in it.
struct Sheet<'a> {
    d: &'a [u8],
    found: &'a [FoundLayer],
    objects: &'a [Object],
}

impl Sheet<'_> {
    /// The layer of what is written at `at`: the one whose mark comes just before, else the last
    /// layer written before it.
    fn layer_for(&self, at: usize) -> usize {
        let window = &self.d[at.saturating_sub(220)..at];
        self.found
            .iter()
            .position(|(_, mark, _)| window_has(window, mark))
            .or_else(|| self.found.iter().rposition(|(place, _, _)| *place < at))
            .unwrap_or(0)
    }

    /// The mark of the shape whose outline is at `i`, on the layer numbered `layer`.
    fn outline_mark(&self, layer: usize, i: usize) -> [u8; 16] {
        // A shape's own mark comes just before the mark of its layer.
        let window = &self.d[i.saturating_sub(220)..i];
        let by_layer = self
            .found
            .get(layer)
            .and_then(|(_, m, _)| window.windows(16).rposition(|w| w == m))
            .and_then(|p| p.checked_sub(16))
            .and_then(|p| window.get(p..p + 16))
            .and_then(|m| m.try_into().ok())
            .unwrap_or([0; 16]);
        // The object this outline belongs to says so more surely, whatever its kind.
        let holder = self
            .objects
            .partition_point(|o| o.at < i)
            .checked_sub(1)
            .map(|k| &self.objects[k])
            .filter(|o| i - o.at < 220 && o.children.is_none());
        holder.map_or(by_layer, |o| o.mark)
    }

    /// Every outline drawn on the sheet, with its layer, its mark and its tabs.
    fn outlines(&self) -> Drawn {
        let d = self.d;
        let mut drawn = Drawn::default();
        // Toolpath previews keep their own outlines in the same stream. Newer files mark each real
        // shape with a version string just before it; older ones have no previews to confuse it with.
        let marker = b"Vectric__Version";
        let marked = d.windows(marker.len()).any(|w| w == marker);
        let mut i = 0;
        while i + 8 < d.len() {
            let starts = d[i..i + 4] == [2, 0, 0, 0];
            // ...the marker, a number, 36 characters of identifier, then this.
            let good = starts && (!marked || (i >= 44 + marker.len() && &d[i - 44 - marker.len()..i - 44] == marker));
            let outline = if good { contour_body(d, i + 4).and_then(|body| outline_spans_at(d, body)) } else { None };
            let Some((path, end, spans)) = outline else {
                i += 1;
                continue;
            };
            drawn.tabs.push(tabs_after(d, end, &path.pts, &spans, path.closed));
            let layer = self.layer_for(i);
            let mark = self.outline_mark(layer, i);
            drawn.shapes.push((layer, path));
            drawn.marks.push(mark);
            i = end;
        }
        drawn
    }

    /// Text, kept as text blocks: each letter's outlines are placed along the block's base line.
    /// Gives the marks of the blocks taken.
    fn texts(&self, drawn: &mut Drawn) -> Vec<[u8; 16]> {
        let (found, objects) = (self.found, self.objects);
        let mut texts = Vec::new();
        for (mark, layer_mark, paths, at) in text_blocks(self.d) {
            // A text with no layer of its own is a dimension's number (or its own words),
            // written inside the dimension, whose head comes 165 to 177 bytes before (all 65 of a
            // big job of the person's): it goes on the dimension's layer, with the dimension's lines.
            // One held by nothing found is left out.
            let holder =
                || objects.partition_point(|o| o.at < at).checked_sub(1).map(|k| &objects[k]).filter(|o| at - o.at < 400).map(|o| o.layer);
            let Some(layer) = found
                .iter()
                .position(|(_, m, _)| *m == layer_mark)
                .or_else(|| holder().and_then(|l| found.iter().position(|(_, m, _)| *m == l)))
            else {
                continue;
            };
            texts.push(mark);
            for path in paths {
                drawn.shapes.push((layer, path));
                drawn.marks.push(mark);
                drawn.tabs.push(Vec::new());
            }
        }
        texts
    }

    /// Some shapes (holes made by some tools) have no version string before them: their mark
    /// comes twice, with six bytes between, then the outline; others have the mark once, six
    /// bytes, then the outline's class tag directly. Taken only when a toolpath or a group names
    /// them (`wanted`), so the toolpath previews kept in the same stream stay out.
    fn named_shapes(&self, wanted: std::collections::BTreeSet<[u8; 16]>, drawn: &mut Drawn, used: &mut UsedLayers) {
        let (d, found) = (self.d, self.found);
        for mark in wanted {
            let mut from = 0;
            while let Some(p) = d[from..].windows(16).position(|w| w == mark).map(|p| p + from) {
                from = p + 16;
                let doubled = (d.get(p + 22..p + 38) == Some(mark.as_slice())).then(|| contour_body(d, p + 38)).flatten();
                let Some(body) = doubled.or_else(|| contour_body(d, p + 22)) else { continue };
                if let Some((path, _)) = outline_at(d, body) {
                    let layer = self
                        .objects
                        .iter()
                        .find(|o| o.mark == mark)
                        .and_then(|o| found.iter().position(|(_, m, _)| *m == o.layer))
                        .unwrap_or_else(|| self.layer_for(p));
                    if used.map.get(layer).is_none_or(|l| *l == usize::MAX) {
                        if let Some(slot) = used.map.get_mut(layer) {
                            *slot = used.layers.len();
                            used.layers.push(
                                found.get(layer).map_or_else(|| LayerInfo { name: "Layer 1".into(), color: [0, 0, 0] }, |f| f.2.clone()),
                            );
                        }
                    }
                    drawn.shapes.push((used.map.get(layer).copied().filter(|l| *l != usize::MAX).unwrap_or(0), path));
                    drawn.marks.push(mark);
                    drawn.tabs.push(Vec::new());
                    break;
                }
            }
        }
    }
}

/// How many steps a cubic curve is drawn in: more the more it bends, and enough that each strays
/// no more than `sag` from the curve (`geom::arc_sag` of the job's unit; steps of 1/n stray at most 3/4 × the larger second
/// difference of its points / n²; on the foot supports a 110 mm gentle side in the old 64 steps
/// missed the curve by 0.06 mm).
pub(crate) fn bezier_steps(a: P, c1: P, c2: P, b: P, sag: f64) -> usize {
    let span = (a[0] - c1[0]).hypot(a[1] - c1[1]) + (c1[0] - c2[0]).hypot(c1[1] - c2[1]) + (c2[0] - b[0]).hypot(c2[1] - b[1]);
    let chord = (a[0] - b[0]).hypot(a[1] - b[1]);
    let second =
        (a[0] - 2.0 * c1[0] + c2[0]).hypot(a[1] - 2.0 * c1[1] + c2[1]).max((c1[0] - 2.0 * c2[0] + b[0]).hypot(c1[1] - 2.0 * c2[1] + b[1]));
    let by_sag = (0.75 * second / sag).sqrt().ceil() as usize;
    (((span - chord).max(0.0) * 8.0).sqrt().ceil() as usize).min(58).saturating_add(6).max(by_sag).min(4096)
}

pub fn read(bytes: &[u8]) -> Result<Project, String> {
    let file = Compound::open(bytes).ok_or(crate::i18n::tr("This is not a project file this program can read."))?;
    let size = file.stream("VectorData", "MaterialSize").ok_or(crate::i18n::tr("This project has no material size."))?;
    let d = file
        .stream("VectorData", "2dDataV2")
        .ok_or(crate::i18n::tr("This project is in a version this program can't read: it has no drawing where expected."))?;
    let material = read_material(&size)?;
    // The document's own data: its notes and guide lines. Older files may not have it.
    let document = file.stream("VectorData", "DocumentData").unwrap_or_default();
    let (guides_shown, guides) = read_guides(&document);
    let snap_grid = read_snap_grid(&document);
    let look = file.stream("ModelObjects", "ObjectData").and_then(|m| read_look(&m));
    let notes = read_notes(&document);
    let found = read_layers(&d);
    let layer_marks: Vec<[u8; 16]> = found.iter().map(|(_, m, _)| *m).collect();
    let objects = find_objects(&d, &layer_marks);
    let sheet = Sheet { d: &d, found: &found, objects: &objects };
    let mut drawn = sheet.outlines();
    let texts = sheet.texts(&mut drawn);
    let mut used = used_layers(&found, &mut drawn.shapes);
    let mut toolpaths = file.stream("Toolpaths", "ToolpathData").map_or_else(Vec::new, |t| read_toolpaths(&t));
    // A toolpath can name a whole group: it means the shapes in it.
    let groups = group_members(&objects);
    for t in &mut toolpaths {
        t.sources = t.sources.iter().flat_map(|s| groups.get(s).cloned().unwrap_or_else(|| vec![*s])).collect();
    }
    let wanted: std::collections::BTreeSet<[u8; 16]> = toolpaths
        .iter()
        .flat_map(|t| t.sources.iter().copied())
        .chain(groups.values().flatten().copied())
        .filter(|m| *m != [0; 16] && !drawn.marks.contains(m))
        .collect();
    sheet.named_shapes(wanted, &mut drawn, &mut used);
    let layer_of = |mark: &[u8; 16]| found.iter().position(|(_, m, _)| m == mark).map(|p| used.map[p]).filter(|l| *l != usize::MAX);
    let tree = group_tree(&objects, &layer_of);
    Ok(Project {
        min: material.min,
        max: material.max,
        datum: material.datum,
        job_type: material.job_type,
        side_flip: material.side_flip,
        layers: used.layers,
        shapes: drawn.shapes,
        marks: drawn.marks,
        tabs: drawn.tabs,
        texts,
        groups: tree,
        toolpaths,
        guides,
        guides_shown,
        snap_grid,
        look,
        notes,
    })
}

fn read_material(size: &[u8]) -> Result<Material, String> {
    let number = |i: usize| f64_at(size, 6 + i * 8);
    let (Some(a), Some(b), Some(c), Some(e), Some(f), Some(g)) = (number(0), number(1), number(2), number(3), number(4), number(5)) else {
        return Err(crate::i18n::tr("The material size in this project can't be read.").into());
    };
    let datum = u32_at(size, 54).unwrap_or(0);
    // After the corner come the Z zero, then from version 6 the sides and the flip
    // (version, millimetres, zero on the surface, the box, X/Y zero, Z zero,
    // job type, flip, then each side).
    let version = u32_at(size, 0).unwrap_or(0);
    let (job_type, side_flip) = if version >= 6 { (u32_at(size, 62).unwrap_or(0), u32_at(size, 66).unwrap_or(0)) } else { (0, 0) };
    if !(e > a && f > b && g > c) {
        return Err(crate::i18n::tr("The material size in this project can't be read.").into());
    }
    Ok(Material { min: [a, b, c], max: [e, f, g], datum, job_type, side_flip })
}

/// The job's notes, among the document's settings.
fn read_notes(document: &[u8]) -> String {
    read_settings(document)
        .into_iter()
        .find_map(|(n, v)| match v {
            Setting::Text(t) if n == "Notes" => Some(t),
            _ => None,
        })
        .unwrap_or_default()
}

/// Only the layers that hold something; the file always has one for toolpath previews. Each
/// shape's layer becomes its place among those kept.
fn used_layers(found: &[FoundLayer], shapes: &mut [(usize, Path)]) -> UsedLayers {
    let mut layers = Vec::new();
    let mut map = vec![usize::MAX; found.len().max(1)];
    for (layer, _) in shapes {
        if map[*layer] == usize::MAX {
            map[*layer] = layers.len();
            layers.push(found.get(*layer).map_or_else(|| LayerInfo { name: "Layer 1".into(), color: [0, 0, 0] }, |f| f.2.clone()));
        }
        *layer = map[*layer];
    }
    UsedLayers { layers, map }
}

fn read_snap_grid(d: &[u8]) -> Option<SavedGrid> {
    let name = b"vcSnapGrid";
    let at = d.windows(name.len()).position(|w| w == name)? + name.len();
    if u32_at(d, at)? > 1 {
        return None;
    }
    let spacing = f64_at(d, at + 6)?;
    Some(SavedGrid {
        visible: *d.get(at + 4)? != 0,
        snap: *d.get(at + 5)? != 0,
        spacing: if spacing.is_finite() && spacing > 0.0 { spacing } else { 0.0 },
    })
}

/// The look the model is shown with. The model's data (`ModelObjects/ObjectData`) starts with its
/// manager, then its first level:
/// in the user's files the level's name ("Niveau 1") is followed by the look's name, indented by
/// three spaces ("   MDF"), or by nothing at all.
fn read_look(d: &[u8]) -> Option<String> {
    let guid = |t: &str| t.len() == 36 && t.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let mut texts = Vec::new();
    let mut i = 0;
    while i + 4 < d.len() && texts.len() < 4 {
        match text_at(d, i) {
            Some((t, end)) => {
                if !t.is_empty() && !guid(&t) {
                    texts.push(t);
                }
                i = end;
            }
            None => i += 1,
        }
    }
    texts.get(1).filter(|t| t.starts_with(' ')).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// The guide lines in the document's data. The manager (`vcGuideLineManager`,
/// version 1) writes whether they're shown, how many there are, then each as an object: the
/// first with its class name, the others with a reference to it. Each guide (version 2 or less)
/// is its point and direction (two numbers each), its angle, its kind, from version 2 a flag,
/// then a 16-byte mark.
fn read_guides(d: &[u8]) -> (bool, Vec<SavedGuide>) {
    let name = b"vcGuideLineManager";
    let Some(at) = d.windows(name.len()).position(|w| w == name) else { return (true, Vec::new()) };
    let mut i = at + name.len();
    let Some(version) = u32_at(d, i) else { return (true, Vec::new()) };
    if version > 1 {
        return (true, Vec::new());
    }
    let shown = d.get(i + 4).is_none_or(|b| *b != 0);
    let Some(count) = u32_at(d, i + 5) else { return (shown, Vec::new()) };
    i += 9;
    let mut out = Vec::new();
    for _ in 0..count.min(10_000) {
        // A new class: 0xFFFF, its schema, its name's length and name. A known one: a tag with the top bit.
        match u16_at(d, i) {
            Some(0xFFFF) => {
                let Some(len) = u16_at(d, i + 4) else { break };
                i += 6 + len as usize;
            }
            Some(tag) if tag & 0x8000 != 0 => i += 2,
            _ => break,
        }
        let Some(v) = u32_at(d, i) else { break };
        if v > 2 {
            break;
        }
        let (Some(px), Some(py), Some(dx), Some(dy), Some(angle), Some(kind)) =
            (f64_at(d, i + 4), f64_at(d, i + 12), f64_at(d, i + 20), f64_at(d, i + 28), f64_at(d, i + 36), u32_at(d, i + 44))
        else {
            break;
        };
        i += 48 + if v > 1 { 1 + 16 } else { 0 };
        out.push(SavedGuide { point: [px, py], direction: [dx, dy], angle, kind });
    }
    (shown, out)
}

/// The ways of ordering shapes in a setting such as "V1|3|0|2|6|": a version, how many, then each.
fn sequence_list(text: &str) -> Vec<u32> {
    let mut parts = text.split('|');
    if parts.next() != Some("V1") {
        return Vec::new();
    }
    let Some(count) = parts.next().and_then(|n| n.parse::<usize>().ok()) else { return Vec::new() };
    // Codes above the last known one are ignored.
    parts.take(count).filter_map(|p| p.parse().ok()).filter(|code| *code <= 10).collect()
}

fn read_options(settings: &[(String, Setting)], kind: &str) -> SavedOptions {
    let get = |name: &str| settings.iter().find(|(n, _)| n == name).map(|(_, v)| v);
    let flag = |name: &str| matches!(get(name), Some(Setting::Flag(true)));
    let num = |name: &str| match get(name) {
        Some(Setting::Number(v)) => Some(*v),
        _ => None,
    };
    let whole = |name: &str| match get(name) {
        Some(Setting::Whole(v)) => Some(*v),
        _ => None,
    };
    // The settings of a neighbouring toolpath can be in reach, so only its own kind's names count.
    let pocket = kind == "Pocket";
    let drill = kind == "Drill";
    let text = |name: &str| match get(name) {
        Some(Setting::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    SavedOptions {
        // Checked on the jobs' own moves: 0 turns the way a climb cut does, 1 the other way.
        climb: whole(if pocket { "_pkpdCutDirection" } else { "_ppdCutDirection" }).map(|d| d == 0),
        tabs: flag("_ppdUseTabs"),
        tab_length: num("_ppdTabLength"),
        tab_thickness: num("_ppdTabThickness"),
        tab_count: whole("tabsNumTabs").map(|n| n as usize),
        ramp: if pocket { flag("_pkpdDoRamping") } else { flag("_mcrdDoRamping") },
        ramp_kind: if pocket { None } else { whole("_mcrdRampingType") },
        ramp_distance: if pocket { num("_pkpdRampDistance") } else { num("_mcrdRampingDistance") },
        ramp_by_angle: !pocket && whole("_mcrdRampingConstraint") == Some(1),
        ramp_angle: num("_mcrdRampingAngle"),
        ramp_angle_limit: num("_mcrdRampingAngleMaxDistance"),
        ramp_on_lead: flag("_mcrdRampOnLeadIn"),
        // The file calls the "add leads" tick by this name.
        lead: flag("_mcldDoRamping"),
        lead_circular: whole("_mcldLeadType") == Some(1),
        lead_length: num("_mcldLeadLength"),
        lead_angle: num("_mcldLinearAngle"),
        lead_radius: num("_mcldCircularRadius"),
        lead_out: flag("_mcldDoLeadOut"),
        overcut: num("_mcldOvercutDistance"),
        last_pass: flag("lpaDoFullPass"),
        last_allowance: num("lpaAllowance"),
        last_reverse: flag("lpaReverse"),
        sharp_corners: flag("_ppdSquareCorners"),
        // Older files spell this one differently; where both are there, the newer spelling counts.
        keep_starts: match get("_ppdKeepStartPoints") {
            Some(Setting::Flag(v)) => *v,
            _ => flag("_ppdKeepStatrPoints"),
        },
        nearest_start: if flag("_ppdUseNearestPoint") { whole("_ppdNearestPointPosition") } else { None },
        peck: flag("_dpdPeckDrill"),
        retract_gap: num("_dpdRetractGap"),
        raster: flag("_pkpdDoRaster"),
        raster_angle: num("_pkpdRasterAngle"),
        // Newer files use the longer name; where there's both, it counts.
        profile_pass: whole("_pkpdProfilePassType").or(whole("_pkpdProfileType")),
        raster_allowance: num("_pkpdRasterAllowance"),
        raster_second: flag("_pkpdDo2ndRaster"),
        last_thickness: if flag("_mctddUseLastPassThickness") { num("_mctddLastPassThickness") } else { None },
        keep_exact: flag("_mctddKeepToolStepdown"),
        zigzag_open: flag("_ppdZigZagOpen"),
        area_clear: flag("_pkpdUseAreaClearTool"),
        sequence: text("_mcsdSequenceOptions").map_or_else(Vec::new, sequence_list),
        selection_order: flag(if pocket {
            "_pkpdUseSelectionOrder"
        } else if drill {
            "_dpdUseSelectionOrder"
        } else {
            "_ppdUseSelectionOrder"
        }),
        flat_depth: if kind == "VCarveToolpath" && flag("_vcpdDoFlatBottom") { num("_vcpdFlatDepth") } else { None },
        special: if pocket {
            whole("_pkpdPocketMode").is_some_and(|m| m != 0) || flag("_pkpdDoEngraving") || flag("_pkpdUseNoseCone")
        } else if kind.starts_with("Profile") {
            whole("_ppdProfileMode").is_some_and(|m| m != 0) || flag("_ppdDoEngraving") || flag("_ppdUseNoseCone") || flag("_ppdDoFluting")
        } else {
            false
        },
    }
}

/// Follows the moves stored from `at` on, the first without its size in front of it.
/// Returns them and where they end.
fn read_moves(d: &[u8], at: usize, total: usize) -> Option<(Stored, usize)> {
    let end = at.checked_add(total)?;
    let mut out = Stored { moves: Vec::new(), steps: Vec::new(), dwell: 0.0 };
    let f32_at = |q: usize| -> Option<f64> {
        let v = f32::from_le_bytes(d.get(q..q + 4)?.try_into().ok()?) as f64;
        v.is_finite().then_some(v)
    };
    let corner = |q: usize| -> Option<[f64; 3]> { Some([f32_at(q)?, f32_at(q + 4)?, f32_at(q + 8)?]) };
    // A curve is a marker (kind 4) holding its end, then a head, then its many small sides.
    let mut arc_end: Option<[f64; 3]> = None;
    let mut sides_left = 0u32;
    // What each kind means: 2 fast travel, 8 going up, 9 and 10 at home are fast; 3 cuts, 7 goes down.
    // Others mark something without moving, or are the leftovers after the end.
    let apply = |out: &mut Stored, kind: u32, q: usize, arc_end: &mut Option<[f64; 3]>, sides_left: &mut u32| -> Option<()> {
        if kind >= 100 {
            return Some(());
        }
        let (from, to) = (corner(q)?, corner(q + 12)?);
        // 20 marks the same on a ramp: a corner turned while going down (a helical arc), its end
        // lower than its start (seen in the person's ramp test job; 21 of 21 kind-20 records come
        // right before an arc's head).
        if kind == 4 || kind == RAMP_ARC_KIND {
            *arc_end = Some(to);
            return Some(());
        }
        let fast = matches!(kind, 2 | 8 | 9 | 10);
        // 18 is a join (move type 14): across at one depth from cut to cut.
        let join = kind == JOIN_KIND;
        let moved = (from[0] - to[0]).abs() + (from[1] - to[1]).abs() + (from[2] - to[2]).abs() > crate::geom::SAME;
        if !(fast || moved) {
            return Some(());
        }
        out.moves.push((to, fast));
        if *sides_left > 0 {
            *sides_left -= 1;
        } else {
            out.steps.push(Step::Straight(Move { p: to, rapid: fast, join }));
        }
        Some(())
    };
    let first = u32_at(d, at)?;
    if first != 9 {
        return None;
    }
    apply(&mut out, first, at + 4, &mut arc_end, &mut sides_left)?;
    let mut q = at + 28;
    while q < end {
        let size = u32_at(d, q)?;
        // A curve's marker with no head after it is a straight cut after all.
        if size != 0x58 {
            if let Some(to) = arc_end.take() {
                out.moves.push((to, false));
                out.steps.push(Step::Straight(Move { p: to, rapid: false, join: false }));
            }
        }
        match size {
            0x20 => {
                apply(&mut out, u32_at(d, q + 4)?, q + 8, &mut arc_end, &mut sides_left)?;
                q += 32;
            }
            0x58 => {
                let bulge = f64_at(d, q + 12)?;
                let centre = [f32_at(q + 20)?, f32_at(q + 24)?];
                let count = u32_at(d, q + 52)?;
                match arc_end.take() {
                    Some(end_at) if count > 0 && count < 1_000_000 => {
                        out.steps.push(Step::Arc { end: end_at, centre, counter_clockwise: bulge > 0.0 });
                        // This head holds the first side; the rest follow as usual.
                        sides_left = count;
                    }
                    _ => return None,
                }
                apply(&mut out, u32_at(d, q + 60)?, q + 64, &mut arc_end, &mut sides_left)?;
                q += 88;
            }
            0x28 => {
                // A pause, then the move after it.
                out.dwell = out.dwell.max(f64_at(d, q + 4)?);
                apply(&mut out, u32_at(d, q + 12)?, q + 16, &mut arc_end, &mut sides_left)?;
                q += 40;
            }
            _ => return None,
        }
    }
    (q == end + 28).then_some((out, q))
}

fn text_at(d: &[u8], at: usize) -> Option<(String, usize)> {
    if d.get(at..at + 3)? != [0xFF, 0xFE, 0xFF] {
        return None;
    }
    // The length takes one byte; 0xFF means a two-byte length follows, and 0xFFFF a four-byte one,
    // so text of 255 letters or more (a toolpath's notes, say) reads too.
    let (len, from) = match *d.get(at + 3)? {
        0xFF => match u16_at(d, at + 4)? {
            0xFFFF => (u32_at(d, at + 6)? as usize, at + 10),
            n => (n as usize, at + 6),
        },
        n => (n as usize, at + 4),
    };
    let raw = d.get(from..from.checked_add(len.checked_mul(2)?)?)?;
    let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some((String::from_utf16_lossy(&units), from + len * 2))
}

/// The settings written after a toolpath's moves: a name, a type, then a value.
fn read_settings(d: &[u8]) -> Vec<(String, Setting)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 < d.len() {
        if let Some((name, after)) = text_at(d, i) {
            let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if plain {
                let value = match u32_at(d, after) {
                    Some(0) => f64_at(d, after + 4).map(|v| (Setting::Number(v), after + 12)),
                    Some(1) => u32_at(d, after + 4).map(|v| (Setting::Whole(v), after + 8)),
                    Some(2) => d.get(after + 4).map(|v| (Setting::Flag(*v != 0), after + 5)),
                    Some(3) => text_at(d, after + 4).map(|(t, e)| (Setting::Text(t), e)),
                    _ => None,
                };
                if let Some((v, e)) = value {
                    out.push((name, v));
                    i = e;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// The tool's record just before a toolpath's moves, the last if there are several.
fn read_tool(d: &[u8]) -> Option<SavedTool> {
    let mut found = None;
    let mut i = 0;
    while i + 80 < d.len() {
        // Version 2, the kind (0 ball nose, 1 end mill, 3 V-bit...), the radius and tip height as
        // floats, then the rest. Only end mills were read before: a V-bit's tip height isn't 0.
        let kind = d[i + 4];
        let tip_ok = || {
            let (r, h) =
                // Slices of exactly four bytes, inside `d` as the loop keeps 80 bytes ahead.
                (f32::from_le_bytes(d[i + 8..i + 12].try_into().unwrap()), f32::from_le_bytes(d[i + 12..i + 16].try_into().unwrap()));
            r.is_finite() && h.is_finite() && (0.0..1000.0).contains(&r) && (0.0..1000.0).contains(&h)
        };
        if d[i..i + 4] == [2, 0, 0, 0] && kind < TOOL_KINDS && d[i + 5..i + 8] == [0, 0, 0] && d[i + 17..i + 20] == [0, 0, 0] && tip_ok() {
            let at = i + 21;
            // The byte before the diameter gives the tool's units: 1 millimetres, 0 inches (an
            // inch tool keeps its sizes, rates and tip in inches; the person's flat V-Carve test).
            let k = if d[i + 20] == 0 { crate::formula::MM_PER_INCH } else { 1.0 };
            let (dia, pass, step, feed, plunge) =
                (f64_at(d, at)? * k, f64_at(d, at + 8)? * k, f64_at(d, at + 16)? * k, f64_at(d, at + 24)? * k, f64_at(d, at + 32)? * k);
            let number = u32_at(d, at + 40)?;
            let rpm = u32_at(d, at + 44)?;
            let len = u32_at(d, at + 52)? as usize;
            // The same bytes turn up by chance elsewhere, with numbers no tool would have.
            if (SMALLEST_TOOL..1000.0).contains(&dia) && pass >= 0.0 && len < 200 {
                if let Some(raw) = d.get(at + 56..at + 56 + len) {
                    // The file's own text ends in a zero, which must not reach a machine file.
                    let name: String = raw.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
                    let tip = (
                        // Four bytes, inside `d` as the loop keeps 80 bytes ahead.
                        f32::from_le_bytes(d[i + 8..i + 12].try_into().unwrap()) * k as f32,
                        f32::from_le_bytes(d[i + 12..i + 16].try_into().unwrap()) * k as f32,
                    );
                    // Just after the name, the stepover it clears with between V-carve
                    // passes (every saved tool has one: 0.794 for a 3.175 mm V-bit).
                    let clear_step = f64_at(d, at + 56 + len).filter(|v| v.is_finite() && (0.0..1000.0).contains(v)).unwrap_or(0.0) * k;
                    found = Some(SavedTool {
                        name,
                        kind: kind as u32,
                        tip,
                        number,
                        dia,
                        pass_depth: pass,
                        stepover: step,
                        feed,
                        plunge,
                        rpm,
                        clear_step,
                    });
                    i = at + 56 + len;
                    continue;
                }
            }
        }
        i += 1;
    }
    found
}

/// Height, gap and home. They sit just before a group of moves, ahead of `at`,
/// and the home position is the one the moves start from.
fn read_heights(d: &[u8], at: usize, home: [f64; 3]) -> Option<(f64, f64)> {
    let mut wanted = [0u8; 12];
    for (i, v) in home.iter().enumerate() {
        wanted[i * 4..i * 4 + 4].copy_from_slice(&(*v as f32).to_le_bytes());
    }
    let from = at.saturating_sub(64);
    let window = d.get(from..at)?;
    let found = window.windows(12).rposition(|w| w == wanted)?;
    let place = (from + found).checked_sub(16)?;
    let (safe, gap) = (f64_at(d, place)?, f64_at(d, place + 8)?);
    (safe.is_finite() && gap.is_finite() && safe.abs() < 1e6 && gap.abs() < 1e6).then_some((safe, gap))
}

/// Pockets list their shapes just ahead of their settings instead. Takes the nearest list there.
fn sources_ahead_of(d: &[u8], from: usize, head: usize) -> Vec<[u8; 16]> {
    for start in (from..head.saturating_sub(24)).rev() {
        if d[start..start + 5] != [2, 0, 0, 0, 0] {
            continue;
        }
        let Some(n) = u32_at(d, start + 5).map(|n| n as usize).filter(|n| *n >= 1) else { continue };
        let end = start + 9 + n.saturating_mul(16);
        if end <= head {
            return d[start + 9..end].chunks_exact(16).map(|c| c.try_into().unwrap_or([0; 16])).collect();
        }
    }
    Vec::new()
}

/// Finds the shapes a group says it came from, written just ahead of its size.
fn group_sources(d: &[u8], size_at: usize) -> (usize, Vec<[u8; 16]>) {
    for n in 0..20_000usize {
        let Some(start) = size_at.checked_sub(9 + n * 16) else { break };
        if d[start..start + 5] == [2, 0, 0, 0, 0] && u32_at(d, start + 5) == Some(n as u32) {
            let marks = d[start + 9..size_at].chunks_exact(16).map(|c| c.try_into().unwrap_or([0; 16])).collect();
            return (start, marks);
        }
    }
    (size_at, Vec::new())
}

fn find_groups(d: &[u8]) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut i = 0;
    while i + 40 < d.len() {
        // A size, then the first record, always "at home", then the size of the next.
        if d[i + 4..i + 8] == [9, 0, 0, 0] && matches!(u32_at(d, i + 32), Some(0x20 | 0x58 | 0x28)) {
            if let Some(total) = u32_at(d, i).map(|t| t as usize).filter(|t| *t >= 28 && i + 8 + *t <= d.len() + 28) {
                if let Some((stored, end)) = read_moves(d, i + 4, total) {
                    let (start, sources) = group_sources(d, i);
                    groups.push(Group { start, sources, stored, end });
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    groups
}

/// Every toolpath in a project's toolpath stream. Most are one group of moves with their
/// settings after them. A pocket or V-carve has its settings first, then several groups.
fn read_toolpaths(d: &[u8]) -> Vec<SavedToolpath> {
    let groups = find_groups(d);
    let label: Vec<u8> = "ToolpathType".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let heads: Vec<usize> =
        d.windows(label.len()).enumerate().filter(|(_, w)| *w == label.as_slice()).map(|(i, _)| i.saturating_sub(4)).collect();
    // Which settings go with each group. A group's own settings follow it directly. Settings
    // with a tool between them and the group belong to the toolpath that starts there.
    let mut owner: Vec<Option<usize>> = Vec::with_capacity(groups.len());
    let mut follows: Vec<bool> = Vec::with_capacity(groups.len());
    for (k, g) in groups.iter().enumerate() {
        let next = groups.get(k + 1).map_or(d.len(), |n| n.start);
        // Parts of a pocket say nothing about their shapes, and never have settings of their own.
        let whole = !g.sources.is_empty();
        let after = heads.iter().position(|h| *h >= g.end && *h < next).filter(|i| whole && read_tool(&d[g.end..heads[*i]]).is_none());
        follows.push(after.is_some());
        let claimed = |i: usize| owner.iter().zip(&follows).any(|(o, f): (&Option<usize>, &bool)| *o == Some(i) && *f);
        let earlier = heads.iter().rposition(|h| *h < g.start).filter(|i| !claimed(*i));
        owner.push(after.or(earlier));
    }
    let mut out: Vec<SavedToolpath> = Vec::new();
    let mut seen: Vec<Option<usize>> = Vec::new();
    let mut before = 0;
    for (k, g) in groups.iter().enumerate() {
        let tool = read_tool(&d[before..g.start]);
        before = g.end;
        // Further groups of the same toolpath carry on from the one before.
        if k > 0 && owner[k].is_some() && seen.last() == Some(&owner[k]) {
            if let Some(last) = out.last_mut() {
                let trim = |moves: &[([f64; 3], bool)]| moves[1..moves.len().saturating_sub(1).max(1)].to_vec();
                last.moves.pop();
                last.steps.pop();
                last.moves.extend(trim(&g.stored.moves));
                last.moves.extend(g.stored.moves.last().copied());
                if g.stored.steps.len() > 1 {
                    last.steps.extend_from_slice(&g.stored.steps[1..]);
                }
                last.sources.extend_from_slice(&g.sources);
                last.dwell = last.dwell.max(g.stored.dwell);
                continue;
            }
        }
        seen.push(owner[k]);
        let next = groups.get(k + 1).map_or(d.len(), |n| n.start);
        let settings = owner[k].map_or_else(Vec::new, |index| {
            // Some settings, the name among them, come just ahead of the type.
            if follows[k] {
                return read_settings(&d[g.end..next]);
            }
            let head = heads[index];
            let mut found = read_settings(&d[head..next.min(head + 40_000)]);
            // Nearest first, and only back to where the toolpath before it ended.
            let back = if k > 0 { groups[k - 1].end.min(head) } else { head.saturating_sub(40_000) };
            let mut earlier = read_settings(&d[back.max(head.saturating_sub(40_000))..head]);
            earlier.reverse();
            found.extend(earlier);
            found
        });
        let find = |tail: &str| settings.iter().find(|(n, _)| n.ends_with(tail)).map(|(_, v)| v);
        let number = |tail: &str| match find(tail) {
            Some(Setting::Number(v)) => *v,
            _ => 0.0,
        };
        let name = match find("ToolpathName") {
            Some(Setting::Text(t)) => t.clone(),
            _ => format!("Toolpath {}", out.len() + 1),
        };
        let kind = match find("ToolpathType") {
            Some(Setting::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let uses_dwell = !matches!(find("UseDwell"), Some(Setting::Flag(false)));
        let notes = match find("ToolpathNotes") {
            Some(Setting::Text(t)) => t.clone(),
            _ => String::new(),
        };
        let home = g.stored.moves.first().map_or([0.0; 3], |m| m.0);
        let (safe_z, plunge_gap) = read_heights(d, g.start, home).unwrap_or((5.0, 1.0));
        let options = read_options(&settings, &kind);
        out.push(SavedToolpath {
            notes,
            name,
            kind,
            options,
            tool,
            start_depth: number("StartDepth"),
            cut_depth: number("CutDepth"),
            // The last pass has an allowance of its own, written first.
            allowance: settings
                .iter()
                .find_map(|(n, v)| match v {
                    Setting::Number(a) if n.ends_with("Allowance") && !n.starts_with("lpa") && !n.contains("Raster") => Some(*a),
                    _ => None,
                })
                .unwrap_or(0.0),
            dwell: if uses_dwell { g.stored.dwell } else { 0.0 },
            passes: settings
                .iter()
                .find_map(|(_, v)| match v {
                    Setting::Text(t) => pass_list(t, number("CutDepth")),
                    _ => None,
                })
                .unwrap_or_default(),
            sources: if g.sources.is_empty() && !follows[k] {
                let back = if k > 0 { groups[k - 1].end } else { 0 };
                owner[k].map_or_else(Vec::new, |index| sources_ahead_of(d, back.min(heads[index]), heads[index]))
            } else {
                g.sources.clone()
            },
            moves: g.stored.moves.clone(),
            steps: g.stored.steps.clone(),
            safe_z,
            plunge_gap,
            home,
        });
    }
    out
}

/// Reads a list of pass depths such as "3.45;6.9;10.35;13.8;". Only one that goes down in steps
/// and ends exactly at the cut depth counts as one. Both count from the start depth.
fn pass_list(text: &str, cut: f64) -> Option<Vec<f64>> {
    if !text.contains(';') {
        return None;
    }
    let list: Vec<f64> = text.split(';').filter(|s| !s.trim().is_empty()).map(|s| s.trim().parse().ok()).collect::<Option<_>>()?;
    let (first, last) = (*list.first()?, *list.last()?);
    let rising = list.windows(2).all(|w| w[1] > w[0]);
    (rising && first > 0.0 && (last - cut).abs() < crate::geom::NEAR).then_some(list)
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn f64_at(d: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}

/// Where each text block starts, as `text_blocks` reads it (the class name's position; the
/// record's header 8 bytes on). The archive names a class only the first time it
/// writes one; every later text block is brought in by the class's number instead (`0x8000` and
/// the number), so those are found by their header (version 7 or 8, two marks, eight zeros,
/// 0x82, 0x2a) followed by the block's own settings (`_txtAL_Version`) before any other record.
/// A job of the person's with four texts named the class once: three of them were missing.
fn text_block_starts(d: &[u8]) -> Vec<usize> {
    let tag = b"txtBlock";
    let mut starts: Vec<usize> = d.windows(tag.len()).enumerate().filter(|(_, w)| *w == tag.as_slice()).map(|(i, _)| i).collect();
    let settings: Vec<u8> = "_txtAL_Version".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut seen = 0;
    while let Some(found) = d.get(seen..).and_then(|rest| rest.windows(settings.len()).position(|w| w == settings.as_slice())) {
        let at = seen + found;
        seen = at + settings.len();
        // A block named in full already has its start.
        if starts.iter().any(|&t| t < at && at - t < 400) {
            continue;
        }
        // The nearest header before it, within a record's head.
        let head = (at.saturating_sub(400)..at.saturating_sub(44)).rev().find(|&a| {
            matches!(u32_at(d, a), Some(7 | 8))
                && d.get(a + 36..a + 44) == Some(&[0u8; 8][..])
                && u32_at(d, a + 44) == Some(0x82)
                && u32_at(d, a + 48) == Some(0x2a)
                && a >= 2
                && u16_at(d, a - 2).is_some_and(|v| v & 0x8000 != 0)
        });
        if let Some(a) = head {
            let t = a - 8;
            if !starts.contains(&t) {
                starts.push(t);
            }
        }
    }
    starts.sort_unstable();
    starts
}

/// The letters of each text block (`txtBlock`), placed where the job's moves put them, with the
/// block's own mark and its layer's mark. The block holds lines (version
/// 1, its words, then the font and sizes, no position), lines words (version 1, letters), words
/// letters (`txtChar`, version 4): the character, the font, the letter's
/// advance, its outlines centred on 0, then where its middle stands past the pen,
/// a value that isn't a shift along the line (applied that way it breaks the spacing of
/// the 18-line text job), the font size three times, its width and 1.0. The pen moves on
/// by each advance along the base line (`txtBaseCurve`), the first letter's left edge at its
/// start: on the person's test the line is exactly as long as the letters reach. The base line is
/// the first line's; the others go down `LINE_PITCH` times the font size apart. The whole block then goes through the 2 × 3 matrix written after the
/// base line.
fn text_blocks(d: &[u8]) -> Vec<TextBlock> {
    let starts = text_block_starts(d);
    starts.iter().enumerate().filter_map(|(k, &t)| text_block(d, t, starts.get(k + 1).copied().unwrap_or(d.len()))).collect()
}

/// The text block written from `t` up to `end`; none when its lines, its base line or its
/// letters' outlines can't be found.
fn text_block(d: &[u8], t: usize, end: usize) -> Option<TextBlock> {
    let (mark, layer) = (d.get(t + 12..t + 28)?, d.get(t + 28..t + 44)?);
    // Both were taken 16 bytes long just above.
    let (mark, layer): ([u8; 16], [u8; 16]) = (mark.try_into().unwrap(), layer.try_into().unwrap());
    let line_starts = text_line_starts(d, t, end);
    if line_starts.is_empty() {
        return None;
    }
    let (base_tag, base, m) = text_base_line(d, t, end)?;
    if base.pts.len() < 2 {
        return None;
    }
    let letters = text_letters(d, t, base_tag);
    let mut layout = TextLayout::new(&base, &m, text_justify(d, t, end));
    for (i, &(from, adv)) in letters.iter().enumerate() {
        let in_line = line_starts.partition_point(|l| *l < from).saturating_sub(1);
        if in_line != layout.line {
            layout.new_line(in_line);
        }
        let to = letters.get(i + 1).map_or(base_tag, |l| l.0);
        let (outlines, last) = letter_outlines(d, from, to);
        if !outlines.is_empty() {
            layout.put(d, outlines, last);
        }
        layout.s += adv;
    }
    layout.end_line();
    (!layout.paths.is_empty()).then_some((mark, layer, layout.paths, t))
}

/// How long the archive's class tag at `at` is, when it brings in the class `name`: named in
/// full (`0xFFFF`, a version, the name's length, the name) or by the class's number.
fn class_tag_len(d: &[u8], at: usize, name: &[u8]) -> Option<usize> {
    let t = u16_at(d, at)?;
    if t == 0xFFFF {
        (u16_at(d, at + 4)? as usize == name.len() && d.get(at + 6..at + 6 + name.len())? == name).then_some(6 + name.len())
    } else {
        (t & 0x8000 != 0).then_some(2)
    }
}

/// Where each line of the block starts: a line's version 1 and word count, then its first word's
/// tag, version 1 and letter count, then the first letter's tag and version 4.
fn text_line_starts(d: &[u8], t: usize, end: usize) -> Vec<usize> {
    (t..end.saturating_sub(40))
        .filter(|&p| {
            u32_at(d, p) == Some(1)
                && u32_at(d, p + 4).is_some_and(|n| (1..=1000).contains(&n))
                && class_tag_len(d, p + 8, b"txtWord").is_some_and(|w| {
                    let q = p + 8 + w;
                    u32_at(d, q) == Some(1)
                        && u32_at(d, q + 4).is_some_and(|n| (1..=1000).contains(&n))
                        && class_tag_len(d, q + 8, b"txtChar").is_some_and(|c| u32_at(d, q + 8 + c) == Some(4))
                })
        })
        .collect()
}

/// The block's base line: where its tag is, the line, and the 2 × 3 matrix written after it. It
/// is named the first time, afterwards brought in by its class's number.
fn text_base_line(d: &[u8], t: usize, end: usize) -> Option<(usize, Path, Vec<f64>)> {
    let region = &d[t..end];
    let find = |name: &[u8]| region.windows(name.len()).position(|w| w == name).map(|p| p + t);
    let matrix = |e: usize| -> Option<Vec<f64>> {
        let m: Vec<f64> = (0..6).filter_map(|i| f64_at(d, e + 31 + 8 * i)).collect();
        (m.len() == 6 && f64_at(d, e + 95) == Some(1.0)).then_some(m)
    };
    let named = find(b"txtBaseCurve").and_then(|b| {
        let (base, e) = (b + 12..(b + 80).min(end)).find_map(|p| outline_at(d, p))?;
        Some((b, base, matrix(e)?))
    });
    named.or_else(|| {
        (t + 44..end.saturating_sub(100)).find_map(|p| {
            if !u16_at(d, p).is_some_and(|v| v & 0x8000 != 0 && v != 0xFFFF) {
                return None;
            }
            let (base, e) = (p + 2..(p + 70).min(end)).find_map(|q| outline_at(d, q))?;
            (base.pts.len() >= 2).then_some(())?;
            Some((p, base, matrix(e)?))
        })
    })
}

/// The block's letters, in order: where each one's outlines start, and its advance.
fn text_letters(d: &[u8], t: usize, base_tag: usize) -> Vec<(usize, f64)> {
    let mut letters: Vec<(usize, f64)> = Vec::new();
    let mut q = t;
    while q + 12 < base_tag {
        let header = u32_at(d, q) == Some(4)
            && d[q + 8..q + 11] == [0xff, 0xfe, 0xff]
            && u32_at(d, q + 4).is_some_and(|c| (1..0x11_0000).contains(&c));
        let tagged = q >= 7 && (&d[q - 7..q] == b"txtChar" || u16_at(d, q - 2).is_some_and(|v| v & 0x8000 != 0));
        let n = d[q + 11] as usize;
        if header && tagged && n < 255 {
            if let Some(adv) = f64_at(d, q + 12 + 2 * n).filter(|v| v.is_finite() && (0.0..1e4).contains(v)) {
                letters.push((q + 20 + 2 * n, adv));
                q += 20 + 2 * n;
                continue;
            }
        }
        q += 1;
    }
    letters
}

/// How the block's lines sit along the base line (`_txtAL_text_justify`): 0 from its start
/// (the person's test, exact), 2 in its middle (a word on one of the person's plates: 3.81 each
/// side against 3.82 in its saved moves), 1 against its end (estimated).
fn text_justify(d: &[u8], t: usize, end: usize) -> u32 {
    let name: Vec<u8> = "_txtAL_text_justify".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    d[t..end]
        .windows(name.len())
        .position(|w| w == name.as_slice())
        .and_then(|p| {
            let at = t + p + name.len();
            (u32_at(d, at) == Some(1)).then(|| u32_at(d, at + 4)).flatten()
        })
        .unwrap_or(0)
}

/// A letter's outlines, written from `from` and before `to`, and where the last one ends.
fn letter_outlines(d: &[u8], from: usize, to: usize) -> (Vec<Path>, usize) {
    let mut outlines = Vec::new();
    let mut p = from;
    let mut last = from;
    while p + 40 < to {
        match outline_at(d, p) {
            Some((path, e)) if e <= to => {
                outlines.push(path);
                p = e;
                last = e;
            }
            _ => p += 1,
        }
    }
    (outlines, last)
}

/// Where an outline's own data starts after its archive class tag at `at`: a class already met is
/// `0x8000` and its number; a new one is `0xFFFF`, its version, the name's length and the name, which must be
/// `vdContour`. A contour is written this way after the object's own header (contour version 2; header version 8: two marks of 16 bytes,
/// then numbers).
fn contour_body(d: &[u8], at: usize) -> Option<usize> {
    let tag = u16_at(d, at)?;
    if tag == 0xFFFF {
        let len = u16_at(d, at + 4)? as usize;
        (d.get(at + 6..at + 6 + len)? == b"vdContour".as_slice()).then_some(at + 6 + len)
    } else if tag & 0x8000 != 0 {
        Some(at + 2)
    } else {
        None
    }
}

/// Reads one outline at `at`, returning it and where it ends.
/// Everything is checked, so that bytes that only look like an outline are turned down.
fn outline_at(d: &[u8], at: usize) -> Option<(Path, usize)> {
    outline_spans_at(d, at).map(|(path, end, _)| (path, end))
}

/// An outline as `outline_at` reads it, with where each of its pieces starts and ends among its
/// points (counted before a closed outline's last point, its first again, is dropped).
fn outline_spans_at(d: &[u8], at: usize) -> Option<OutlineSpans> {
    let version = u32_at(d, at)?;
    if !(4..=12).contains(&version) {
        return None;
    }
    if !(f64_at(d, at + 8)? > 0.0 && f64_at(d, at + 8)? < 10.0) {
        return None;
    }
    let count = u32_at(d, at + 26)? as usize;
    if count == 0 || count > 5_000_000 {
        return None;
    }
    let mut q = at + 30;
    let mut pts: Vec<P> = Vec::new();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let point = |q: usize| -> Option<P> {
        let (x, y) = (f64_at(d, q)?, f64_at(d, q + 8)?);
        (x.is_finite() && y.is_finite() && x.abs() < 1e8 && y.abs() < 1e8).then_some([x, y])
    };
    for _ in 0..count {
        // Older files name each piece by its class, newer ones by one byte.
        let kind = if version >= 5 {
            q += 1;
            *d.get(q - 1)?
        } else {
            let tag = u16_at(d, q)?;
            q += if tag == 0xFFFF { 6 + u16_at(d, q + 4)? as usize } else { 2 };
            2
        };
        if u32_at(d, q)? != 2 {
            return None;
        }
        let flag = u32_at(d, q + 4)?;
        let (a, b) = (point(q + 8)?, point(q + 32)?);
        q += 56;
        if u32_at(d, q)? != 1 {
            return None;
        }
        q += 4;
        match pts.last() {
            None => pts.push(a),
            Some(l) if (l[0] - a[0]).hypot(l[1] - a[1]) > 0.05 => return None,
            _ => {}
        }
        let first = pts.len() - 1;
        // Old files say straight or curved by the flag instead.
        let arc = if version >= 5 { kind == 1 } else { flag == 0 };
        match (kind, arc) {
            (_, true) => {
                let bulge = f64_at(d, q)?;
                q += 8;
                if !bulge.is_finite() {
                    return None;
                }
                // A project of this kind opens as a job in millimetres.
                pts.extend(bow_points(a, b, bulge, crate::geom::ARC_SAG_MM));
            }
            (2, false) if version >= 5 => {
                let (c1, c2) = (point(q)?, point(q + 16)?);
                q += 32;
                let steps = bezier_steps(a, c1, c2, b, crate::geom::ARC_SAG_MM);
                for i in 1..steps {
                    let t = i as f64 / steps as f64;
                    let u = 1.0 - t;
                    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    pts.push([
                        w[0] * a[0] + w[1] * c1[0] + w[2] * c2[0] + w[3] * b[0],
                        w[0] * a[1] + w[1] * c1[1] + w[2] * c2[1] + w[3] * b[1],
                    ]);
                }
            }
            (0, false) | (2, false) => {}
            _ => return None,
        }
        pts.push(b);
        spans.push((first, pts.len() - 1));
    }
    let meets = (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < 1e-3;
    if meets && pts.len() > 3 {
        pts.pop();
        return Some((Path::closed(pts), q, spans));
    }
    Some((Path::open(pts), q, spans))
}

/// The tabs put on a shape, read after its outline: the outline ends at `end`, then come a mark
/// of 16 bytes, `FF FF FF FF 00 00`, the number of tabs and each tab (`vcToolpathTab`: its place
/// on the outline, a contour carriage of version 1 with the piece it is on and how far along
/// that piece from 0 to 1, then the tab's own version, 1). Each
/// comes back as a point on the outline, found on its points `spans` mark out. Nothing when the
/// bytes there are anything else.
fn tabs_after(d: &[u8], end: usize, pts: &[P], spans: &[(usize, usize)], closed: bool) -> Vec<P> {
    let mut out = Vec::new();
    if d.get(end + 16..end + 22) != Some(&[0xFF, 0xFF, 0xFF, 0xFF, 0, 0][..]) {
        return out;
    }
    let Some(count) = u32_at(d, end + 22) else { return out };
    if count > 10_000 {
        return out;
    }
    let mut q = end + 26;
    let n = pts.len();
    let at = |i: usize| if closed && i == n { pts[0] } else { pts[i.min(n - 1)] };
    for _ in 0..count {
        let Some(tag) = u16_at(d, q) else { return Vec::new() };
        if tag == 0xFFFF {
            let Some(len) = u16_at(d, q + 4) else { return Vec::new() };
            if d.get(q + 6..q + 6 + len as usize) != Some(b"vcToolpathTab".as_slice()) {
                return Vec::new();
            }
            q += 6 + len as usize;
        } else if tag & 0x8000 != 0 {
            q += 2;
        } else {
            return Vec::new();
        }
        // The place on the outline (version, piece,
        // parameter), then the tab's own version; both
        // refuse a version over 1.
        let (Some(place_version), Some(span), Some(t), Some(tab_version)) =
            (u32_at(d, q), u32_at(d, q + 4), f64_at(d, q + 8), u32_at(d, q + 16))
        else {
            return Vec::new();
        };
        if place_version > 1 || tab_version > 1 {
            return Vec::new();
        }
        q += 20;
        let Some(&(a, b)) = spans.get(span as usize) else { continue };
        if !(0.0..=1.0).contains(&t) || b <= a {
            continue;
        }
        // The piece's points are spaced evenly along its arc or curve, so t counts them.
        let place = a as f64 + t * (b - a) as f64;
        let k = (place.floor() as usize).min(b - 1);
        let f = place - k as f64;
        let (p0, p1) = (at(k), at(k + 1));
        out.push([p0[0] + (p1[0] - p0[0]) * f, p0[1] + (p1[1] - p0[1]) * f]);
    }
    out
}

/// Finds the layers: each one's place in the stream, its mark, its name and colour.
fn read_layers(d: &[u8]) -> Vec<(usize, [u8; 16], LayerInfo)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 24 < d.len() {
        // A small version number, 16 bytes of mark, then a name.
        if d[i] != 0 && d[i] < 10 && d[i + 1..i + 4] == [0, 0, 0] && d[i + 20..i + 23] == [0xFF, 0xFE, 0xFF] {
            let len = d[i + 23] as usize;
            let from = i + 24;
            if let Some(raw) = d.get(from..from + len * 2) {
                let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let name = String::from_utf16_lossy(&units);
                let after = from + len * 2;
                // Not a text's setting: its name starts with `_` (`_txtblkIsOnCurve`...) and the 16
                // bytes before it hold a string, not a mark. Taken for layers, those put the
                // shapes after them on layers of no name and a colour made of stray bytes (a big
                // job of the person's had 16 of them among its dimensions).
                let setting = name.starts_with('_') || d[i + 4..i + 20].windows(3).any(|w| w == [0xFF, 0xFE, 0xFF]);
                if let (Some(c), false) = (d.get(after..after + 3), setting) {
                    let mut mark = [0u8; 16];
                    mark.copy_from_slice(&d[i + 4..i + 20]);
                    out.push((i, mark, LayerInfo { name, color: [c[0], c[1], c[2]] }));
                    i = after;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

fn window_has(window: &[u8], mark: &[u8; 16]) -> bool {
    window.windows(16).any(|w| w == mark)
}

/// The place an object's record starts, given where its class is named or referred to.
fn record_after(d: &[u8], at: usize) -> Option<usize> {
    if d.get(at..at + 4)? == [0xFF, 0xFF, 1, 0] {
        let len = u16_at(d, at + 4)? as usize;
        return Some(at + 6 + len);
    }
    (u16_at(d, at)? & 0x8000 != 0).then_some(at + 2)
}

fn is_object(d: &[u8], at: usize, layers: &[[u8; 16]]) -> bool {
    matches!(u32_at(d, at), Some(7 | 8))
        && d.get(at + 36..at + 44) == Some(&[0u8; 8][..])
        && d.get(at + 20..at + 36).and_then(|m| <[u8; 16]>::try_from(m).ok()).is_some_and(|m| layers.contains(&m))
}

/// A head written for a shape kept in a group: where the layer's mark goes there is
/// another mark, no layer's (the 60 plate's two groups of 12 holes all carry the same one), and
/// the usual numbers follow (0x82, 0x2a). The record's class tag comes just before. Taken only
/// right after a group's count (`find_objects`).
fn in_group_head(d: &[u8], at: usize) -> bool {
    at >= 2
        && u16_at(d, at - 2).is_some_and(|t| t & 0x8000 != 0 && t != 0xFFFF)
        && u32_at(d, at + 44) == Some(0x82)
        && u32_at(d, at + 48) == Some(0x2a)
}

/// Every drawing object in the stream. A group is told by another object starting right after its head.
fn find_objects(d: &[u8], layers: &[[u8; 16]]) -> Vec<Object> {
    // A group's first shape may carry, where the layer's mark goes, a mark that is no layer's
    // (`in_group_head`): those marks count as layers too, then everything is read again.
    let mut extra: Vec<[u8; 16]> = Vec::new();
    for o in objects_with(d, layers) {
        let Some(after) = group_count_at(d, o.at) else { continue };
        let Some(r) = record_after(d, after.1) else { continue };
        if !is_object(d, r, layers)
            && matches!(u32_at(d, r), Some(7 | 8))
            && d.get(r + 36..r + 44) == Some(&[0u8; 8][..])
            && in_group_head(d, r)
        {
            if let Some(m) = d.get(r + 20..r + 36).and_then(|m| <[u8; 16]>::try_from(m).ok()) {
                if !extra.contains(&m) {
                    extra.push(m);
                }
            }
        }
    }
    if extra.is_empty() {
        return objects_with(d, layers);
    }
    let all: Vec<[u8; 16]> = layers.iter().copied().chain(extra).collect();
    objects_with(d, &all)
}

fn objects_with(d: &[u8], layers: &[[u8; 16]]) -> Vec<Object> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 44 <= d.len() {
        if !is_object(d, at, layers) {
            at += 1;
            continue;
        }
        let mark: [u8; 16] = d[at + 4..at + 20].try_into().unwrap_or([0; 16]);
        // Newer records have a version string with an identifier before the count.
        let count = group_count_at(d, at);
        let children = count.filter(|(_, next)| record_after(d, *next).is_some_and(|r| is_object(d, r, layers))).map(|(n, _)| n);
        let layer: [u8; 16] = d[at + 20..at + 36].try_into().unwrap_or([0; 16]);
        out.push(Object { at, mark, layer, children });
        at += 44;
    }
    out
}

/// Where a group head at `at` gives its count of shapes, and where they start.
fn group_count_at(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let after_head = if u32_at(d, at) == Some(8) {
        let marker = b"Vectric__Version";
        let window = &d[at + 44..(at + 340).min(d.len())];
        window.windows(marker.len()).position(|w| w == marker).map(|p| at + 44 + p + marker.len() + 8 + 36 + 4)
    } else {
        Some(at + 90 + 4)
    };
    after_head.and_then(|p| Some((u32_at(d, p)? as usize, p + 4))).filter(|(n, _)| (1..1_000_000).contains(n))
}

/// The shapes under each group, however deep. The objects a group owns follow it in order.
fn group_members(objects: &[Object]) -> std::collections::HashMap<[u8; 16], Vec<[u8; 16]>> {
    fn take(objects: &[Object], k: usize, into: &mut Vec<[u8; 16]>) -> usize {
        let Some(object) = objects.get(k) else { return k };
        let Some(count) = object.children else {
            into.push(object.mark);
            return k + 1;
        };
        let mut next = k + 1;
        for _ in 0..count {
            next = take(objects, next, into);
        }
        next
    }
    let mut members = std::collections::HashMap::new();
    for (k, object) in objects.iter().enumerate() {
        if object.children.is_some() {
            let mut list = Vec::new();
            take(objects, k, &mut list);
            members.insert(object.mark, list);
        }
    }
    members
}

/// The groups on the sheet: those not inside another. The objects a group owns follow it in order.
fn group_tree(objects: &[Object], layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>) -> Vec<SavedGroup> {
    fn item(objects: &[Object], k: usize, layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>) -> Option<(SavedItem, usize)> {
        let object = objects.get(k)?;
        let Some(count) = object.children else {
            return Some((SavedItem::Shape(object.mark), k + 1));
        };
        let mut items = Vec::new();
        let mut next = k + 1;
        for _ in 0..count {
            let Some((inner, after)) = item(objects, next, layer_of) else { break };
            items.push(inner);
            next = after;
        }
        Some((SavedItem::Group(SavedGroup { layer: layer_of(&object.layer), items }), next))
    }
    let mut groups = Vec::new();
    let mut k = 0;
    while let Some((found, next)) = item(objects, k, layer_of) {
        if let SavedItem::Group(group) = found {
            groups.push(group);
        }
        k = next;
    }
    groups
}

/// Invented project files, built in memory. Always compiled: the program's interface tests and
/// the whole-core tests build their files with these and live in other crates, where this
/// crate's `#[cfg(test)]` code doesn't exist. Nothing here reads a file.
mod samples {
    use super::P;

    /// What a compound file writes where there is nothing to point at: no sector, no neighbour (a table entry).
    const NONE: u32 = 0xFFFF_FFFF;

    fn dir_entry(name: &str, kind: u8, left: u32, right: u32, child: u32, start: u32, size: u32) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        let units: Vec<u16> = name.encode_utf16().collect();
        for (i, u) in units.iter().enumerate() {
            e[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        e[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
        e[66] = kind;
        e[68..72].copy_from_slice(&left.to_le_bytes());
        e[72..76].copy_from_slice(&right.to_le_bytes());
        e[76..80].copy_from_slice(&child.to_le_bytes());
        e[116..120].copy_from_slice(&start.to_le_bytes());
        e[120..124].copy_from_slice(&size.to_le_bytes());
        e
    }

    /// A compound file with its streams in two folders, written the plain way: no small-stream area.
    fn compound_with(material: &[u8], vectors: &[u8], toolpaths: &[u8]) -> Vec<u8> {
        let sectors = |n: usize| n.div_ceil(512).max(1);
        let (dir, mat, vec_, tps) = (2usize, sectors(material.len()), sectors(vectors.len()), sectors(toolpaths.len()));
        let fat_sectors = 1 + (dir + mat + vec_ + tps) / 128;
        let (dir_at, mat_at) = (fat_sectors, fat_sectors + dir);
        let vec_at = mat_at + mat;
        let tp_at = vec_at + vec_;
        let mut fat = vec![0xFFFF_FFFDu32; fat_sectors];
        for (start, n) in [(dir_at, dir), (mat_at, mat), (vec_at, vec_), (tp_at, tps)] {
            for k in 0..n {
                fat.push(if k + 1 == n { 0xFFFF_FFFE } else { (start + k + 1) as u32 });
            }
        }
        fat.resize(fat_sectors * 128, 0xFFFF_FFFF);
        let mut h = vec![0u8; 512];
        h[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        h[30..32].copy_from_slice(&9u16.to_le_bytes());
        h[32..34].copy_from_slice(&6u16.to_le_bytes());
        h[44..48].copy_from_slice(&(fat_sectors as u32).to_le_bytes());
        h[48..52].copy_from_slice(&(dir_at as u32).to_le_bytes());
        h[60..64].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        h[68..72].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        for i in 0..109 {
            let v = if i < fat_sectors { i as u32 } else { NONE };
            h[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut out = h;
        for v in &fat {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let mut directory = Vec::new();
        directory.extend(dir_entry("Root Entry", 5, NONE, NONE, 1, 0xFFFF_FFFE, 0));
        directory.extend(dir_entry("VectorData", 1, 4, NONE, 2, 0, 0));
        directory.extend(dir_entry("MaterialSize", 2, 3, NONE, NONE, mat_at as u32, material.len() as u32));
        directory.extend(dir_entry("2dDataV2", 2, NONE, NONE, NONE, vec_at as u32, vectors.len() as u32));
        directory.extend(dir_entry("Toolpaths", 1, NONE, NONE, 5, 0, 0));
        directory.extend(dir_entry("ToolpathData", 2, NONE, NONE, NONE, tp_at as u32, toolpaths.len() as u32));
        directory.resize(dir * 512, 0);
        out.extend(directory);
        for s in [material, vectors, toolpaths] {
            let mut b = s.to_vec();
            b.resize(sectors(s.len()) * 512, 0);
            out.extend(b);
        }
        out
    }

    pub(super) fn compound(material: &[u8], vectors: &[u8]) -> Vec<u8> {
        compound_with(material, vectors, &[])
    }

    pub fn sample_with_toolpath(material: &[u8]) -> Vec<u8> {
        compound_with(material, &sample(), &toolpath_stream(&SHAPE_MARK))
    }

    pub fn material(min: [f64; 3], max: [f64; 3], datum: u32) -> Vec<u8> {
        let mut m = vec![8, 0, 0, 0, 1, 1];
        for v in min.iter().chain(&max) {
            m.extend_from_slice(&v.to_le_bytes());
        }
        m.extend_from_slice(&datum.to_le_bytes());
        m
    }

    pub(super) fn line(a: P, b: P) -> Vec<u8> {
        let mut s = vec![0u8];
        s.extend_from_slice(&2u32.to_le_bytes());
        s.extend_from_slice(&1u32.to_le_bytes());
        for v in [a[0], a[1], 0.0, b[0], b[1], 0.0] {
            s.extend_from_slice(&f64::to_le_bytes(v));
        }
        s.extend_from_slice(&1u32.to_le_bytes());
        s
    }

    pub(super) fn arc(a: P, b: P, bulge: f64) -> Vec<u8> {
        let mut s = line(a, b);
        s[0] = 1;
        s[5..9].copy_from_slice(&0u32.to_le_bytes());
        s.extend_from_slice(&bulge.to_le_bytes());
        s
    }

    fn bezier(a: P, c1: P, c2: P, b: P) -> Vec<u8> {
        let mut s = line(a, b);
        s[0] = 2;
        for v in [c1[0], c1[1], c2[0], c2[1]] {
            s.extend_from_slice(&v.to_le_bytes());
        }
        s
    }

    /// A shape as the newer files keep it, with `mark` saying which layer it is on.
    pub(super) fn shape(mark: &[u8; 16], spans: &[Vec<u8>]) -> Vec<u8> {
        let mut r = vec![0u8; 4];
        r.extend_from_slice(&SHAPE_MARK);
        r.extend_from_slice(mark);
        r.extend_from_slice(&[0u8; 30]);
        r.extend_from_slice(&16u32.to_le_bytes());
        r.extend_from_slice(b"Vectric__Version");
        r.extend_from_slice(&1u32.to_le_bytes());
        r.extend_from_slice(&36u32.to_le_bytes());
        r.extend_from_slice(&[b'a'; 36]);
        r.extend_from_slice(&2u32.to_le_bytes());
        r.extend_from_slice(&0x8007u16.to_le_bytes());
        r.extend_from_slice(&7u32.to_le_bytes());
        r.extend_from_slice(&0u32.to_le_bytes());
        r.extend_from_slice(&0.001f64.to_le_bytes());
        r.push(0);
        r.extend_from_slice(&0f64.to_le_bytes());
        r.push(0);
        r.extend_from_slice(&(spans.len() as u32).to_le_bytes());
        for s in spans {
            r.extend_from_slice(s);
        }
        r.extend_from_slice(&[0x11; 16]);
        r
    }

    pub(super) fn layer(mark: &[u8; 16], name: &str, color: [u8; 3]) -> Vec<u8> {
        let mut r = 4u32.to_le_bytes().to_vec();
        r.extend_from_slice(mark);
        r.extend_from_slice(&[0xFF, 0xFE, 0xFF, name.encode_utf16().count() as u8]);
        for u in name.encode_utf16() {
            r.extend_from_slice(&u.to_le_bytes());
        }
        r.extend_from_slice(&color);
        r.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0]);
        r
    }

    /// The mark of the first shape in `sample`, for a toolpath to refer to.
    const SHAPE_MARK: [u8; 16] = [0x5A; 16];

    pub fn sample() -> Vec<u8> {
        let (red, blue) = ([7u8; 16], [9u8; 16]);
        let mut v = 1u32.to_le_bytes().to_vec();
        v.extend(layer(&[3u8; 16], "Pr\u{e9}visualisation", [0, 0, 0]));
        // A toolpath preview: same outline format, but not a shape to import.
        let mut preview = 2u32.to_le_bytes().to_vec();
        preview.extend_from_slice(&0x8007u16.to_le_bytes());
        preview.extend(shape(&red, &[line([0.0, 0.0], [1.0, 1.0])])[80 + 44 + 16..].to_vec());
        v.extend(preview);
        v.extend(layer(&red, "per\u{e7}age", [255, 0, 0]));
        // A rectangle, 100 by 50, and a circle of four arcs around (50, -25), radius 10.
        v.extend(shape(
            &red,
            &[
                line([10.0, -10.0], [110.0, -10.0]),
                line([110.0, -10.0], [110.0, -60.0]),
                line([110.0, -60.0], [10.0, -60.0]),
                line([10.0, -60.0], [10.0, -10.0]),
            ],
        ));
        let k = std::f64::consts::FRAC_PI_8.tan();
        v.extend(shape(
            &red,
            &[
                arc([60.0, -25.0], [50.0, -15.0], k),
                arc([50.0, -15.0], [40.0, -25.0], k),
                arc([40.0, -25.0], [50.0, -35.0], k),
                arc([50.0, -35.0], [60.0, -25.0], k),
            ],
        ));
        v.extend(layer(&blue, "courbes", [0, 0, 255]));
        // An open curve: a line then a Bezier.
        v.extend(shape(
            &blue,
            &[line([120.0, -10.0], [130.0, -10.0]), bezier([130.0, -10.0], [130.0, -30.0], [150.0, -30.0], [150.0, -10.0])],
        ));
        v
    }

    /// The records of a toolpath: start at home, go over, down, cut, a curve, up, home again.
    pub(super) fn toolpath_stream(source: &[u8; 16]) -> Vec<u8> {
        let rec = |kind: u32, a: [f32; 3], b: [f32; 3]| -> Vec<u8> {
            let mut r = 0x20u32.to_le_bytes().to_vec();
            r.extend_from_slice(&kind.to_le_bytes());
            for v in a.iter().chain(&b) {
                r.extend_from_slice(&v.to_le_bytes());
            }
            r
        };
        let mut body = rec(2, [0.0, 0.0, 20.0], [10.0, -10.0, 15.0]);
        body.extend(rec(15, [10.0, -10.0, 15.0], [10.0, -10.0, 15.0]));
        body.extend(rec(0, [10.0, -10.0, 15.0], [10.0, -10.0, 15.0]));
        body.extend(rec(7, [10.0, -10.0, 15.0], [10.0, -10.0, -6.0]));
        body.extend(rec(3, [10.0, -10.0, -6.0], [110.0, -10.0, -6.0]));
        // A curve: its marker, a head holding the first side, then one more side.
        body.extend(rec(4, [110.0, -10.0, -6.0], [120.0, -20.0, -6.0]));
        body.extend_from_slice(&0x58u32.to_le_bytes());
        body.extend_from_slice(&10.0f64.to_le_bytes());
        body.extend_from_slice(&0.4142f64.to_le_bytes());
        for v in [110.0f32, -20.0, -6.0, 117.0, -13.0, -6.0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend_from_slice(&90.0f64.to_le_bytes());
        body.extend_from_slice(&2u32.to_le_bytes());
        body.extend_from_slice(&0u32.to_le_bytes());
        body.extend_from_slice(&3u32.to_le_bytes());
        for v in [110.0f32, -10.0, -6.0, 117.0, -13.0, -6.0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend(rec(3, [117.0, -13.0, -6.0], [120.0, -20.0, -6.0]));
        // A pause, then going up.
        body.extend_from_slice(&0x28u32.to_le_bytes());
        body.extend_from_slice(&1.5f64.to_le_bytes());
        body.extend_from_slice(&8u32.to_le_bytes());
        for v in [120.0f32, -20.0, -6.0, 120.0, -20.0, 15.0] {
            body.extend_from_slice(&v.to_le_bytes());
        }
        body.extend(rec(1, [120.0, -20.0, 15.0], [120.0, -20.0, 15.0]));
        body.extend(rec(16, [120.0, -20.0, 15.0], [120.0, -20.0, 15.0]));
        body.extend(rec(10, [0.0, 0.0, 20.0], [0.0, 0.0, 20.0]));
        // The tool, then height, gap and home, then the group of moves.
        let mut out = vec![5, 0, 0, 0, 1, 0, 0, 0];
        out.extend_from_slice(&[2, 0, 0, 0, 1, 0, 0, 0]);
        out.extend_from_slice(&1.5f32.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0, 6, 0, 0, 0, 1]);
        for v in [3.0f64, 2.5, 1.2, 800.0, 200.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&18000u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());
        out.extend_from_slice(b"Fraise 3");
        out.extend_from_slice(&[0u8; 12]);
        out.extend_from_slice(&15.0f64.to_le_bytes());
        out.extend_from_slice(&2.0f64.to_le_bytes());
        for v in [0.0f32, 0.0, 20.0] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&[0, 0, 0, 0, 1]);
        out.extend_from_slice(&0x8010u16.to_le_bytes());
        out.extend_from_slice(&[2, 0, 0, 0, 0]);
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(source);
        // The size leaves out the first record, and counts through the last.
        let first = {
            let mut r = 9u32.to_le_bytes().to_vec();
            for v in [0.0f32, 0.0, 20.0, 0.0, 0.0, 20.0] {
                r.extend_from_slice(&v.to_le_bytes());
            }
            r
        };
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(first);
        out.extend(body);
        // Its settings.
        let text = |s: &str| -> Vec<u8> {
            let mut r = vec![0xFF, 0xFE, 0xFF, s.encode_utf16().count() as u8];
            for u in s.encode_utf16() {
                r.extend_from_slice(&u.to_le_bytes());
            }
            r
        };
        let mut setting = |name: &str, tail: Vec<u8>| {
            out.extend_from_slice(&0x800Bu16.to_le_bytes());
            out.extend_from_slice(&2u32.to_le_bytes());
            out.extend(text(name));
            out.extend(tail);
        };
        let number = |v: f64| {
            let mut r = 0u32.to_le_bytes().to_vec();
            r.extend_from_slice(&v.to_le_bytes());
            r
        };
        let words = |t: &str| {
            let mut r = 3u32.to_le_bytes().to_vec();
            r.extend(text(t));
            r
        };
        setting("ToolpathType", words("Profile Outside"));
        setting("_ppdToolpathName", words("Contour \u{e9}"));
        setting("_ppdStartDepth", number(0.0));
        setting("_ppdCutDepth", number(6.0));
        setting("_ppdAllowance", number(0.25));
        setting("_ppdUseTabs", vec![2, 0, 0, 0, 1]);
        setting("_ppdVersion", vec![1, 0, 0, 0, 12, 0, 0, 0]);
        out
    }

    pub fn sample_compound(material: &[u8], vectors: &[u8]) -> Vec<u8> {
        compound(material, vectors)
    }
}

/// The name the program's tests know the sample files by.
#[doc(hidden)]
pub mod tests {
    #[cfg(test)]
    pub(crate) use super::file_tests::local_job;
    pub use super::samples::{material, sample, sample_compound, sample_with_toolpath};
}

#[cfg(test)]
mod file_tests {
    use super::samples::*;
    use super::*;
    use std::io::Write;

    /// A job kept on this computer only, by its name in the folder essais/ (which stays out of the
    /// repository); a folder of them too. Where it is missing, says so and gives `None`, so that
    /// a test which then checks nothing isn't taken for one that checked.
    pub(crate) fn local_job(name: &str) -> Option<std::path::PathBuf> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("essais").join(name);
        if file.exists() {
            return Some(file);
        }
        // Written straight to stderr: what a passing test says with eprintln! is hidden.
        let _ = writeln!(std::io::stderr(), "skipped for lack of local jobs: essais/{name} is not on this computer");
        None
    }

    /// Toolpaths naming shapes the reading didn't find: BURIN_JOB=<file> cargo test unfound_sources -- --ignored --nocapture
    #[test]
    #[ignore = "probe: set BURIN_JOB=<job file> and run with --ignored"]
    fn unfound_sources() {
        let Ok(file) = std::env::var("BURIN_JOB") else { return };
        let bytes = std::fs::read(&file).unwrap();
        let p = read(&bytes).unwrap();
        let c = Compound::open(&bytes).unwrap();
        let d = c.stream("VectorData", "2dDataV2").unwrap();
        let layer_marks: Vec<[u8; 16]> = read_layers(&d).iter().map(|(_, m, _)| *m).collect();
        let objects = find_objects(&d, &layer_marks);
        if std::env::var("BURIN_LAYERS").is_ok() {
            for (at, m, info) in read_layers(&d) {
                println!("  layer at {at} {:02x?} {}", &m[..4], info.name);
            }
        }
        if std::env::var("BURIN_NORMAL").is_ok() {
            let marker = b"Vectric__Version";
            if let Some(a) = d.windows(marker.len()).position(|w| w == marker) {
                for row in (a..a + 200).step_by(32) {
                    let bytes = &d[row..(row + 32).min(d.len())];
                    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    let txt: String = bytes.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                    println!("  normal {row:6} {} {}", hex.join(""), txt);
                }
            }
        }
        if let Ok(h) = std::env::var("BURIN_MARK") {
            let want: Vec<u8> = (0..16).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap()).collect();
            for (k, m) in p.marks.iter().enumerate() {
                if m.as_slice() == want.as_slice() {
                    let (lo, hi) = crate::geom::bbox(std::slice::from_ref(&p.shapes[k].1)).unwrap();
                    println!("  mark is shape {k}: n {} closed {} box {lo:?} {hi:?}", p.shapes[k].1.pts.len(), p.shapes[k].1.closed);
                }
            }
            for (g, members) in group_members(&objects) {
                if members.iter().any(|m| m.as_slice() == want.as_slice()) {
                    println!("  in group {:02x?}", &g[..4]);
                }
            }
        }
        for t in &p.toolpaths {
            let missing: Vec<&[u8; 16]> = t.sources.iter().filter(|s| !p.marks.contains(s)).collect();
            if missing.is_empty() {
                continue;
            }
            println!("{} ({}): {} sources, {} not found", t.name, t.kind, t.sources.len(), missing.len());
            for m in missing.iter().take(4) {
                println!("   missing {:02x?}", m);
                let at = d.windows(16).position(|w| w == m.as_slice());
                let obj = objects.iter().find(|o| &o.mark == *m);
                let context = at.map(|a| {
                    let from = a.saturating_sub(60);
                    let text: String =
                        d[from..(a + 80).min(d.len())].iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                    text
                });
                println!("   mark at {:?}, object {:?}, around: {:?}", at, obj.map(|o| (o.at, o.children)), context);
                if let (Some(a), true) = (at, std::env::var("BURIN_HEX").is_ok()) {
                    for row in (a.saturating_sub(std::env::var("BURIN_BACK").ok().and_then(|v| v.parse().ok()).unwrap_or(320))
                        ..(a + std::env::var("BURIN_FWD").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(64)).min(d.len()))
                        .step_by(32)
                    {
                        let bytes = &d[row..(row + 32).min(d.len())];
                        let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                        let txt: String = bytes.iter().map(|b| if b.is_ascii_graphic() { *b as char } else { '.' }).collect();
                        println!("     {row:6} {} {}", hex.join(""), txt);
                    }
                }
            }
        }
    }

    /// A version 8 material with its Z zero on top, its job type and its flip.
    fn material_with_sides(min: [f64; 3], max: [f64; 3], datum: u32, job_type: u32, flip: u32) -> Vec<u8> {
        let mut m = material(min, max, datum);
        for v in [0u32, job_type, flip, 0] {
            m.extend_from_slice(&v.to_le_bytes());
        }
        m
    }

    #[test]
    fn the_sides_and_the_flip_are_read() {
        let p = read(&compound(&material_with_sides([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0, 1, 1), &sample())).unwrap();
        assert_eq!((p.job_type, p.side_flip), (1, 1));
        // Older layouts have neither: one side.
        let p = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &sample())).unwrap();
        assert_eq!((p.job_type, p.side_flip), (0, 0));
    }

    fn object(version: u32, mark: u8, layer: u8, count: Option<u32>, next_is_object: bool) -> Vec<u8> {
        let mut r = vec![0x34, 0x80];
        r.extend_from_slice(&version.to_le_bytes());
        r.extend_from_slice(&[mark; 16]);
        r.extend_from_slice(&[layer; 16]);
        r.extend_from_slice(&[0; 8]);
        r.extend_from_slice(&[0x82, 0, 0, 0, 0x2A, 0, 0, 0, 9, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        r.extend_from_slice(&[0; 16]);
        if version == 8 {
            r.extend_from_slice(&16u32.to_le_bytes());
            r.extend_from_slice(b"Vectric__Version");
            r.extend_from_slice(&[1, 0, 0, 0, 36, 0, 0, 0]);
            r.extend_from_slice(&[b'a'; 36]);
        } else {
            r.extend_from_slice(&[0; 4]);
        }
        // What kind it is, then how many it holds; a plain shape has its outline here instead.
        r.extend_from_slice(&1u32.to_le_bytes());
        r.extend_from_slice(&count.unwrap_or(0).to_le_bytes());
        if !next_is_object {
            r.extend_from_slice(&[0, 0]);
        }
        r
    }

    #[test]
    fn a_group_counts_as_the_shapes_inside_it_in_old_and_new_records() {
        for version in [7, 8] {
            let mut d = Vec::new();
            d.extend(object(version, 0xA0, 1, Some(2), true));
            d.extend(object(version, 0xB0, 1, None, false));
            d.extend(object(version, 0xB1, 1, None, false));
            d.extend(object(version, 0xB2, 1, None, false));
            let objects = find_objects(&d, &[[1; 16]]);
            let kinds: Vec<_> = objects.iter().map(|o| (o.mark[0], o.children)).collect();
            assert_eq!(kinds, [(0xA0, Some(2)), (0xB0, None), (0xB1, None), (0xB2, None)], "version {version}");
            let members = group_members(&objects);
            assert_eq!(members[&[0xA0; 16]], [[0xB0; 16], [0xB1; 16]], "the third is outside it");
            // Another layer's mark is not a layer of this drawing, so nothing here is an object.
            assert!(find_objects(&d, &[[2; 16]]).is_empty());
        }
    }

    #[test]
    fn the_groups_on_the_sheet_are_read_with_what_is_inside_them() {
        let mut d = Vec::new();
        d.extend(object(7, 0xB9, 1, None, false));
        d.extend(object(7, 0xA0, 1, Some(2), true));
        d.extend(object(7, 0xA1, 1, Some(2), true));
        d.extend(object(7, 0xB0, 1, None, false));
        d.extend(object(7, 0xB1, 1, None, false));
        d.extend(object(7, 0xB2, 1, None, false));
        d.extend(object(7, 0xB3, 1, None, false));
        let objects = find_objects(&d, &[[1; 16]]);
        let tree = group_tree(&objects, &|m| (*m == [1; 16]).then_some(4));
        let shape = |n: u8| SavedItem::Shape([n; 16]);
        let inner = SavedGroup { layer: Some(4), items: vec![shape(0xB0), shape(0xB1)] };
        assert_eq!(
            tree,
            [SavedGroup { layer: Some(4), items: vec![SavedItem::Group(inner), shape(0xB2)] }],
            "the shapes either side are outside it"
        );
    }

    #[test]
    fn a_group_inside_a_group_gives_all_its_shapes() {
        let mut d = Vec::new();
        d.extend(object(7, 0xA0, 1, Some(2), true));
        d.extend(object(7, 0xA1, 1, Some(2), true));
        d.extend(object(7, 0xB0, 1, None, false));
        d.extend(object(7, 0xB1, 1, None, false));
        d.extend(object(7, 0xB2, 1, None, false));
        let members = group_members(&find_objects(&d, &[[1; 16]]));
        assert_eq!(members[&[0xA0; 16]], [[0xB0; 16], [0xB1; 16], [0xB2; 16]]);
        assert_eq!(members[&[0xA1; 16]], [[0xB0; 16], [0xB1; 16]]);
    }

    #[test]
    fn a_pocket_finds_its_shapes_ahead_of_its_settings() {
        let mut d = vec![9u8; 40];
        d.extend_from_slice(&[2, 0, 0, 0, 0, 2, 0, 0, 0]);
        d.extend_from_slice(&[0xC0; 16]);
        d.extend_from_slice(&[0xC1; 16]);
        d.extend_from_slice(&[1; 121]);
        let head = d.len();
        assert_eq!(sources_ahead_of(&d, 0, head), [[0xC0; 16], [0xC1; 16]]);
        assert!(sources_ahead_of(&d, 60, head).is_empty(), "not back past the toolpath before");
        // A count too large to fit before the settings isn't a list.
        let mut bad = vec![2, 0, 0, 0, 0, 200, 0, 0, 0];
        bad.extend_from_slice(&[0; 60]);
        let head = bad.len();
        assert!(sources_ahead_of(&bad, 0, head).is_empty());
    }

    #[test]
    fn the_ways_of_ordering_shapes_are_read_from_their_list() {
        assert_eq!(sequence_list("V1|3|0|2|6|"), [0, 2, 6]);
        assert_eq!(sequence_list("V1|4|10|0|2|6|"), [10, 0, 2, 6]);
        assert_eq!(sequence_list("V1|1|10|"), [10]);
        assert_eq!(sequence_list("V1|2|11|8|"), [8], "a code it doesn't know is left out");
        assert!(sequence_list("V2|1|10|").is_empty(), "another version isn't guessed at");
        assert!(sequence_list("").is_empty());
    }

    #[test]
    fn each_kind_of_ramp_and_special_toolpath_is_told_apart() {
        let list = |items: Vec<(&str, Setting)>| -> Vec<(String, Setting)> { items.into_iter().map(|(n, v)| (n.to_string(), v)).collect() };
        let o = read_options(
            &list(vec![
                ("_mcrdDoRamping", Setting::Flag(true)),
                ("_mcrdRampingType", Setting::Whole(2)),
                ("_mcrdRampingConstraint", Setting::Whole(1)),
                ("_mcrdRampingAngleMaxDistance", Setting::Number(100.0)),
                ("_mcsdSequenceOptions", Setting::Text("V1|3|0|2|6|".into())),
            ]),
            "Profile On",
        );
        assert_eq!((o.ramp_kind, o.ramp_by_angle, o.ramp_angle_limit), (Some(2), true, Some(100.0)));
        assert_eq!(o.sequence, [0, 2, 6]);
        assert!(!o.special);
        assert!(read_options(&list(vec![("_ppdProfileMode", Setting::Whole(1))]), "Profile On").special, "an inlay");
        // Both spellings of keeping start points, the newer one counting where there are both.
        assert!(read_options(&list(vec![("_ppdKeepStatrPoints", Setting::Flag(true))]), "Profile On").keep_starts);
        assert!(read_options(&list(vec![("_ppdKeepStartPoints", Setting::Flag(true))]), "Profile On").keep_starts);
        assert!(
            !read_options(
                &list(vec![("_ppdKeepStatrPoints", Setting::Flag(true)), ("_ppdKeepStartPoints", Setting::Flag(false))]),
                "Profile On"
            )
            .keep_starts
        );
        // A chosen point only counts when it's asked for.
        let chosen = vec![("_ppdUseNearestPoint", Setting::Flag(true)), ("_ppdNearestPointPosition", Setting::Whole(3))];
        assert_eq!(read_options(&list(chosen), "Profile On").nearest_start, Some(3));
        let not_chosen = vec![("_ppdUseNearestPoint", Setting::Flag(false)), ("_ppdNearestPointPosition", Setting::Whole(3))];
        assert_eq!(read_options(&list(not_chosen), "Profile On").nearest_start, None);
        assert!(read_options(&list(vec![("_pkpdPocketMode", Setting::Whole(1))]), "Pocket").special);
        // Both names for the outline pass, the longer one counting where there are both.
        assert_eq!(read_options(&list(vec![("_pkpdProfileType", Setting::Whole(1))]), "Pocket").profile_pass, Some(1));
        let thick = vec![("_mctddUseLastPassThickness", Setting::Flag(true)), ("_mctddLastPassThickness", Setting::Number(0.2))];
        assert_eq!(read_options(&list(thick), "Profile On").last_thickness, Some(0.2));
        let unused = vec![("_mctddUseLastPassThickness", Setting::Flag(false)), ("_mctddLastPassThickness", Setting::Number(0.2))];
        assert_eq!(read_options(&list(unused), "Profile On").last_thickness, None);
        assert_eq!(
            read_options(&list(vec![("_pkpdProfileType", Setting::Whole(0)), ("_pkpdProfilePassType", Setting::Whole(2))]), "Pocket")
                .profile_pass,
            Some(2)
        );
        assert!(read_options(&list(vec![("_ppdDoFluting", Setting::Flag(true))]), "Profile Outside").special);
        // Settings of a neighbour are not this toolpath's.
        let v = list(vec![("_vcpdDoFlatBottom", Setting::Flag(true)), ("_vcpdFlatDepth", Setting::Number(2.0))]);
        assert_eq!(read_options(&v, "VCarveToolpath").flat_depth, Some(2.0));
        assert_eq!(read_options(&v, "Profile On").flat_depth, None);
    }

    #[test]
    fn options_are_read_by_their_exact_names() {
        let list = |items: Vec<(&str, Setting)>| -> Vec<(String, Setting)> { items.into_iter().map(|(n, v)| (n.to_string(), v)).collect() };
        let o = read_options(
            &list(vec![
                ("_ppdCutDirection", Setting::Whole(1)),
                ("_ppdUseTabs", Setting::Flag(true)),
                ("_ppdZigZagOpen", Setting::Flag(true)),
                ("_ppdTabLength", Setting::Number(12.0)),
                ("_mcrdDoRamping", Setting::Flag(false)),
                ("_mcldDoRamping", Setting::Flag(true)),
                ("_mcldLeadType", Setting::Whole(1)),
                ("_mcldLeadLength", Setting::Number(25.0)),
                ("_pkpdCutDirection", Setting::Whole(0)),
            ]),
            "Profile Outside",
        );
        assert_eq!(o.climb, Some(false), "1 is the conventional way round");
        assert!(o.tabs && o.lead && o.lead_circular && !o.ramp, "{o:?}");
        assert_eq!((o.tab_length, o.lead_length, o.overcut), (Some(12.0), Some(25.0), None));
        assert!(o.zigzag_open);
        // A pocket reads its own names, even with a neighbouring profile's in reach.
        let climb = read_options(
            &list(vec![
                ("_ppdCutDirection", Setting::Whole(1)),
                ("_pkpdCutDirection", Setting::Whole(0)),
                ("_mcrdDoRamping", Setting::Flag(false)),
                ("_pkpdDoRamping", Setting::Flag(true)),
                ("_pkpdRampDistance", Setting::Number(3.0)),
            ]),
            "Pocket",
        );
        assert_eq!((climb.climb, climb.ramp, climb.ramp_distance), (Some(true), true, Some(3.0)));
    }

    #[test]
    fn a_list_of_passes_is_only_taken_when_it_fits_the_depths() {
        assert_eq!(pass_list("3.45;6.9;10.35;13.8;", 13.8), Some(vec![3.45, 6.9, 10.35, 13.8]));
        assert_eq!(pass_list("3.45;6.9;", 13.8), None, "ends somewhere else");
        assert_eq!(pass_list("6.9;3.45;13.8;", 13.8), None, "out of order");
        assert_eq!(pass_list("Profile;Inside;", 13.8), None);
        assert_eq!(pass_list("13.8", 13.8), None);
    }

    /// A V-bit's record has its kind (3) and the cone's height where an end mill has 1 and 0: it
    /// is read, and its angle comes from the radius and the height (bytes from a saved job).
    /// The tabs kept after a shape's outline, as the person's tab job has them: each on a piece of
    /// the outline, part way along it.
    #[test]
    fn tabs_put_on_a_shape_are_read_as_points_on_its_outline() {
        let square = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let spans = vec![(0, 1), (1, 2), (2, 3), (3, 4)];
        let mut d = vec![0u8; 16];
        d.extend([0xFF, 0xFF, 0xFF, 0xFF, 0, 0]);
        d.extend(2u32.to_le_bytes());
        let tab = |d: &mut Vec<u8>, first: bool, span: u32, t: f64| {
            if first {
                d.extend([0xFF, 0xFF, 1, 0, 13, 0]);
                d.extend(b"vcToolpathTab");
            } else {
                d.extend([0x15, 0x80]);
            }
            d.extend(1u32.to_le_bytes());
            d.extend(span.to_le_bytes());
            d.extend(t.to_le_bytes());
            d.extend(1u32.to_le_bytes());
        };
        tab(&mut d, true, 0, 0.5);
        tab(&mut d, false, 3, 0.25);
        let tabs = tabs_after(&d, 0, &square, &spans, true);
        assert_eq!(tabs, vec![[5.0, 0.0], [0.0, 7.5]], "the last piece runs back to the first point");
        // Anything else after the outline: no tabs.
        assert!(tabs_after(&[0u8; 40], 0, &square, &spans, true).is_empty());
        // A version that isn't read either.
        let mut newer = d.clone();
        let last = newer.len() - 4;
        newer[last..].copy_from_slice(&2u32.to_le_bytes());
        assert!(tabs_after(&newer, 0, &square, &spans, true).is_empty());
    }

    #[test]
    fn a_v_bit_record_is_read_with_its_kind_and_tip() {
        let hex = "02000000030000003333cb3ff3f92f40060000000166666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
        let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut d = vec![0u8; 8];
        d.extend_from_slice(&bytes);
        d.extend_from_slice(&[0u8; 96]);
        let t = read_tool(&d).expect("the V-bit is read");
        assert_eq!(t.kind, 3);
        assert!((t.dia - 3.175).abs() < crate::geom::SAME);
        assert_eq!(t.name.trim(), "V-Bit (60 deg 3.175 mm)");
        let angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
        assert!((angle - 60.0).abs() < 0.01, "{angle}");
    }

    #[test]
    fn an_inch_tool_record_is_read_in_millimetres() {
        // The V-bit record above with its units byte (just before the diameter) at 0: inches.
        let hex = "02000000030000003333cb3ff3f92f40060000000066666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
        let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut d = vec![0u8; 8];
        d.extend_from_slice(&bytes);
        d.extend_from_slice(&[0u8; 96]);
        let t = read_tool(&d).expect("the V-bit is read");
        assert!((t.dia - 3.175 * 25.4).abs() < crate::geom::SAME, "{}", t.dia);
        assert!((t.feed - 15.0 * 25.4).abs() < crate::geom::SAME, "{}", t.feed);
        assert!((t.pass_depth - 2.0 * 25.4).abs() < crate::geom::SAME);
        // The angle doesn't change with the units.
        let angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
        assert!((angle - 60.0).abs() < 0.01, "{angle}");
    }

    /// The person's flat V-Carve test: the word "test" typed in Times New Roman, kept as a text
    /// block. Its letters land where the saved moves reach: from 71.051 to 344.405 across and
    /// up to 275.273 (the file stays out of the repository; without it the test says it was skipped).
    #[test]
    fn a_text_block_is_read_as_its_letters_where_the_file_puts_them() {
        let Some(file) = local_job("vcarve-plat.crv3d") else { return };
        let bytes = std::fs::read(file).unwrap();
        let p = read(&bytes).unwrap();
        assert_eq!(p.texts.len(), 1);
        // t, e (outside and its hole), s, t.
        assert_eq!(p.shapes.len(), 5);
        assert!(p.shapes.iter().all(|(_, s)| s.closed));
        let paths: Vec<Path> = p.shapes.iter().map(|(_, s)| s.clone()).collect();
        let (lo, hi) = crate::geom::bbox(&paths).unwrap();
        assert!((lo[0] - 71.051).abs() < 0.01 && (hi[0] - 344.405).abs() < 0.01 && (hi[1] - 275.273).abs() < 0.01, "{lo:?} {hi:?}");
        // The tool is an inch one: 1.25 inch.
        let tool = p.toolpaths.iter().find_map(|t| t.tool.clone()).unwrap();
        assert!((tool.dia - 31.75).abs() < crate::geom::SAME, "{}", tool.dia);
    }

    /// A text block of 18 lines (an 18-line text job of the person's, a single-line font): the lines go
    /// down from the first, 1.5 font sizes apart, each starting at the box's left margin.
    #[test]
    fn a_text_block_of_several_lines_is_read_line_under_line() {
        let Some(file) = local_job("texte-18-lignes.crv3d") else { return };
        let bytes = std::fs::read(file).unwrap();
        let p = read(&bytes).unwrap();
        // The 18-line block, and eight small labels the job also has (brought in by the class's
        // number: they were missing before, the job's preview shows them all).
        assert_eq!(p.texts.len(), 9);
        let first = text_blocks(&bytes)[0].0;
        let paths: Vec<Path> = p.shapes.iter().zip(&p.marks).filter(|(_, m)| **m == first).map(|((_, s), _)| s.clone()).collect();
        assert_eq!(paths.len(), 260);
        let (lo, hi) = crate::geom::bbox(&paths).unwrap();
        // The left margin (40 of the 400 box, through the block's ×0.3311 and +134.05), and 18
        // lines: 17 pitches of 1.5 × 12.066 plus a digit's height, through the same scale.
        assert!((lo[0] - (134.0501 + 40.0 * 0.33113)).abs() < 0.05, "{lo:?}");
        let tall = (17.0 * 1.5 * 12.066365 + 12.066365) * 0.33113;
        assert!(((hi[1] - lo[1]) - tall).abs() < 1.0, "{} against {tall}", hi[1] - lo[1]);
    }

    /// A job with four texts: the archive names the text block's class (and its base line's)
    /// only for the first; the other three come by the class's number. All four are read, each
    /// on its own, with its letters.
    #[test]
    fn every_text_block_is_read_not_only_the_first() {
        let Some(file) = local_job("quatre-textes.crv3d") else { return };
        let bytes = std::fs::read(file).unwrap();
        assert_eq!(text_block_starts(&bytes).len(), 4);
        let blocks = text_blocks(&bytes);
        assert_eq!(blocks.len(), 4, "every text");
        let marks: HashSet<[u8; 16]> = blocks.iter().map(|b| b.0).collect();
        assert_eq!(marks.len(), 4, "each its own");
        for (_, _, paths, _) in &blocks {
            assert!(paths.len() >= 4, "letters: {}", paths.len());
            let (lo, hi) = crate::geom::bbox(paths).unwrap();
            assert!(hi[0] - lo[0] > 10.0 && hi[0] - lo[0] < 300.0 && hi[1] - lo[1] < 100.0, "a line of text: {lo:?} {hi:?}");
        }
        let p = read(&bytes).unwrap();
        assert_eq!(p.texts.len(), 4);
    }

    /// A big job with 25 texts and 65 dimensions, whose numbers are text blocks too: every block is
    /// read as a line of letters, and only the texts are kept as shapes.
    #[test]
    fn texts_are_read_and_dimensions_are_not_taken_for_texts() {
        let Some(file) = local_job("textes-et-cotes.crv3d") else { return };
        let bytes = std::fs::read(file).unwrap();
        let blocks = text_blocks(&bytes);
        let sizes: Vec<(usize, [f64; 2])> = blocks
            .iter()
            .map(|b| (b.2.len(), crate::geom::bbox(&b.2).map_or([0.0; 2], |(lo, hi)| [hi[0] - lo[0], hi[1] - lo[1]])))
            .collect();
        assert_eq!(blocks.len(), 90, "{sizes:?}");
        assert!(sizes.iter().all(|(n, [w, h])| *n >= 3 && *w > 10.0 && *h > 10.0), "each a line of letters: {sizes:?}");
        // The dimensions' numbers have no layer of their own: they go on their dimension's
        // ("Dimensions"), the 25 texts on theirs.
        let p = read(&bytes).unwrap();
        assert_eq!(p.texts.len(), 90);
        let dims = p.layers.iter().position(|l| l.name == "Dimensions").unwrap();
        let on_dims = p.texts.iter().filter(|m| p.shapes.iter().zip(&p.marks).any(|((l, _), k)| k == *m && *l == dims)).count();
        assert_eq!(on_dims, 65);
        // The texts' settings (`_txtblkIsOnCurve`...) look like layer records but aren't: only
        // the job's own layers hold shapes.
        let names: Vec<&str> = p.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Couche 1", "Dimensions", "decoupe", "contenu"]);
    }

    /// The same job with its text set to the right (1), then centred (2): each line sits against
    /// the base line's end (40 to 360 of the box), then in its middle.
    #[test]
    fn lines_of_text_are_aligned_as_the_block_says() {
        let Some(file) = local_job("texte-18-lignes.crv3d") else { return };
        let mut bytes = std::fs::read(file).unwrap();
        let name: Vec<u8> = "_txtAL_text_justify".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let at = bytes.windows(name.len()).position(|w| w == name.as_slice()).unwrap() + name.len();
        assert_eq!(u32_at(&bytes, at), Some(1));
        let (scale, shift) = (0.331133, 134.0501);
        for (value, check) in [(2u32, "centre"), (1, "right")] {
            bytes[at + 4..at + 8].copy_from_slice(&value.to_le_bytes());
            let p = read(&bytes).unwrap();
            let first = text_blocks(&bytes)[0].0;
            let paths: Vec<Path> = p.shapes.iter().zip(&p.marks).filter(|(_, m)| **m == first).map(|((_, s), _)| s.clone()).collect();
            assert_eq!(paths.len(), 260);
            let (lo, hi) = crate::geom::bbox(&paths).unwrap();
            match check {
                "centre" => assert!(((lo[0] + hi[0]) / 2.0 - (shift + 200.0 * scale)).abs() < 0.3, "{lo:?} {hi:?}"),
                _ => assert!((hi[0] - (shift + 360.0 * scale)).abs() < 0.3, "{lo:?} {hi:?}"),
            }
        }
    }

    /// A long, gentle cubic (110 mm, bowing 2 mm) is drawn in steps that stay within
    /// `geom::ARC_SAG_MM` of it.
    #[test]
    fn a_long_gentle_curve_is_drawn_close_to_it() {
        let (a, c1, c2, b) = ([0.0, 0.0], [36.0, 2.6], [74.0, 2.6], [110.0, 0.0]);
        let n = bezier_steps(a, c1, c2, b, crate::geom::ARC_SAG_MM);
        let at = |t: f64| {
            let u = 1.0 - t;
            [
                u * u * u * a[0] + 3.0 * u * u * t * c1[0] + 3.0 * u * t * t * c2[0] + t * t * t * b[0],
                u * u * u * a[1] + 3.0 * u * u * t * c1[1] + 3.0 * u * t * t * c2[1] + t * t * t * b[1],
            ]
        };
        let mut worst = 0f64;
        for i in 0..n {
            let (p, q) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
            for k in 1..10 {
                let m = at((i as f64 + k as f64 / 10.0) / n as f64);
                worst = worst.max(crate::geom::dist2_seg(m, p, q).sqrt());
            }
        }
        assert!(worst <= crate::geom::ARC_SAG_MM + crate::geom::NEAR, "{n} steps stray {worst:.4}");
    }

    #[test]
    fn a_drill_record_is_read_with_its_kind() {
        // The same V-bit record with the kind set to 6 (a through drill) and no tip.
        let hex = "02000000060000003333cb3f00000000060000000166666666666609400000000000000040a01a2fdd2406c13f0000000000002e40000000000000144000000000803e0000010000001900000056 2d4269742028363020646567203 32e313735206d6d292000";
        let hex: String = hex.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let mut d = vec![0u8; 8];
        d.extend_from_slice(&bytes);
        d.extend_from_slice(&[0u8; 96]);
        assert_eq!(read_tool(&d).expect("the drill is read").kind, 6);
        // Kind 11 is past the list of tool kinds.
        d[8 + 4] = 11;
        assert!(read_tool(&d).is_none());
    }

    #[test]
    fn a_saved_toolpath_comes_with_its_moves_tool_and_settings() {
        let list = read_toolpaths(&toolpath_stream(&[0x42; 16]));
        assert_eq!(list.len(), 1);
        let t = &list[0];
        assert_eq!(t.name, "Contour \u{e9}");
        assert_eq!(t.kind, "Profile Outside");
        assert_eq!((t.start_depth, t.cut_depth, t.allowance), (0.0, 6.0, 0.25));
        assert_eq!(t.dwell, 1.5);
        assert_eq!(t.sources, vec![[0x42; 16]]);
        let tool = t.tool.as_ref().expect("a tool");
        assert_eq!(tool.name, "Fraise 3");
        assert_eq!(
            (tool.dia, tool.pass_depth, tool.stepover, tool.feed, tool.plunge, tool.number, tool.rpm),
            (3.0, 2.5, 1.2, 800.0, 200.0, 3, 18000)
        );
        assert_eq!((t.safe_z, t.plunge_gap, t.home), (15.0, 2.0, [0.0, 0.0, 20.0]));
        let m = |x: f64, y: f64, z: f64, fast: bool| ([x, y, z], fast);
        assert_eq!(
            t.moves,
            vec![
                m(0.0, 0.0, 20.0, true),
                m(10.0, -10.0, 15.0, true),
                m(10.0, -10.0, -6.0, false),
                m(110.0, -10.0, -6.0, false),
                m(117.0, -13.0, -6.0, false),
                m(120.0, -20.0, -6.0, false),
                m(120.0, -20.0, 15.0, true),
                m(0.0, 0.0, 20.0, true),
            ]
        );
        // The curve stays one true arc in the other list.
        let arcs: Vec<_> = t.steps.iter().filter(|s| matches!(s, Step::Arc { .. })).collect();
        assert_eq!(arcs.len(), 1);
        assert!(matches!(arcs[0], Step::Arc { end, .. } if *end == [120.0, -20.0, -6.0]));
        assert_eq!(t.steps.len(), t.moves.len() - 1, "two small sides became one arc");
    }

    #[test]
    fn a_pocket_is_one_toolpath_made_of_several_groups() {
        // Its settings first, then two groups with nothing after them but the next toolpath.
        let group = |x: f32| -> Vec<u8> {
            let mut out = Vec::new();
            for v in [15.0f64, 2.0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for v in [0.0f32, 0.0, 20.0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            let rec = |kind: u32, a: [f32; 3], b: [f32; 3]| -> Vec<u8> {
                let mut r = 0x20u32.to_le_bytes().to_vec();
                r.extend_from_slice(&kind.to_le_bytes());
                for v in a.iter().chain(&b) {
                    r.extend_from_slice(&v.to_le_bytes());
                }
                r
            };
            let mut body = rec(2, [0.0, 0.0, 20.0], [x, 0.0, 15.0]);
            body.extend(rec(7, [x, 0.0, 15.0], [x, 0.0, -3.0]));
            body.extend(rec(3, [x, 0.0, -3.0], [x + 5.0, 0.0, -3.0]));
            body.extend(rec(8, [x + 5.0, 0.0, -3.0], [x + 5.0, 0.0, 15.0]));
            body.extend(rec(10, [0.0, 0.0, 20.0], [0.0, 0.0, 20.0]));
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&9u32.to_le_bytes());
            for v in [0.0f32, 0.0, 20.0, 0.0, 0.0, 20.0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend(body);
            out.extend_from_slice(&[0u8; 2000]);
            out
        };
        let text = |s: &str| -> Vec<u8> {
            let mut r = vec![0xFF, 0xFE, 0xFF, s.encode_utf16().count() as u8];
            for u in s.encode_utf16() {
                r.extend_from_slice(&u.to_le_bytes());
            }
            r
        };
        let mut d = Vec::new();
        for (name, tail) in [("ToolpathType", "Pocket"), ("_pkpdToolpathName", "Poche 1")] {
            d.extend(text(name));
            d.extend_from_slice(&3u32.to_le_bytes());
            d.extend(text(tail));
        }
        d.extend_from_slice(&[0u8; 100]);
        d.extend(group(10.0));
        d.extend(group(30.0));
        let list = read_toolpaths(&d);
        assert_eq!(list.len(), 1, "{:?}", list.iter().map(|t| &t.name).collect::<Vec<_>>());
        let t = &list[0];
        assert_eq!((t.name.as_str(), t.kind.as_str()), ("Poche 1", "Pocket"));
        assert_eq!((t.safe_z, t.plunge_gap), (15.0, 2.0));
        let xs: Vec<f64> = t.moves.iter().map(|m| m.0[0]).collect();
        assert_eq!(xs, [0.0, 10.0, 10.0, 15.0, 15.0, 30.0, 30.0, 35.0, 35.0, 0.0], "no trip home between the two");
    }

    #[test]
    fn damaged_toolpath_records_are_left_out_without_a_crash() {
        let good = toolpath_stream(&[1; 16]);
        for keep in (0..good.len()).step_by(37) {
            let _ = read_toolpaths(&good[..keep]);
        }
        let mut bad = good.clone();
        for b in bad.iter_mut().skip(150).step_by(11) {
            *b = 0xEE;
        }
        let _ = read_toolpaths(&bad);
        assert!(read_toolpaths(b"nothing here at all").is_empty());
    }

    fn sample_file() -> Vec<u8> {
        compound(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3), &sample())
    }

    #[test]
    fn the_material_and_where_its_origin_is_are_read() {
        let p = read(&sample_file()).unwrap();
        assert_eq!(p.min, [0.0, -200.0, -13.0]);
        assert_eq!(p.max, [300.0, 0.0, 0.0]);
        assert_eq!(p.datum, 3);
    }

    #[test]
    fn shapes_come_in_with_their_kind_and_size() {
        let p = read(&sample_file()).unwrap();
        assert_eq!(p.shapes.len(), 3, "the preview's outline is left out");
        let rect = &p.shapes[0].1;
        assert!(rect.closed);
        assert_eq!(rect.pts.len(), 4);
        assert_eq!(rect.pts[0], [10.0, -10.0]);
        // Positive bulge turns anticlockwise, so this is a true circle around (50, -25).
        let circle = &p.shapes[1].1;
        assert!(circle.closed);
        let (c, r) = crate::geom::as_circle(circle).expect("seen as a circle");
        assert!((c[0] - 50.0).abs() < crate::geom::NEAR && (c[1] + 25.0).abs() < crate::geom::NEAR, "{c:?}");
        assert!((r - 10.0).abs() < crate::geom::NEAR, "{r}");
        for q in &circle.pts {
            assert!(((q[0] - 50.0).hypot(q[1] + 25.0) - 10.0).abs() < crate::geom::NEAR, "{q:?}");
        }
        let open = &p.shapes[2].1;
        assert!(!open.closed);
        assert_eq!(open.pts[0], [120.0, -10.0]);
        assert_eq!(*open.pts.last().unwrap(), [150.0, -10.0]);
        // A Bezier with these controls dips three quarters of the way to them.
        let low = open.pts.iter().map(|q| q[1]).fold(f64::MAX, f64::min);
        assert!((low + 25.0).abs() < 0.1, "{low}");
    }

    #[test]
    fn layers_keep_their_names_and_colours_and_empty_ones_stay_behind() {
        let p = read(&sample_file()).unwrap();
        let names: Vec<&str> = p.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["per\u{e7}age", "courbes"]);
        assert_eq!(p.layers[0].color, [255, 0, 0]);
        assert_eq!(p.layers[1].color, [0, 0, 255]);
        assert_eq!(p.shapes.iter().map(|s| s.0).collect::<Vec<_>>(), [0, 0, 1]);
    }

    #[test]
    fn older_files_with_named_pieces_are_read_too() {
        // Version 4: each piece begins with its class, new the first time and a reference after.
        let mut v = layer(&[5u8; 16], "Couche 1", [0, 0, 0]);
        v.extend_from_slice(&[0u8; 24]);
        v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&0xFFFFu16.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&9u16.to_le_bytes());
        v.extend_from_slice(b"vdContour");
        v.extend_from_slice(&4u32.to_le_bytes());
        v.extend_from_slice(&u32::MAX.to_le_bytes());
        v.extend_from_slice(&0.001f64.to_le_bytes());
        v.push(0);
        v.extend_from_slice(&0f64.to_le_bytes());
        v.push(0);
        v.extend_from_slice(&3u32.to_le_bytes());
        for (i, (a, b)) in [([0.0, 0.0], [4.0, 0.0]), ([4.0, 0.0], [4.0, 3.0]), ([4.0, 3.0], [0.0, 0.0])].into_iter().enumerate() {
            if i == 0 {
                v.extend_from_slice(&0xFFFFu16.to_le_bytes());
                v.extend_from_slice(&1u16.to_le_bytes());
                v.extend_from_slice(&10u16.to_le_bytes());
                v.extend_from_slice(b"vdLineSpan");
            } else {
                v.extend_from_slice(&0x8008u16.to_le_bytes());
            }
            v.extend_from_slice(&line(a, b)[1..]);
        }
        let p = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &v)).unwrap();
        assert_eq!(p.shapes.len(), 1);
        assert!(p.shapes[0].1.closed);
        assert_eq!(p.shapes[0].1.pts.len(), 3);
    }

    #[test]
    fn damaged_and_foreign_files_are_explained_not_crashed_on() {
        assert!(read(b"not a project").unwrap_err().contains("not a project file"));
        assert!(read(&[]).is_err());
        let good = sample_file();
        // Cut short anywhere, it either reads what it can or explains.
        for keep in [100, 511, 600, 1024, 1536, 2048, good.len() - 300] {
            let _ = read(&good[..keep]);
        }
        // Scrambled bytes in the vectors stop that shape, without a panic.
        let mut bad = sample();
        for b in bad.iter_mut().skip(200).step_by(7) {
            *b = 0xFF;
        }
        let _ = read(&compound(&material([0.0, 0.0, -3.0], [10.0, 10.0, 0.0], 0), &bad));
        // A material with no size is refused.
        assert!(read(&compound(&material([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], 0), &sample())).unwrap_err().contains("material"));
    }

    #[test]
    fn a_circle_going_the_other_way_is_still_a_circle() {
        let k = -std::f64::consts::FRAC_PI_8.tan();
        let mark = [7u8; 16];
        let mut v = layer(&mark, "a", [0, 0, 0]);
        v.extend(shape(
            &mark,
            &[
                arc([10.0, 0.0], [0.0, -10.0], k),
                arc([0.0, -10.0], [-10.0, 0.0], k),
                arc([-10.0, 0.0], [0.0, 10.0], k),
                arc([0.0, 10.0], [10.0, 0.0], k),
            ],
        ));
        let p = read(&compound(&material([-20.0, -20.0, -1.0], [20.0, 20.0, 0.0], 4), &v)).unwrap();
        let (c, r) = crate::geom::as_circle(&p.shapes[0].1).unwrap();
        assert!(c[0].abs() < crate::geom::NEAR && c[1].abs() < crate::geom::NEAR && (r - 10.0).abs() < crate::geom::NEAR);
    }

    fn text_bytes(t: &str) -> Vec<u8> {
        let units: Vec<u16> = t.encode_utf16().collect();
        let mut b = vec![0xFF, 0xFE, 0xFF];
        if units.len() < 0xFF {
            b.push(units.len() as u8);
        } else {
            b.push(0xFF);
            b.extend_from_slice(&(units.len() as u16).to_le_bytes());
        }
        for u in units {
            b.extend_from_slice(&u.to_le_bytes());
        }
        b
    }

    #[test]
    fn toolpath_notes_and_long_texts_are_read() {
        let long = "Climb, then clean the corners. ".repeat(12);
        assert!(long.encode_utf16().count() > 255);
        let mut d = text_bytes("ToolpathNotes");
        d.extend_from_slice(&3u32.to_le_bytes());
        d.extend(text_bytes(&long));
        d.extend(text_bytes("ToolpathName"));
        d.extend_from_slice(&3u32.to_le_bytes());
        d.extend(text_bytes("Pocket 1"));
        let settings = read_settings(&d);
        assert!(settings.contains(&("ToolpathNotes".to_string(), Setting::Text(long.clone()))));
        assert!(settings.contains(&("ToolpathName".to_string(), Setting::Text("Pocket 1".into()))));
        // As in the user's files: notes left empty.
        let mut e = text_bytes("ToolpathNotes");
        e.extend_from_slice(&3u32.to_le_bytes());
        e.extend_from_slice(&[0xFF, 0xFE, 0xFF, 0x00]);
        assert_eq!(read_settings(&e), vec![("ToolpathNotes".to_string(), Setting::Text(String::new()))]);
    }

    #[test]
    fn guide_lines_are_read_as_the_file_has_them() {
        // From a user's own file: four guides, three up and down and one across.
        let hex = "766347756964654c696e654d616e61676572010000000104000000ffff01000b00766347756964654c696e65020000000000000000001040b22727e426a659400000000000000000000000000000f03f0000000000805640010000000000ff008034002e336600f3fff91fc01e0680020000000000000000001c400000000000001240000000000000f03f00000000000000000000000000000000020000000000ff008034002e336600f3fff91fc01e0680020000000000000000406d408c81421d521b4c400000000000000000000000000000f03f000000000080564001000000006964594900002e3366004f00310cc16706800200000000000000008047c0e196e18a401a57400000000000000000000000000000f03f000000000080564001000000006964594900002e3366004f00310cc167ffff01000a007663536e617047726964";
        let d: Vec<u8> = (0..hex.len()).step_by(2).map(|k| u8::from_str_radix(&hex[k..k + 2], 16).unwrap()).collect();
        let (shown, guides) = read_guides(&d);
        assert!(shown);
        assert_eq!(guides.len(), 4);
        assert_eq!((guides[0].kind, guides[0].point[0], guides[0].angle), (1, 4.0, 90.0));
        assert_eq!((guides[1].kind, guides[1].point[1], guides[1].direction), (2, 4.5, [1.0, 0.0]));
        assert_eq!((guides[2].kind, guides[2].point[0]), (1, 234.0));
        assert_eq!((guides[3].kind, guides[3].point[0]), (1, -47.0));
        // The snap grid after them, as in the user's files: hidden, not snapping, 5 apart.
        let grid = [b"vcSnapGrid".as_slice(), &[1, 0, 0, 0, 0, 0], &5.0f64.to_le_bytes(), &[1, 0, 0, 0]].concat();
        assert_eq!(read_snap_grid(&grid), Some(SavedGrid { visible: false, snap: false, spacing: 5.0 }));
    }

    #[test]
    fn the_models_look_is_read_after_its_level() {
        let mut d = b"VectricModelManager".to_vec();
        d.extend(text_bytes("bb32689a-d12f-4c8e-a88d-75f5a73511d3"));
        d.extend(text_bytes("Niveau 1"));
        d.extend_from_slice(&[1, 0, 0, 0]);
        d.extend(text_bytes("   Canadian Maple"));
        assert_eq!(read_look(&d).as_deref(), Some("Canadian Maple"));
        let mut bare = text_bytes("Niveau 1");
        bare.extend(text_bytes("Niveau 1"));
        assert_eq!(read_look(&bare), None);
    }
}

#[cfg(test)]
mod layer_dump {
    /// For looking at a job's layers: BURIN_LAYER_DUMP=<file> cargo test layer_dump -- --nocapture --ignored
    #[test]
    #[ignore = "probe: set BURIN_LAYER_DUMP=<job file> and run with --ignored"]
    fn layer_dump() {
        let Ok(f) = std::env::var("BURIN_LAYER_DUMP") else { return };
        let p = super::read(&std::fs::read(f).unwrap()).unwrap();
        for (k, l) in p.layers.iter().enumerate() {
            let paths: Vec<crate::geom::Path> = p.shapes.iter().filter(|(i, _)| *i == k).map(|(_, s)| s.clone()).collect();
            let texts = p.shapes.iter().zip(&p.marks).filter(|((i, _), m)| *i == k && p.texts.contains(m)).count();
            println!("layer {k} '{}' shapes {} text letters {} box {:?}", l.name, paths.len(), texts, crate::geom::bbox(&paths));
        }
    }
}
