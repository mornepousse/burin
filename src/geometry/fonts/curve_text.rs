//! Text set along a curve: what it says, the curve it follows and where along it, so that it can
//! be changed, slid along or taken off again.

use crate::geometry::fonts::{self, TextAlign, TextStyle};
use crate::geometry::geom::{self, Path, P};
use serde::{Deserialize, Serialize};

/// Where along the curve a text is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Place {
    Start,
    Middle,
    End,
    /// Its middle at this share of the curve's length.
    At(f64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CurveText {
    pub text: String,
    pub height: f64,
    pub style: TextStyle,
    /// Where the text was before it was set on the curve.
    pub home: P,
    /// The curve's shape on the drawing, and its line as the text follows it.
    pub curve: u64,
    pub route: Path,
    /// How far apart the letters are, as a share of their widths.
    pub spacing: f64,
    /// How far above the curve.
    pub above: f64,
    /// The letters turn with the curve; they all stand up otherwise.
    pub turns: bool,
    /// It reads from the curve's end to its start, on the curve's other side.
    #[serde(default)]
    pub back: bool,
    pub place: Place,
}

impl CurveText {
    /// The curve as a line from end to end, back to its start when it's closed.
    fn line(&self) -> Vec<P> {
        let mut pts = self.route.pts.clone();
        if self.route.closed {
            pts.extend(pts.first().copied());
        }
        if self.back {
            pts.reverse();
        }
        pts
    }

    /// How much of the curve each letter takes.
    fn widths(&self) -> Vec<f64> {
        let style = self.letters();
        let right = |t: &str| geom::bbox(&fonts::text_paths(t, self.height, [0.0, 0.0], &style)).map(|(_, hi)| hi[0]);
        let bar = right("|").unwrap_or(0.0);
        let width = |c: char| (right(&format!("{c}|")).map_or(self.height * 0.3, |r| r - bar)).max(self.height * 0.25);
        self.text.chars().map(width).collect()
    }

    /// The font, each letter set on its own.
    fn letters(&self) -> TextStyle {
        TextStyle { align: TextAlign::Left, letter_gaps: Vec::new(), line_gaps: Vec::new(), ..self.style.clone() }
    }

    /// How far along the curve the text starts, for letters taking `used` of its `total` length.
    fn start(&self, used: f64, total: f64) -> f64 {
        match self.place {
            Place::Start => 0.0,
            Place::Middle => ((total - used) / 2.0).max(0.0),
            Place::End => (total - used).max(0.0),
            Place::At(share) if self.route.closed => share * total - used / 2.0,
            Place::At(share) => (share * total - used / 2.0).clamp(0.0, (total - used).max(0.0)),
        }
    }

    /// Its letters, set along the curve.
    pub fn paths(&self) -> Vec<Path> {
        let line = self.line();
        if line.len() < 2 {
            return Vec::new();
        }
        let total = geom::polyline_length(&line);
        let widths = self.widths();
        let style = self.letters();
        let mut s = self.start(widths.iter().sum::<f64>() * self.spacing, total);
        let mut paths = Vec::new();
        for (c, w) in self.text.chars().zip(&widths) {
            let advance = w * self.spacing;
            let mut at = s + advance / 2.0;
            // Slid past the start of a closed curve, it goes on round it.
            if self.route.closed && matches!(self.place, Place::At(_)) && total > 0.0 {
                at = at.rem_euclid(total);
            }
            let (at, dir) = along(&line, at);
            let origin = [at[0] - dir[1] * self.above, at[1] + dir[0] * self.above];
            let (k, si) = if self.turns { (dir[0], dir[1]) } else { (1.0, 0.0) };
            for mut g in fonts::text_paths(&c.to_string(), self.height, [-w / 2.0, 0.0], &style) {
                for p in &mut g.pts {
                    let (x, y) = (p[0], p[1]);
                    *p = [origin[0] + x * k - y * si, origin[1] + x * si + y * k];
                }
                paths.push(g);
            }
            s += advance;
        }
        paths
    }

    /// Its letters as much bigger as a shape made `across` and `up` times as long; not when that
    /// changes their proportions.
    pub fn grow(&mut self, [across, up]: [f64; 2]) {
        if (across - up).abs() <= 1e-6 * across.max(up) && up > geom::NIL {
            self.height *= up;
            self.above *= up;
        }
    }

    /// Puts it on the curve's other side, where it is along it.
    pub fn turn_back(&mut self) {
        self.back = !self.back;
        self.place = match self.place {
            Place::Start => Place::End,
            Place::Middle => Place::Middle,
            Place::End => Place::Start,
            Place::At(share) => Place::At(1.0 - share),
        };
    }

    /// The point of the curve under the middle of the text.
    pub fn anchor(&self) -> P {
        self.middle().0
    }

    /// The right way up: it reads from the left to the right where it is.
    pub fn set_upright(&mut self) {
        if self.middle().1[0] < -0.1 {
            self.back = !self.back;
        }
    }

    /// The point of the curve under the middle of the text, and the way it reads there.
    fn middle(&self) -> (P, P) {
        let line = self.line();
        let total = geom::polyline_length(&line);
        let used = self.widths().iter().sum::<f64>() * self.spacing;
        let mut at = self.start(used, total) + used / 2.0;
        if self.route.closed && total > 0.0 {
            at = at.rem_euclid(total);
        }
        along(&line, at.min(total))
    }

    /// How far along the curve, as a share of its length, the point nearest to `p` is.
    pub fn share_at(&self, p: P) -> f64 {
        let line = self.line();
        let (mut best, mut share, mut gone) = (f64::MAX, 0.0, 0.0);
        for w in line.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = dx.hypot(dy);
            let t = if len > 0.0 { (((p[0] - w[0][0]) * dx + (p[1] - w[0][1]) * dy) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
            let far = (p[0] - w[0][0] - dx * t).hypot(p[1] - w[0][1] - dy * t);
            if far < best {
                (best, share) = (far, gone + len * t);
            }
            gone += len;
        }
        if gone > 0.0 {
            share / gone
        } else {
            0.0
        }
    }
}

/// The point and direction `s` along a polyline; its last piece goes on past its end.
fn along(pts: &[P], s: f64) -> (P, P) {
    let mut left = s.max(0.0);
    for (k, w) in pts.windows(2).enumerate() {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= d || k + 2 == pts.len() {
            let t = if d > 0.0 { (left / d).min(1.0) } else { 0.0 };
            let k = d.max(geom::NIL);
            let at = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
            return (at, [(w[1][0] - w[0][0]) / k, (w[1][1] - w[0][1]) / k]);
        }
        left -= d;
    }
    (pts.first().copied().unwrap_or_default(), [1.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(route: Path, place: Place) -> CurveText {
        CurveText {
            text: "AB".into(),
            height: 1.0,
            style: Default::default(),
            home: [0.0, 0.0],
            curve: 1,
            route,
            spacing: 1.0,
            above: 0.0,
            turns: true,
            back: false,
            place,
        }
    }

    fn middle(paths: &[Path]) -> P {
        let (lo, hi) = geom::bbox(paths).unwrap();
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    }

    #[test]
    fn a_text_slides_along_an_open_curve_and_stays_on_it() {
        let line = Path::open(vec![[0.0, 3.0], [20.0, 3.0]]);
        for (share, x) in [(0.25, 5.0), (0.8, 16.0)] {
            let t = on(line.clone(), Place::At(share));
            assert!((middle(&t.paths())[0] - x).abs() < 0.3, "{:?}", middle(&t.paths()));
            assert!((t.share_at([x, 9.0]) - share).abs() < geom::SAME);
            assert!((t.anchor()[0] - x).abs() < geom::SAME);
        }
        let (lo, _) = geom::bbox(&on(line, Place::At(0.0)).paths()).unwrap();
        assert!(lo[0] > -0.3, "{lo:?}");
    }

    #[test]
    fn a_text_goes_over_to_the_other_side_where_it_is() {
        let mut t = on(Path::open(vec![[0.0, 3.0], [20.0, 3.0]]), Place::At(0.25));
        t.turn_back();
        let m = middle(&t.paths());
        assert!((m[0] - 5.0).abs() < 0.3 && m[1] < 3.0, "{m:?}");
        assert!((t.anchor()[0] - 5.0).abs() < geom::SAME);
    }

    #[test]
    fn a_text_starts_the_right_way_up() {
        let mut t = on(Path::open(vec![[20.0, 3.0], [0.0, 3.0]]), Place::Start);
        t.set_upright();
        let m = middle(&t.paths());
        assert!(m[0] < 2.0 && m[1] > 3.0, "at the left, above: {m:?}");
        let before = t.clone();
        t.set_upright();
        assert_eq!(t, before);
    }

    #[test]
    fn a_text_goes_round_a_closed_curve_past_its_start() {
        let ring = Path::closed(geom::circle([0.0, 0.0], 5.0));
        let t = on(ring, Place::At(0.0));
        // The circle starts at its right: the text is upright there, half of it each side of the start.
        let m = middle(&t.paths());
        assert!(m[1].abs() < 0.3 && m[0] < 5.2, "{m:?}");
    }
}
