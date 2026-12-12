//! `Vector`: a shape on the sheet, or a group of them.
//!
//! Its number and what it was drawn as are private: the number is given by the project (`Doc`),
//! never twice, and what it was drawn as changes only through the functions here.

use super::{is_zero, Prim};

use burin_cam::codes::Code;
use burin_geometry::geom::{self, BoolOp, Linear, Path, P};

use serde::{Deserialize, Serialize};

/// How near the points of a shape must be to what it was drawn as for it still to be that, as a
/// share of its size: what the rules leave when they move points one by one.
const STILL_THAT_SHAPE: f64 = 1e-4;

/// How near a group's lines must be to its members', moved or stretched, as a share of their size.
const SAME_MEMBER: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vector {
    id: u64,
    pub paths: Vec<Path>,
    pub layer: usize,
    /// What it was drawn as.
    #[serde(flatten, with = "crate::prim::saved")]
    prim: Prim,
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
    pub dimension: Option<Box<super::dimension::Mark>>,
    /// When this is a text set along a curve: which, and how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_curve: Option<Box<burin_geometry::fonts::curve_text::CurveText>>,
    /// How far its box is turned (`turned_box.rs`), in degrees.
    #[serde(default, skip_serializing_if = "burin_geometry::geom::is_nought")]
    pub turn: f64,
}

impl Vector {
    /// A shape with this number, on the first layer, side and sheet, alone (not a group).
    pub fn new(id: u64, paths: Vec<Path>, prim: Prim) -> Vector {
        Vector {
            id,
            paths,
            layer: 0,
            prim,
            construction: false,
            members: Vec::new(),
            piece: None,
            face: 0,
            sheet: 0,
            dimension: None,
            on_curve: None,
            turn: 0.0,
        }
    }

    /// The same, on this layer, side and sheet.
    pub fn placed(mut self, layer: usize, face: u8, sheet: u8) -> Vector {
        (self.layer, self.face, self.sheet) = (layer, face, sheet);
        self
    }

    /// Its number, which no other shape of the project has.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// A new number for it, from `Doc::new_id` (`Doc::renumber` outside this crate).
    pub(crate) fn set_id(&mut self, id: u64) {
        self.id = id;
    }

    /// What it was drawn as.
    pub fn prim(&self) -> &Prim {
        &self.prim
    }

    /// Now drawn as this: its lines must already be that shape.
    pub fn set_prim(&mut self, prim: Prim) {
        self.prim = prim;
    }

    /// Its lines were changed by hand: it is no longer the circle, rectangle or text it was drawn as.
    pub fn forget_drawn_as(&mut self) {
        self.prim = Prim::Free;
    }

    /// The anchors of a curve, and whether it is closed, to change them; none for any other shape.
    pub fn curve_mut(&mut self) -> Option<(&mut Vec<burin_geometry::bezier::Anchor>, &mut bool)> {
        match &mut self.prim {
            Prim::Bezier { anchors, closed } => Some((anchors, closed)),
            _ => None,
        }
    }

    pub fn is_group(&self) -> bool {
        !self.members.is_empty()
    }

