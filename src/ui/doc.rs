//! The project document and everything that can be done to it, without any drawing code.

use crate::arcs::Step;
use crate::cam::toolpath::{default_tools, Machine, Move, Op, Tool};
use crate::geom::{self, BoolOp, Path, P};
use crate::model3d::relief::Component;
use crate::ui::app::ShapeFormulas;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The looks a board can have in the 3D view: each one's name and the two colours (red, green,
/// blue) it is drawn with.
pub(super) const MATERIALS: [(&str, [u8; 3], [u8; 3]); 5] = [
    ("Beech Dark", [247, 201, 142], [232, 170, 112]),
    ("Maple", [248, 226, 186], [236, 208, 160]),
    ("Oak", [214, 170, 112], [186, 138, 84]),
    ("Cherry", [190, 112, 76], [160, 84, 54]),
    ("Walnut", [128, 88, 62], [96, 62, 42]),
];

/// The choices of detail for the 3D model: each one's name, the line said under it, and how many
/// points the model's grid has.
pub(super) const RESOLUTIONS: [(&str, &str, usize); 4] = [
    ("Standard (fastest)", "1 million points", 1_000_000),
    ("High", "2 million points", 2_000_000),
    ("Very High", "4 million points", 4_000_000),
    ("Highest", "8 million points", 8_000_000),
];

/// The format of project files. Raised when a project this Burin saves can't be read right by an
/// older one; 1 is the first that says it (files from before count as 0), 2 the first with levels
/// in the 3D model, and shapes with curves of their own, fades and tilts. A project is marked with the oldest that can read it right.
pub(super) const FORMAT: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Units {
    Inches,
    Mm,
}

