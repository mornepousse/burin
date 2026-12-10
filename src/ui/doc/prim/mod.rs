//! `Prim`: how a shape was made, so it can still be edited as that shape.

use crate::codes::Code;
use crate::geom::{self, Linear, Path, P};

use serde::{Deserialize, Serialize};

mod placing;
pub(super) mod saved;

/// How a shape was made, so it can still be edited as that shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) enum Prim {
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
    /// A QR code, a bar code...: all it cuts. `at` is the bottom left of the whole of it.
    Code {
        at: P,
        code: Code,
    },
    /// Another kind of shape, turned, mirrored or stretched about its anchor since it was drawn.
    /// Saved in its own way (saved.rs), and made only by `Prim::placed`.
    #[serde(skip)]
    Placed {
        made: Box<Prim>,
        by: Linear,
    },
}

impl Prim {
    /// What it was drawn as, however it has been turned or stretched since.
    pub(in crate::ui) fn kind(&self) -> &Prim {
        match self {
            Prim::Placed { made, .. } => made.kind(),
            drawn => drawn,
        }
    }

    pub(in crate::ui) fn is_text(&self) -> bool {
        matches!(self.kind(), Prim::Text { .. })
    }

    /// The code it is, if it is one.
    pub(in crate::ui) fn code(&self) -> Option<&Code> {
        match self.kind() {
            Prim::Code { code, .. } => Some(code),
            _ => None,
        }
    }

    /// Whether many lines make it, from words: it is moved whole, rather than point by point.
    pub(in crate::ui) fn is_words(&self) -> bool {
        matches!(self.kind(), Prim::Text { .. } | Prim::Code { .. })
    }

    /// How it has been turned, mirrored or stretched since it was drawn.
    pub(in crate::ui) fn turned(&self) -> Linear {
        match self {
            Prim::Placed { by, .. } => *by,
            _ => Linear::NONE,
        }
    }

    /// The words it is made from: what copies with variables and plates fill in.
    pub(in crate::ui) fn words(&self) -> Option<&str> {
        match self.kind() {
            Prim::Text { text, .. } => Some(text),
            Prim::Code { code, .. } => Some(&code.text),
            _ => None,
        }
    }

    /// The same shape made from other words; one made from none stays as it is.
    #[must_use]
    pub(in crate::ui) fn with_words(&self, words: String) -> Prim {
        let mut now = self.clone();
        match &mut now {
            Prim::Placed { made, .. } => **made = made.with_words(words),
            Prim::Text { text, .. } => *text = words,
            Prim::Code { code, .. } => code.text = words,
            _ => {}
        }
        now
    }

    /// The font a text is written in.
    pub(in crate::ui) fn font(&self) -> Option<&str> {
        match self.kind() {
            Prim::Text { style, .. } => Some(&style.font),
            _ => None,
        }
    }

    /// The code it is, to be changed.
    pub(in crate::ui) fn code_mut(&mut self) -> Option<&mut Code> {
        match self {
            Prim::Placed { made, .. } => made.code_mut(),
            Prim::Code { code, .. } => Some(code),
            _ => None,
        }
    }

    /// The same text in another font; what isn't a text stays as it is.
    #[must_use]
    pub(in crate::ui) fn with_font(&self, font: &str) -> Prim {
        let mut now = self.clone();
        match &mut now {
            Prim::Placed { made, .. } => **made = made.with_font(font),
            Prim::Text { style, .. } => style.font = font.to_string(),
            _ => {}
        }
        now
    }

    pub(in crate::ui) fn paths(&self) -> Vec<Path> {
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
            Prim::Code { at, code } => code_paths(*at, code),
            Prim::Bezier { anchors, closed } => {
                let pts = crate::bezier::sample(anchors, *closed);
                vec![if *closed { Path::closed(pts) } else { Path::open(pts) }]
            }
            Prim::Placed { made, by } => {
                let at = made.anchor();
                let mut paths = made.paths();
                for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                    *p = by.about(at, *p);
                }
                paths
            }
        }
    }

    pub(in crate::ui) fn translate(&mut self, dx: f64, dy: f64) {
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
            Prim::Text { at, .. } | Prim::Code { at, .. } => {
                at[0] += dx;
                at[1] += dy;
            }
            Prim::Bezier { anchors, .. } => {
                for a in anchors {
                    *a = a.moved(&|p: P| [p[0] + dx, p[1] + dy]);
                }
            }
            Prim::Placed { made, .. } => made.translate(dx, dy),
        }
    }
}

/// The outlines of a code; none when its text can't be one.
fn code_paths(at: P, code: &Code) -> Vec<Path> {
    let mut paths = code.shapes().map_or_else(|_| Vec::new(), |shapes| shapes.paths);
    for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        *p = [p[0] + at[0], p[1] + at[1]];
    }
    paths
}
