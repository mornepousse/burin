//! Drawing lines point by point: the next point's place typed at the pointer, in the way Up and
//! Down choose, and points pulled while the button is held, which bend the line there.

use crate::bezier::Anchor;
use crate::geom::P;
use crate::i18n::tr;
use crate::project::DrawKind;
use crate::ui::app::{App, LeftForm};
use crate::ui::theme;
use egui::{vec2, Align2, Color32, FontId, Key, Painter, Stroke};
use std::collections::BTreeMap;

/// What the numbers typed at the pointer say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LineMode {
    /// How far, toward the pointer.
    #[default]
    Length,
    /// How far, and in which direction.
    LengthAngle,
    /// Where, from the job's zero.
    Place,
    /// Where, from the last point.
    Offset,
}

impl LineMode {
    const ALL: [LineMode; 4] = [LineMode::Length, LineMode::LengthAngle, LineMode::Place, LineMode::Offset];

    fn name(self) -> &'static str {
        match self {
            LineMode::Length => tr("Length"),
            LineMode::LengthAngle => tr("Length, angle"),
            LineMode::Place => tr("X, Y"),
            LineMode::Offset => tr("X, Y from the last point"),
        }
    }

    /// The one `by` places further down the list, round and round.
    fn turned(self, by: i32) -> LineMode {
        let at = Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as i32;
        Self::ALL[(at + by).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// The line tool, besides the points placed (which its form holds).
#[derive(Default)]
pub(crate) struct LineTool {
    pub mode: LineMode,
    /// The points pulled into bends: how far each one's handle toward the next point reaches.
    pub bends: BTreeMap<usize, P>,
    /// The last point is being pulled.
    pub pulling: bool,
}

impl App {
    /// The points of the line being drawn, when a line tool is in hand.
    pub(crate) fn line_points(&self) -> Option<&Vec<P>> {
        match &self.drawing.left {
            LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve) => Some(&f.points),
            _ => None,
        }
    }

    /// Where the numbers typed put the next point; none when they don't say.
    fn typed_line_point(&self, values: &[f64]) -> Option<P> {
        let last = self.line_points()?.last().copied();
        let Some(last) = last else {
            // The first point: only a place says where.
            let zero = self.work.doc.job.origin();
            return match values {
                [x, y] => Some([zero[0] + x, zero[1] + y]),
                _ => None,
            };
        };
        let toward = || {
            let c = self.drawing.view2d.cursor?;
            let at = self.line_point(c, Some(last)).0;
            let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
            (dx.hypot(dy) > crate::geom::NIL).then(|| dy.atan2(dx))
        };
        let polar = |length: f64, angle: f64| [last[0] + length * angle.cos(), last[1] + length * angle.sin()];
        match (self.drawing.line_tool.mode, values) {
            (LineMode::Length | LineMode::LengthAngle, [length]) => Some(polar(*length, toward()?)),
            (LineMode::Length | LineMode::LengthAngle, [length, angle]) => Some(polar(*length, angle.to_radians())),
            (LineMode::Place, [x, y]) => {
                let zero = self.work.doc.job.origin();
                Some([zero[0] + x, zero[1] + y])
            }
            (LineMode::Offset, [x, y]) => Some([last[0] + x, last[1] + y]),
            _ => None,
        }
    }

    /// The keys of the line tool: digits are the next point's place, Enter puts it there, Up and
    /// Down change what they say, Backspace takes back a digit, then the last point. True when
    /// the keys pressed were for it.
    pub(crate) fn line_tool_keys(&mut self, ctx: &egui::Context) -> bool {
        let Some(count) = self.line_points().map(Vec::len) else { return false };
        let (text, pressed) = ctx.input(|i| {
            let text: String = i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect();
            (text, [Key::Enter, Key::Escape, Key::Backspace, Key::ArrowUp, Key::ArrowDown].map(|k| i.key_pressed(k)))
        });
        let [enter, escape, back, up, down] = pressed;
        if count > 0 && up != down {
            self.drawing.line_tool.mode = self.drawing.line_tool.mode.turned(if down { 1 } else { -1 });
            return true;
        }
        let digits: String = text
            .chars()
            .filter(|c| {
                c.is_ascii_digit()
                    || !self.drawing.typed.is_empty() && matches!(c, '+' | '*' | '/')
                    || matches!(c, '.' | '-' | ',' | ';' | '(' | ')')
            })
            .collect();
        if !digits.is_empty() {
            self.drawing.typed.push_str(&digits);
            return true;
        }
        if self.drawing.typed.is_empty() {
            if back && count > 0 {
                if let LeftForm::Draw(f) = &mut self.drawing.left {
                    f.points.pop();
                }
                self.drawing.line_tool.bends.remove(&(count - 1));
                return true;
            }
            return false;
        }
        if back {
            self.drawing.typed.pop();
            return true;
        }
        if escape {
            self.drawing.typed.clear();
            return true;
        }
        if !enter {
            return false;
        }
        let typed = std::mem::take(&mut self.drawing.typed);
        match crate::ui::drawing::canvas::typed_numbers(&typed).and_then(|v| self.typed_line_point(&v)) {
            Some(p) => self.add_line_point(p),
            None => self.work.notices.status = tf!("Can't read {} as: {}.", typed, self.drawing.line_tool.mode.name()),
        }
        true
    }

    /// Adds a point to the line being drawn.
    pub(super) fn add_line_point(&mut self, at: P) {
        if let LeftForm::Draw(f) = &mut self.drawing.left {
            // One taken back at this place may have been bent.
            self.drawing.line_tool.bends.remove(&f.points.len());
            f.points.push(at);
            f.next = at;
            f.delta = [0.0, 0.0];
            f.step = [0.0, 0.0];
        }
    }

    /// A point of the lines tool placed with the button held is pulled: its handles follow the
    /// pointer, and the line bends there. `press` is where the button went down this frame.
    /// True while pulling.
    pub(super) fn pull_line_point(&mut self, press: Option<egui::Pos2>, pointer: Option<egui::Pos2>, let_go: bool) -> bool {
        let lines = matches!(&self.drawing.left, LeftForm::Draw(f) if f.kind == DrawKind::Polyline);
        let count = self.line_points().map_or(0, Vec::len);
        if count == 0 {
            self.drawing.line_tool.bends.clear();
            self.drawing.line_tool.pulling = false;
        }
        if let Some(p) = press.filter(|_| lines) {
            let last = self.line_points().and_then(|q| q.last().copied());
            let at = self.line_point(self.drawing.view2d.to_world(p), last).0;
            self.add_line_point(at);
            self.drawing.line_tool.pulling = true;
        }
        if !self.drawing.line_tool.pulling {
            return false;
        }
        let Some(k) = self.line_points().map_or(0, Vec::len).checked_sub(1) else { return false };
        let at = self.line_points().map_or([0.0, 0.0], |q| q[k]);
        if let Some(p) = pointer {
            let to = self.drawing.view2d.to_world(p);
            self.drawing.line_tool.bends.insert(k, [to[0] - at[0], to[1] - at[1]]);
        }
        if let_go {
            self.drawing.line_tool.pulling = false;
        }
        true
    }

    /// The line being drawn as points with handles, when some were pulled.
    pub(super) fn bent_line(&self, points: &[P]) -> Option<Vec<Anchor>> {
        let bent = self.drawing.line_tool.bends.keys().any(|k| *k < points.len());
        bent.then(|| {
            points
                .iter()
                .enumerate()
                .map(|(k, p)| match self.drawing.line_tool.bends.get(&k) {
                    Some(h) => {
                        Anchor { at: *p, back: [p[0] - h[0], p[1] - h[1]], on: [p[0] + h[0], p[1] + h[1]], smooth: true, smart: false }
                    }
                    None => Anchor::corner(*p),
                })
                .collect()
        })
    }

    /// Beside the pointer: what the numbers say, and those typed, or what they'd be as it is.
    pub(super) fn paint_line_tool(&self, painter: &Painter) {
        let Some(points) = self.line_points() else { return };
        let Some(c) = self.drawing.view2d.cursor else { return };
        let blue = Color32::from_rgb(0, 110, 230);
        for (k, h) in &self.drawing.line_tool.bends {
            let Some(p) = points.get(*k) else { continue };
            let ends = [[p[0] - h[0], p[1] - h[1]], [p[0] + h[0], p[1] + h[1]]].map(|q| self.drawing.view2d.to_screen(q));
            painter.line_segment(ends, Stroke::new(1.0, blue.gamma_multiply(0.6)));
            for e in ends {
                painter.circle(e, 3.0, Color32::WHITE, Stroke::new(1.0, blue));
            }
        }
        let trim = crate::cam::toolpath::trim;
        let round = |v: f64| trim((v * 1000.0).round() / 1000.0);
        let Some(last) = points.last().copied().filter(|_| !self.drawing.line_tool.pulling) else {
            if !self.drawing.typed.is_empty() {
                self.paint_typed(painter, c, &format!("{} : {}", LineMode::Place.name(), self.drawing.typed));
            }
            return;
        };
        let at = self.line_point(c, Some(last)).0;
        let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
        let zero = self.work.doc.job.origin();
        let shown = if !self.drawing.typed.is_empty() {
            self.drawing.typed.clone()
        } else {
            match self.drawing.line_tool.mode {
                LineMode::Length => round(dx.hypot(dy)),
                LineMode::LengthAngle => format!("{}, {}°", round(dx.hypot(dy)), round(dy.atan2(dx).to_degrees())),
                LineMode::Place => format!("{}, {}", round(at[0] - zero[0]), round(at[1] - zero[1])),
                LineMode::Offset => format!("{}, {}", round(dx), round(dy)),
            }
        };
        self.paint_typed(painter, c, &format!("{} : {shown}", self.drawing.line_tool.mode.name()));
    }

    fn paint_typed(&self, painter: &Painter, cursor: P, text: &str) {
        let at = self.drawing.view2d.to_screen(cursor) + vec2(14.0, 46.0);
        let colour = if self.drawing.typed.is_empty() { theme::MUTED() } else { theme::TEXT() };
        let galley = painter.layout_no_wrap(text.to_string(), FontId::proportional(12.5), colour);
        // Two small arrows before the words: Up and Down change them.
        let words = at + vec2(13.0, 0.0);
        let r = Align2::LEFT_TOP.anchor_size(at, galley.size() + vec2(13.0, 0.0)).expand2(vec2(6.0, 3.0));
        painter.rect_filled(r, 4.0, theme::CARD());
        let middle = egui::pos2(at.x + 4.0, r.center().y);
        for way in [-1.0, 1.0] {
            let tip = middle + vec2(0.0, 6.0 * way);
            let base = middle + vec2(0.0, 2.0 * way);
            painter.add(egui::Shape::convex_polygon(vec![tip, base - vec2(4.0, 0.0), base + vec2(4.0, 0.0)], theme::ACCENT, Stroke::NONE));
        }
        painter.galley(words, galley, colour);
    }
}