impl Units {
    pub(super) fn word(self) -> &'static str {
        match self {
            Units::Inches => crate::i18n::tr("inches"),
            Units::Mm => "mm",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Datum {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
    Centre,
    /// The middles of the four sides: for placing and holding shapes (the job's zero keeps to the
    /// corners and the centre).
    Left,
    Right,
    Top,
    Bottom,
}

impl Datum {
    pub(super) fn label(self) -> &'static str {
        match self {
            Datum::BottomLeft => crate::i18n::tr("Bottom Left"),
            Datum::BottomRight => crate::i18n::tr("Bottom Right"),
            Datum::TopLeft => crate::i18n::tr("Top Left"),
            Datum::TopRight => crate::i18n::tr("Top Right"),
            Datum::Centre => crate::i18n::tr("Center"),
            Datum::Left => crate::i18n::tr("Middle of the left side"),
            Datum::Right => crate::i18n::tr("Middle of the right side"),
            Datum::Top => crate::i18n::tr("Middle of the top"),
            Datum::Bottom => crate::i18n::tr("Middle of the bottom"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Job {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    /// The board under the material, which the tool may cut into on the way through.
    #[serde(default)]
    pub spoil_board: f64,
    pub units: Units,
    pub z_on_bed: bool,
    pub datum: Datum,
    pub use_offset: bool,
    pub offset: P,
    pub resolution: usize,
    /// How the model looks: `None` means a solid colour.
    pub material: Option<usize>,
    pub solid: [u8; 3],
    /// How the wood looks in the carve preview: `None` means the solid colour.
    pub preview_material: Option<usize>,
    /// The board's own picture, for the look after those of `MATERIALS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<crate::ui::model::boardpicture::BoardPicture>,
    /// The board as layers in the carve preview: coats of paint on top, or plies.
    #[serde(default, skip_serializing_if = "crate::model3d::layers::BoardLayers::is_plain")]
    pub layers: crate::model3d::layers::BoardLayers,
    /// Both sides of the material are cut.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub two_sided: bool,
    /// How the material is turned over between the sides: about the Y axis (left to right) when
    /// set, else about the X axis (top to bottom): "Around Y" and "Around X".
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flip_around_y: bool,
}

impl Job {
    /// The largest job Burin works on, in millimetres: 50 m across, 2 m thick. A size past these is
    /// a typing slip (or a damaged file) and would leave every toolpath working for hours.
    pub(super) const WIDEST_MM: f64 = 50_000.0;
    pub(super) const THICKEST_MM: f64 = 2_000.0;

    /// Brings sizes that make no sense back within what a machine can hold; true when one changed.
    pub(super) fn keep_sizes_sane(&mut self) -> bool {
        let per_mm = if self.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
        let fix = |v: &mut f64, most: f64, least: f64| {
            let sane = if v.is_finite() { v.clamp(least, most) } else { least.max(1.0 * per_mm) };
            let changed = sane != *v;
            *v = sane;
            changed
        };
        let wide = Self::WIDEST_MM * per_mm;
        // And no smaller than a millimetre across, a tenth thick: a size typed as nothing or less
        // would zoom the view in without end.
        let a = fix(&mut self.width, wide, per_mm);
        let b = fix(&mut self.height, wide, per_mm);
        let c = fix(&mut self.thickness, Self::THICKEST_MM * per_mm, 0.1 * per_mm);
        let d = fix(&mut self.spoil_board, Self::THICKEST_MM * per_mm, 0.0);
        let e = fix(&mut self.offset[0], wide, -wide) | fix(&mut self.offset[1], wide, -wide);
        a | b | c | d | e
    }
    pub(super) fn points(&self) -> usize {
        RESOLUTIONS[self.resolution.min(3)].2
    }
    /// How deep the tool may go before anything is wrong: through the material and into its board.
    pub(super) fn deepest_allowed(&self) -> f64 {
        self.thickness + self.spoil_board.max(0.0)
    }
    pub(super) fn unit(&self) -> &'static str {
        self.units.word()
    }
    fn datum_point(&self) -> P {
        crate::ui::drawing::edit::anchor_point([0.0, 0.0], [self.width, self.height], self.datum)
    }
    /// Makes this job position the machine's X0 Y0.
    pub(super) fn set_origin(&mut self, at: P) {
        let d = self.datum_point();
        self.offset = [d[0] - at[0], d[1] - at[1]];
        self.use_offset = self.offset != [0.0, 0.0];
    }
    /// The job position that becomes the machine's X0 Y0.
    pub(super) fn origin(&self) -> P {
        let mut o = self.datum_point();
        if self.use_offset {
            o[0] -= self.offset[0];
            o[1] -= self.offset[1];
        }
        o
    }
}

impl Default for Job {
    fn default() -> Self {
        Job {
            width: 10.0,
            height: 10.0,
            thickness: 0.5,
            spoil_board: 0.0,
            units: Units::Inches,
            z_on_bed: false,
            datum: Datum::BottomLeft,
            use_offset: false,
            offset: [0.0, 0.0],
            resolution: 0,
            material: None,
            solid: [122, 122, 62],
            preview_material: Some(0),
            picture: None,
            layers: Default::default(),
            two_sided: false,
            flip_around_y: false,
        }
    }
}

/// How a shape was made, so it can still be edited as that shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Prim {
    Free,
    Circle {
        c: P,
        r: f64,
    },
    Ellipse {
        c: P,
        rx: f64,
        ry: f64,
    },
    Rect {
        c: P,
        w: f64,
        h: f64,
        corner: f64,
    },
    Polygon {
        c: P,
        r: f64,
        sides: usize,
    },
    Star {
        c: P,
        outer: f64,
        inner: f64,
        points: usize,
    },
    Spiral {
        c: P,
        r: f64,
        turns: f64,
    },
    Arc {
        c: P,
        r: f64,
        start: f64,
        sweep: f64,
    },
    Text {
        at: P,
        height: f64,
        text: String,
        /// The font, bold, italic and alignment; Burin's own font, left aligned, when left out.
        #[serde(default, skip_serializing_if = "crate::fonts::TextStyle::is_default")]
        style: crate::fonts::TextStyle,
    },
    /// A curve of anchors with handles (the pencil, the curve tool).
    Bezier {
        anchors: Vec<crate::bezier::Anchor>,
        closed: bool,
    },
}

impl Prim {
    /// The same kind of shape, for lines these have become. Only if it really fits them: a shape
    /// that was turned or stretched out of its kind is just lines now.
    pub(super) fn following(&self, old: &[Path], new: &[Path]) -> Prim {
        let (Some((lo, hi)), Some((to_lo, to_hi))) = (geom::bbox(old), geom::bbox(new)) else { return Prim::Free };
        let ratio = |a: f64, b: f64| if a.abs() > geom::NIL { b / a } else { 1.0 };
        let (sx, sy) = (ratio(hi[0] - lo[0], to_hi[0] - to_lo[0]), ratio(hi[1] - lo[1], to_hi[1] - to_lo[1]));
        let place = |p: &P| [to_lo[0] + (p[0] - lo[0]) * sx, to_lo[1] + (p[1] - lo[1]) * sy];
        let fitted = match self {
            Prim::Free => return Prim::Free,
            Prim::Circle { c, r } => Prim::Circle { c: place(c), r: r * sx },
            Prim::Ellipse { c, rx, ry } => Prim::Ellipse { c: place(c), rx: rx * sx, ry: ry * sy },
            Prim::Rect { c, w, h, corner } => Prim::Rect { c: place(c), w: w * sx, h: h * sy, corner: corner * sx },
            Prim::Polygon { c, r, sides } => Prim::Polygon { c: place(c), r: r * sx, sides: *sides },
            Prim::Star { c, outer, inner, points } => Prim::Star { c: place(c), outer: outer * sx, inner: inner * sx, points: *points },
            Prim::Spiral { c, r, turns } => Prim::Spiral { c: place(c), r: r * sx, turns: *turns },
            Prim::Arc { c, r, start, sweep } => Prim::Arc { c: place(c), r: r * sx, start: *start, sweep: *sweep },
            Prim::Text { at, height, text, style } => {
                Prim::Text { at: place(at), height: height * sy, text: text.clone(), style: style.clone() }
            }
            Prim::Bezier { anchors, closed } => {
                Prim::Bezier { anchors: anchors.iter().map(|a| a.moved(&|p: P| place(&p))).collect(), closed: *closed }
            }
        };
        let tolerance = (to_hi[0] - to_lo[0]).max(to_hi[1] - to_lo[1]).max(geom::NEAR) * 1e-6;
        let made = fitted.paths();
        let fits = made.len() == new.len()
            && made.iter().zip(new).all(|(m, n)| {
                m.closed == n.closed
                    && m.pts.len() == n.pts.len()
                    && m.pts.iter().zip(&n.pts).all(|(p, q)| (p[0] - q[0]).abs() <= tolerance && (p[1] - q[1]).abs() <= tolerance)
            });
        if fits {
            fitted
        } else {
            Prim::Free
        }
    }

    pub(super) fn paths(&self) -> Vec<Path> {
        match self {
            Prim::Free => Vec::new(),
            Prim::Circle { c, r } => vec![Path::closed(geom::circle(*c, *r))],
            Prim::Ellipse { c, rx, ry } => vec![Path::closed(geom::ellipse(*c, *rx, *ry))],
            Prim::Rect { c, w, h, corner } => vec![Path::closed(geom::rect(*c, *w, *h, *corner))],
            Prim::Polygon { c, r, sides } => vec![Path::closed(geom::polygon(*c, *r, *sides))],
            Prim::Star { c, outer, inner, points } => vec![Path::closed(geom::star(*c, *outer, *inner, *points))],
            Prim::Spiral { c, r, turns } => vec![Path::open(geom::spiral(*c, *r, *turns))],
            Prim::Arc { c, r, start, sweep } => vec![Path::open(geom::arc(*c, *r, *start, *sweep))],
            Prim::Text { at, height, text, style } => crate::fonts::text_paths(text, *height, *at, style),
            Prim::Bezier { anchors, closed } => {
                let pts = crate::bezier::sample(anchors, *closed);
                vec![if *closed { Path::closed(pts) } else { Path::open(pts) }]
            }
        }
    }

    /// The same shape with every point moved by `f`: a curve's anchors and handles move with it
    /// (exact for moves, turns, mirrors and stretches). Other shapes become plain lines.
    pub(super) fn mapped(&self, f: &impl Fn(P) -> P) -> Prim {
        match self {
            Prim::Bezier { anchors, closed } => Prim::Bezier { anchors: anchors.iter().map(|a| a.moved(f)).collect(), closed: *closed },
            _ => Prim::Free,
        }
    }

    pub(super) fn translate(&mut self, dx: f64, dy: f64) {
        match self {
            Prim::Free => {}
            Prim::Circle { c, .. }
            | Prim::Ellipse { c, .. }
            | Prim::Rect { c, .. }
            | Prim::Polygon { c, .. }
            | Prim::Star { c, .. }
            | Prim::Spiral { c, .. }
            | Prim::Arc { c, .. } => {
                c[0] += dx;
                c[1] += dy;
            }
            Prim::Text { at, .. } => {
                at[0] += dx;
                at[1] += dy;
            }
            Prim::Bezier { anchors, .. } => {
                for a in anchors {
                    *a = a.moved(&|p: P| [p[0] + dx, p[1] + dy]);
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Vector {
    pub id: u64,
    pub paths: Vec<Path>,
    pub layer: usize,
    pub prim: Prim,
    /// Guides the drawing, but is never cut.
    #[serde(default)]
    pub construction: bool,
    /// When this is a group: what it holds, each as it was put in. `paths` is theirs together, in
    /// this order, so a group moves, draws and cuts like one shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Vector>,
    /// The piece this belongs to: its shapes stay separate and can each be selected, but move together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<u64>,
    /// The side of a two-sided job it is on: 0 the top, 1 the bottom (`SetActiveSide`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub face: u8,
    /// The sheet it is on, counted from 0 ("Sheet 1").
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sheet: u8,
    /// When this is a dimension drawn on the sheet: what its lines don't say by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<Box<crate::ui::drawing::dimhandle::Mark>>,
    /// When this is a text set along a curve: which, and how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_curve: Option<Box<crate::curvetext::CurveText>>,
    /// How far its box is turned (`turnedbox.rs`), in degrees.
    #[serde(default, skip_serializing_if = "crate::geom::is_nought")]
    pub turn: f64,
}

impl Vector {
    pub(super) fn is_group(&self) -> bool {
        !self.members.is_empty()
    }

    /// The outline of all it covers, as one: overlapping letters of a text, or shapes of a group,
    /// welded, each keeping its own insides.
    pub(super) fn solid_outline(&self) -> Vec<Path> {
        if matches!(self.prim, Prim::Text { .. }) {
            return geom::letters_welded(&self.paths);
        }
        let mut members = self.members.iter();
        match members.next() {
            None => self.paths.clone(),
            Some(first) => members.fold(first.solid_outline(), |all, m| geom::boolean(&all, &m.solid_outline(), BoolOp::Weld)),
        }
    }

    /// How many of the group's lines belong to this.
    fn line_count(&self) -> usize {
        if self.is_group() {
            self.members.iter().map(Vector::line_count).sum()
        } else {
            self.paths.len()
        }
    }

    /// What the group holds, each with the lines it has now that the group may have been moved or
    /// resized. None if the group's lines no longer add up to what was put in.
    pub(super) fn members_now(&self) -> Option<Vec<Vector>> {
        if !self.is_group() || self.members.iter().map(Vector::line_count).sum::<usize>() != self.paths.len() {
            return None;
        }
        let mut at = 0;
        let mut out = Vec::with_capacity(self.members.len());
        // How far the group was turned since it was made.
        let since = self.turn - crate::ui::drawing::turnedbox::shared_turn(self.members.iter());
        for member in &self.members {
            let lines = &self.paths[at..at + member.line_count()];
            at += lines.len();
            let mut member = member.clone();
            if member.paths != lines {
                member.prim = member.prim.following(&member.paths, lines);
                member.paths = lines.to_vec();
                member.turn = crate::ui::drawing::turnedbox::squared(member.turn + since);
            }
            out.push(member);
        }
        Some(out)
    }

    fn holds(&self, id: u64) -> bool {
        self.id == id || self.members.iter().any(|m| m.holds(id))
    }

    /// A group's own lines made again from its members' (nested groups first), after they changed.
    pub(super) fn refresh_group_paths(&mut self) {
        if self.is_group() {
            for m in &mut self.members {
                m.refresh_group_paths();
            }
            self.paths = self.members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        }
    }

    /// This and everything in it, to look at.
    pub(super) fn each(&self, f: &mut impl FnMut(&Vector)) {
        f(self);
        for member in &self.members {
            member.each(f);
        }
    }

    /// This and everything in it.
    pub(super) fn each_mut(&mut self, f: &mut impl FnMut(&mut Vector)) {
        f(self);
        for member in &mut self.members {
            member.each_mut(f);
        }
    }

    /// The lines of this and of everything in it that can be cut, by what each goes by.
    fn gather(&self, lines: &[Path], out: &mut std::collections::HashMap<u64, Vec<Path>>) {
        if !self.construction {
            out.insert(self.id, lines.to_vec());
        }
        if self.is_group() && self.members.iter().map(Vector::line_count).sum::<usize>() == lines.len() {
            let mut at = 0;
            for member in &self.members {
                let n = member.line_count();
                member.gather(&lines[at..at + n], out);
                at += n;
            }
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Layer {
    pub name: String,
    pub visible: bool,
    #[serde(default = "default_layer_colour")]
    pub color: [u8; 3],
    #[serde(default)]
    pub locked: bool,
}

impl Layer {
    pub(super) fn named(name: &str) -> Layer {
        Layer { name: name.into(), visible: true, color: default_layer_colour(), locked: false }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Toolpath {
    pub op: Op,
    pub visible: bool,
    pub color: [u8; 3],
    #[serde(skip)]
    pub moves: Arc<Vec<Move>>,
    /// Moves that came from another program's file: kept in the project, not worked out again,
    /// until the toolpath is calculated here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_moves: Option<Arc<Vec<Move>>>,
    /// The same moves with their exact arcs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_steps: Option<Arc<Vec<crate::arcs::Step>>>,
    /// The side of a two-sided job it cuts: 0 the top, 1 the bottom.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub face: u8,
    /// The sheet that was showing when it was calculated (0 in every toolpath of the user's files).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sheet: u8,
    /// The group it's listed in, by name: a group's toolpaths stay together in the list and can be
    /// shown, hidden or folded away together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// Everything saved in a project file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Doc {
    pub job: Job,
    pub vectors: Vec<Vector>,
    pub layers: Vec<Layer>,
    pub active_layer: usize,
    pub components: Vec<Component>,
    /// The levels of the 3D model; none while it's all on one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<crate::model3d::levels::ModelLevel>,
    /// The one new components go on.
    #[serde(default)]
    pub active_level: u64,
    pub tools: Vec<Tool>,
    /// The tool list's groups, kept even while empty: the tool database holds them as start and end
    /// markers in the list (types 11 and 12), made by New Group with tools dragged in after.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_groups: Vec<String>,
    pub toolpaths: Vec<Toolpath>,
    pub machine: Machine,
    pub next_id: u64,
    #[serde(default)]
    pub constraints: Vec<crate::ui::drawing::constraints::Constraint>,
    /// Lines across the job to draw against.
    #[serde(default)]
    pub guides: Vec<crate::ui::drawing::types::Guide>,
    /// The material being cut (a key of `rates::MATERIALS`): tools with rates of their own for it
    /// take them when chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_material: Option<String>,
    /// Places on the table fast moves go round (clamps, fixtures), in job coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub no_go: Vec<Path>,
    /// How far clear of a no-go zone, besides the tool's radius.
    #[serde(default)]
    pub no_go_gap: f64,
    /// Pictures placed on the job.
    #[serde(default)]
    pub bitmaps: Vec<crate::ui::drawing::bitmap::BitmapRef>,
    /// New shapes are drawn as construction geometry.
    #[serde(default)]
    pub new_construction: bool,
    /// The side being worked on in a two-sided job: 0 the top, 1 the bottom.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub active_face: u8,
    /// Sheets beyond the first: each with its own shapes and toolpaths, and its own material and
    /// origin (`sheet_jobs`). The active one is worked on; the others show greyed beside it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub extra_sheets: u8,
    /// Each sheet's material and origin, by sheet. The active sheet's is `job`, and its place here
    /// is only brought up to date when another sheet is shown. A sheet with none here has `job`'s.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet_jobs: Vec<Job>,
    /// The names the person gave sheets, by sheet; an empty or missing one is "Sheet n".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet_names: Vec<String>,
    /// Toolpath groups whose cuts are put in the shortest order in the machine file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub optimized_groups: Vec<String>,
    /// The sums a shape's sizes and place were typed as (`{name}` of a variable, or a sum), by
    /// shape: changing a variable redraws the shapes that use it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub shape_formulas: std::collections::BTreeMap<u64, ShapeFormulas>,
    /// The corners rounded with Create Fillets, as they were: a click on one later puts it back or
    /// changes its fillet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fillets: Vec<crate::ui::drawing::filletmarks::FilletMark>,
    /// How many of a shape nesting lays out, when more than one (set per object from the nesting
    /// form).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub nest_copies: std::collections::BTreeMap<u64, u16>,
    /// Shapes the next nesting fills the room left with, copying them as often as they fit.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub nest_fill: std::collections::BTreeSet<u64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub active_sheet: u8,
    /// The person's notes about the job, which go on the job sheet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Named values that sums in number boxes can use as `{name}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<crate::formula::Variable>,
    /// What each piece is called, by the mark on its shapes.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub piece_names: std::collections::BTreeMap<u64, String>,
}

impl Doc {
    /// The project as its file holds it: the format and the Burin that wrote it first, then the
    /// project itself.
    pub(super) fn to_text(&self) -> Result<String, String> {
        serde_json::to_string(&WrittenProject { format: self.format(), written_by: env!("CARGO_PKG_VERSION"), doc: self })
            .map_err(|e| e.to_string())
    }

    /// The oldest format that reads this project right.
    fn format(&self) -> u32 {
        1 + u32::from(!self.levels.is_empty() || self.components.iter().any(|c| c.shaping.is_some() || c.face.is_some()))
    }

    /// A project from its file's text, refused when a newer Burin wrote it in a newer format.
    pub(super) fn from_text(text: &str) -> Result<Doc, Unreadable> {
        let stamp: FormatStamp = serde_json::from_str(text).map_err(|_| Unreadable::NotAProject)?;
        if stamp.format > FORMAT {
            return Err(Unreadable::Newer { format: stamp.format, written_by: stamp.written_by });
        }
        serde_json::from_str(text).map_err(|_| Unreadable::NotAProject)
    }
}

impl Doc {
    /// Takes out the shapes whose numbers nothing could draw (a damaged file), and brings sizes
    /// of material past making back to what a machine holds: how many shapes went.
    pub(super) fn leave_out_impossible(&mut self) -> usize {
        for job in std::iter::once(&mut self.job).chain(self.sheet_jobs.iter_mut()) {
            job.keep_sizes_sane();
        }
        let sane = |paths: &[Path]| paths.iter().all(|p| geom::sane(&p.pts));
        let before = self.vectors.len() + self.components.len();
        self.vectors.retain(|v| sane(&v.paths) && sane(&v.prim.paths()));
        self.components.retain(|c| {
            sane(&c.paths)
                && geom::sane(&[[c.height, c.base]])
                && c.surface.as_ref().is_none_or(|m| m.data.len() == m.w * m.h && geom::sane(&[m.at, [m.width, 0.0]]))
        });
        before - self.vectors.len() - self.components.len()
    }

    /// The machine settings with the home position as a place on the job. It's held measured from
    /// the X/Y zero, so that it goes along when the zero moves.
    pub(super) fn machine_on_job(&self) -> Machine {
        let zero = self.job.origin();
        let home = self.machine.home();
        self.machine.with_home([home[0] + zero[0], home[1] + zero[1], home[2]])
    }

    /// Changes the unit of the job, converting every stored length.
    pub(super) fn set_units(&mut self, units: Units) {
        if units == self.job.units {
            return;
        }
        let k = if units == Units::Mm { 25.4 } else { 1.0 / 25.4 };
        for j in std::iter::once(&mut self.job).chain(self.sheet_jobs.iter_mut()) {
            j.units = units;
            j.width *= k;
            j.height *= k;
            j.thickness *= k;
            j.spoil_board *= k;
            j.offset = [j.offset[0] * k, j.offset[1] * k];
            if let Some(p) = &mut j.picture {
                p.wide *= k;
            }
        }
        for g in &mut self.guides {
            g.at *= k;
            g.pivot *= k;
        }
        for b in &mut self.bitmaps {
            b.at = [b.at[0] * k, b.at[1] * k];
            b.width *= k;
        }
        let scale_paths = |paths: &mut Vec<Path>| {
            for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[0] *= k;
                p[1] *= k;
            }
        };
        for v in &mut self.vectors {
            scale_paths(&mut v.paths);
            v.prim = Prim::Free;
        }
        for c in &mut self.components {
            scale_paths(&mut c.paths);
            c.height *= k;
            c.base *= k;
            if let Some(limit) = c.shaping.as_mut().and_then(|s| s.limit.as_mut()) {
                *limit *= k;
            }
            if let Some(map) = &mut c.surface {
                map.at = [map.at[0] * k, map.at[1] * k];
                map.width *= k;
            }
        }
        for clip in self.levels.iter_mut().filter_map(|l| l.clip.as_mut()) {
            scale_paths(&mut clip.paths);
        }
        let metric = units == Units::Mm;
        for tp in &mut self.toolpaths {
            tp.op.change_units(k, metric);
            tp.moves =
                Arc::new(tp.moves.iter().map(|m| Move { p: [m.p[0] * k, m.p[1] * k, m.p[2] * k], rapid: m.rapid, join: m.join }).collect());
            if tp.kept_moves.is_some() {
                tp.kept_moves = Some(tp.moves.clone());
            }
            if let Some(steps) = &tp.kept_steps {
                tp.kept_steps = Some(Arc::new(
                    steps
                        .iter()
                        .map(|s| match s {
                            Step::Straight(m) => {
                                Step::Straight(Move { p: [m.p[0] * k, m.p[1] * k, m.p[2] * k], rapid: m.rapid, join: m.join })
                            }
                            Step::Arc { end, centre, counter_clockwise } => Step::Arc {
                                end: [end[0] * k, end[1] * k, end[2] * k],
                                centre: [centre[0] * k, centre[1] * k],
                                counter_clockwise: *counter_clockwise,
                            },
                        })
                        .collect(),
                ));
            }
        }
        let (m, home) = (self.machine, self.machine.home());
        self.machine = m
            .with_safe_z(m.safe_z() * k)
            .with_plunge_gap(m.plunge_gap() * k)
            .with_gap_above(m.gap_above() * k)
            .with_gap_below(m.gap_below().map(|g| g * k))
            .with_home([home[0] * k, home[1] * k, home[2] * k]);
    }

    pub(super) fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Whether a shape is on the side being worked on: always, unless the job is two-sided.
    fn on_active_side(&self, v: &Vector) -> bool {
        v.sheet == self.active_sheet && (!self.job.two_sided || v.face == self.active_face)
    }

    /// How many sheets the job has.
    pub(super) fn sheet_count(&self) -> usize {
        1 + self.extra_sheets as usize
    }

    /// A sheet's name: the one given it, or "Sheet n".
    pub(super) fn sheet_name(&self, k: usize) -> String {
        match self.sheet_names.get(k).map(|n| n.trim()) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => tf!("Sheet {}", k + 1),
        }
    }

    /// A sheet's material and origin.
    pub(super) fn sheet_job(&self, k: usize) -> &Job {
        if k == self.active_sheet as usize {
            &self.job
        } else {
            self.sheet_jobs.get(k).unwrap_or(&self.job)
        }
    }

    /// Puts the active sheet's material back in its place in `sheet_jobs`, with one place for every
    /// sheet (a sheet without one gets the active sheet's).
    pub(super) fn keep_active_job(&mut self) {
        let n = self.sheet_count();
        self.sheet_jobs.truncate(n);
        while self.sheet_jobs.len() < n {
            self.sheet_jobs.push(self.job.clone());
        }
        self.sheet_jobs[self.active_sheet as usize] = self.job.clone();
    }

    /// The room left between sheets side by side: a twentieth of the widest, at least a little.
    fn sheet_gap(&self) -> f64 {
        let widest = (0..self.sheet_count()).map(|k| self.sheet_job(k).width).fold(0.0, f64::max);
        (widest / 20.0).max(if self.job.units == Units::Mm { 20.0 } else { 0.8 })
    }

    /// How far to the right of the active sheet sheet `k` is drawn: the sheets lie side by side, in
    /// order, along their bottom edges.
    pub(super) fn sheet_shift(&self, k: usize) -> f64 {
        let gap = self.sheet_gap();
        let left = |k: usize| (0..k).map(|j| self.sheet_job(j).width + gap).sum::<f64>();
        left(k) - left(self.active_sheet as usize)
    }

    /// Whether a sheet's material (size, thickness, origin) is the active sheet's.
    pub(super) fn same_material(&self, k: usize) -> bool {
        let (a, b) = (self.sheet_job(k), &self.job);
        (a.width, a.height, a.thickness, a.spoil_board, a.z_on_bed, a.datum, a.use_offset, a.offset)
            == (b.width, b.height, b.thickness, b.spoil_board, b.z_on_bed, b.datum, b.use_offset, b.offset)
    }

    /// Whether a shape shows: on a visible layer and on the side being worked on.
    pub(super) fn shows(&self, v: &Vector) -> bool {
        self.on_active_side(v) && self.layers.get(v.layer).is_none_or(|l| l.visible)
    }

    /// Whether a shape can be chosen: showing, and its layer not locked.
    pub(super) fn can_pick(&self, v: &Vector) -> bool {
        self.on_active_side(v) && self.layers.get(v.layer).is_none_or(|l| l.visible && !l.locked)
    }

    /// Whether a toolpath belongs to the side being worked on.
    pub(super) fn toolpath_on_side(&self, t: &Toolpath) -> bool {
        t.sheet == self.active_sheet && (!self.job.two_sided || t.face == self.active_face)
    }

    pub(super) fn add_vector(&mut self, paths: Vec<Path>, prim: Prim) -> u64 {
        let id = self.new_id();
        self.vectors.push(Vector {
            id,
            paths,
            layer: self.active_layer,
            prim,
            construction: self.new_construction,
            members: Vec::new(),
            dimension: None,
            on_curve: None,
            turn: 0.0,
            piece: None,
            face: self.active_face,
            sheet: self.active_sheet,
        });
        id
    }

    /// The lines of every shape that can be cut, grouped or not, by what it goes by.
    pub(super) fn current_paths(&self) -> std::collections::HashMap<u64, Vec<Path>> {
        let mut out = std::collections::HashMap::new();
        for v in &self.vectors {
            v.gather(&v.paths, &mut out);
        }
        out
    }

    /// What's in the same piece as these shapes, these included.
    pub(super) fn with_their_pieces(&self, ids: &[u64]) -> Vec<u64> {
        let ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        let pieces: std::collections::HashSet<u64> = self.vectors.iter().filter(|v| ids.contains(&v.id)).filter_map(|v| v.piece).collect();
        self.vectors.iter().filter(|v| ids.contains(&v.id) || v.piece.is_some_and(|p| pieces.contains(&p))).map(|v| v.id).collect()
    }

    pub(super) fn put_in_piece(&mut self, ids: &[u64], piece: Option<u64>) {
        for v in self.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            v.piece = piece;
        }
    }

    /// The piece all of these shapes are in, if they share one.
    pub(super) fn shared_piece(&self, ids: &[u64]) -> Option<u64> {
        let mut found = self.vectors.iter().filter(|v| ids.contains(&v.id)).map(|v| v.piece);
        let first = found.next()??;
        found.all(|p| p == Some(first)).then_some(first)
    }

    /// One shape left alone isn't a piece any more.
    pub(super) fn tidy_pieces(&mut self) {
        fn count(v: &Vector, seen: &mut std::collections::HashMap<u64, usize>) {
            if let Some(piece) = v.piece {
                *seen.entry(piece).or_default() += 1;
            }
            for member in &v.members {
                count(member, seen);
            }
        }
        if self.piece_names.is_empty() && !self.vectors.iter().any(|v| v.piece.is_some()) {
            return;
        }
        let mut seen = std::collections::HashMap::new();
        for v in &self.vectors {
            count(v, &mut seen);
        }
        self.piece_names.retain(|p, _| seen.get(p).copied().unwrap_or(0) >= 2);
        for v in &mut self.vectors {
            v.each_mut(&mut |v| {
                if v.piece.is_some_and(|p| seen.get(&p).copied().unwrap_or(0) < 2) {
                    v.piece = None;
                }
            });
        }
    }

    /// Copies made together: a whole piece copied is a new piece, but part of one stays in it.
    pub(super) fn sort_out_copied_pieces(&mut self, copies: &[u64]) {
        let copied: Vec<u64> = self.vectors.iter().filter(|v| copies.contains(&v.id)).filter_map(|v| v.piece).collect();
        let mut done: Vec<u64> = Vec::new();
        for old in copied {
            if done.contains(&old) {
                continue;
            }
            done.push(old);
            let here = |v: &Vector| v.piece == Some(old);
            let among = self.vectors.iter().filter(|v| here(v) && copies.contains(&v.id)).count();
            let others = self.vectors.iter().filter(|v| here(v) && !copies.contains(&v.id)).count();
            if among == others {
                let name = self.next_piece_name();
                let new = self.new_id();
                for v in self.vectors.iter_mut().filter(|v| v.piece == Some(old) && copies.contains(&v.id)) {
                    v.piece = Some(new);
                }
                self.piece_names.insert(new, name);
            }
        }
    }

    /// The shape on the sheet that this is, or that holds it.
    pub(super) fn top_of(&self, id: u64) -> Option<u64> {
        self.vectors.iter().find(|v| v.holds(id)).map(|v| v.id)
    }
}

impl Default for Doc {
    fn default() -> Self {
        Doc {
            job: Job::default(),
            vectors: Vec::new(),
            piece_names: Default::default(),
            notes: String::new(),
            variables: Vec::new(),
            layers: vec![Layer::named(crate::i18n::tr("Layer 1"))],
            active_layer: 0,
            components: Vec::new(),
            levels: Vec::new(),
            active_level: 0,
            tools: default_tools(),
            tool_groups: Vec::new(),
            toolpaths: Vec::new(),
            machine: Machine::new(0.2, [0.0, 0.0, 0.8], 0.2),
            next_id: 1,
            constraints: Vec::new(),
            new_construction: false,
            active_face: 0,
            extra_sheets: 0,
            sheet_jobs: Vec::new(),
            sheet_names: Vec::new(),
            optimized_groups: Vec::new(),
            shape_formulas: Default::default(),
            fillets: Vec::new(),
            nest_copies: Default::default(),
            nest_fill: Default::default(),
            active_sheet: 0,
            bitmaps: Vec::new(),
            guides: Vec::new(),
            no_go: Vec::new(),
            no_go_gap: 0.0,
            cut_material: None,
        }
    }
}

/// Why a project's text couldn't be opened.
#[derive(Debug, PartialEq)]
pub(super) enum Unreadable {
    /// Saved by a newer Burin, in a format this one doesn't know: reading it could lose what it holds.
    Newer {
        format: u32,
        written_by: String,
    },
    NotAProject,
}

impl Unreadable {
    /// What to tell the person about the file at `path`.
    pub(super) fn say(&self, path: &std::path::Path) -> String {
        match self {
            Unreadable::Newer { written_by, .. } if !written_by.is_empty() => {
                tf!(
                    "{} was saved by Burin {}, which is newer than this one ({}). Update Burin to open it.",
                    path.display(),
                    written_by,
                    env!("CARGO_PKG_VERSION")
                )
            }
            Unreadable::Newer { .. } => {
                tf!("{} was saved by a newer Burin than this one ({}). Update Burin to open it.", path.display(), env!("CARGO_PKG_VERSION"))
            }
            Unreadable::NotAProject => tf!("{} is not a project made by this program.", path.display()),
        }
    }
}

/// A project as its file holds it: the format number and the Burin that wrote it, then the project.
#[derive(Serialize)]
struct WrittenProject<'a> {
    format: u32,
    written_by: &'static str,
    #[serde(flatten)]
    doc: &'a Doc,
}

/// The head of a project file, read first to tell whether this Burin can open the rest.
#[derive(Deserialize)]
struct FormatStamp {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    written_by: String,
}

fn is_zero(v: &u8) -> bool {
    *v == 0
}

fn default_layer_colour() -> [u8; 3] {
    [24, 26, 30]
}