    /// What kind of shape it is, in a word.
    pub fn kind_name(&self) -> &'static str {
        match self.prim.kind() {
            Prim::Circle { .. } => burin_base::i18n::tr("Circle"),
            Prim::Ellipse { .. } => burin_base::i18n::tr("Ellipse"),
            Prim::Rect { .. } => burin_base::i18n::tr("Rectangle"),
            Prim::Polygon { .. } => burin_base::i18n::tr("Polygon"),
            Prim::Star { .. } => burin_base::i18n::tr("Star"),
            Prim::Arc { .. } => burin_base::i18n::tr("Arc"),
            Prim::Text { .. } => burin_base::i18n::tr("Text"),
            Prim::Code { code, .. } => code.kind.name(),
            Prim::Bezier { .. } => burin_base::i18n::tr("Curve"),
            _ if self.paths.first().is_some_and(|p| p.closed) => burin_base::i18n::tr("Shape"),
            _ => burin_base::i18n::tr("Line"),
        }
    }

    /// The outline of all it covers, as one: overlapping letters of a text, or shapes of a group,
    /// welded, each keeping its own insides.
    pub(crate) fn solid_outline(&self) -> Vec<Path> {
        if self.prim.is_text() {
            return geom::letters_welded(&self.paths);
        }
        let mut members = self.members.iter();
        match members.next() {
            None => self.paths.clone(),
            Some(first) => members.fold(first.solid_outline(), |all, m| geom::boolean(&all, &m.solid_outline(), BoolOp::Weld)),
        }
    }

    /// Whether it is a code, or a group with one in it.
    pub fn holds_a_code(&self) -> bool {
        self.prim.code().is_some() || self.members.iter().any(Vector::holds_a_code)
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
    pub fn members_now(&self) -> Option<Vec<Vector>> {
        if !self.is_group() || self.members.iter().map(Vector::line_count).sum::<usize>() != self.paths.len() {
            return None;
        }
        let mut at = 0;
        let mut out = Vec::with_capacity(self.members.len());
        // How far the group was turned since it was made.
        let since = self.turn - crate::turned_box::shared_turn(self.members.iter());
        for member in &self.members {
            let lines = &self.paths[at..at + member.line_count()];
            at += lines.len();
            let mut member = member.clone();
            if member.paths != lines {
                member.prim = geom::map_between(&member.paths, lines, SAME_MEMBER).map_or(Prim::Free, |f| member.prim.carried(&f));
                member.paths = lines.to_vec();
                member.turn = crate::turned_box::squared(member.turn + since);
            }
            out.push(member);
        }
        Some(out)
    }

    /// A group's members brought up to where its lines are now, groups inside it too, so that they
    /// can be changed (and `refresh_group_paths` gather them again).
    pub fn settle_members(&mut self) {
        if let Some(now) = self.members_now() {
            self.members = now;
        }
        for m in &mut self.members {
            m.settle_members();
        }
    }

    /// Moves every point by `f`: a move, a turn, a mirror or a stretch. It stays the kind of shape
    /// it was drawn as.
    pub fn place(&mut self, f: &impl Fn(P) -> P) {
        self.carry_turn(f);
        self.prim = self.prim.carried(f);
        for p in self.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            *p = f(*p);
        }
        // Shapes whose numbers say it all are drawn from them, so that they match to the last digit.
        if !matches!(self.prim, Prim::Free | Prim::Placed { .. }) {
            let drawn = self.prim.paths();
            if matches!(self.prim, Prim::Bezier { .. }) || geom::same_points(&drawn, &self.paths, self.slack(SAME_MEMBER)) {
                self.paths = drawn;
            }
        }
        if let (Some(on), Some(by)) = (&mut self.on_curve, Linear::of(f, [0.0, 0.0])) {
            on.grow(by.stretch());
        }
    }

    /// Moves it all by as much.
    pub fn shift(&mut self, dx: f64, dy: f64) {
        for p in self.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            *p = [p[0] + dx, p[1] + dy];
        }
        self.prim.translate(dx, dy);
    }

    /// After its points were moved one by one from `before`: it's still what it was drawn as when
    /// they moved together, as a shape resized or turned, and plain lines otherwise.
    pub(crate) fn follow_points(&mut self, before: &[Path]) {
        let together = geom::map_between(before, &self.paths, STILL_THAT_SHAPE)
            .filter(|f| Linear::of(f, [0.0, 0.0]).is_some_and(Linear::keeps_corners));
        self.prim = together.map_or(Prim::Free, |f| self.prim.carried(&f));
    }

    /// What a form would draw to make it (in its size on the sheet), and how that is turned or
    /// stretched. None for plain lines, or once its lines are no longer what it was drawn as.
    pub fn drawn_as(&self) -> Option<(Prim, Linear)> {
        if matches!(self.prim, Prim::Free | Prim::Bezier { .. }) {
            return None;
        }
        let slack = self.slack(STILL_THAT_SHAPE).max(geom::NEAR);
        geom::same_points(&self.prim.paths(), &self.paths, slack).then(|| self.prim.simplified())
    }

    /// This share of its size.
    fn slack(&self, share: f64) -> f64 {
        geom::bbox(&self.paths).map_or(0.0, |(lo, hi)| (hi[0] - lo[0]).max(hi[1] - lo[1]) * share)
    }

    /// The words it is made from, on a curve or not.
    pub fn words(&self) -> Option<&str> {
        self.on_curve.as_ref().map(|on| on.text.as_str()).or_else(|| self.prim.words())
    }

    /// Makes it again from other words, where and how it stands.
    pub fn set_words(&mut self, words: String) {
        if let Some(on) = &mut self.on_curve {
            on.text = words;
            self.paths = on.paths();
        } else if self.prim.words().is_some() {
            self.prim = self.prim.with_words(words);
            self.paths = self.prim.paths();
        }
    }

    /// The font it is written in, on a curve or not; None when it isn't a text.
    pub fn font(&self) -> Option<&str> {
        self.on_curve.as_ref().map(|on| on.style.font.as_str()).or_else(|| self.prim.font())
    }

    /// Makes it again in another font, where and how it stands.
    pub fn set_font(&mut self, font: &str) {
        if let Some(on) = &mut self.on_curve {
            on.style.font = font.to_string();
            self.paths = on.paths();
        } else if self.prim.font().is_some() {
            self.prim = self.prim.with_font(font);
            self.paths = self.prim.paths();
        }
    }

    /// Changes the code it is, and draws it again where and how it stands.
    pub fn change_code(&mut self, change: &dyn Fn(&mut Code)) {
        if let Some(code) = self.prim.code_mut() {
            change(code);
            self.paths = self.prim.paths();
        }
    }

    pub(super) fn holds(&self, id: u64) -> bool {
        self.id == id || self.members.iter().any(|m| m.holds(id))
    }

    /// A group's own lines made again from its members' (nested groups first), after they changed.
    pub fn refresh_group_paths(&mut self) {
        if self.is_group() {
            for m in &mut self.members {
                m.refresh_group_paths();
            }
            self.paths = self.members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
        }
    }

    /// This and everything in it, to look at.
    pub fn each(&self, f: &mut impl FnMut(&Vector)) {
        f(self);
        for member in &self.members {
            member.each(f);
        }
    }

    /// This and everything in it.
    pub fn each_mut(&mut self, f: &mut impl FnMut(&mut Vector)) {
        f(self);
        for member in &mut self.members {
            member.each_mut(f);
        }
    }

    /// The lines of this and of everything in it that can be cut, by what each goes by.
    pub(super) fn gather(&self, lines: &[Path], out: &mut std::collections::HashMap<u64, Vec<Path>>) {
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
