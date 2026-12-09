//! A board seen as layers in the carve preview: coats of paint on top, or plies that repeat down
//! the board, so a carving shows which layer each cut reaches. Burin's own extra.

use serde::{Deserialize, Serialize};

/// One layer from the top down: how thick it is, in the job's units, and its colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coat {
    pub thickness: f64,
    pub colour: [u8; 3],
}

/// How the board is made up, as the preview shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BoardLayers {
    pub kind: LayerKind,
    /// From the top down.
    pub coats: Vec<Coat>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    /// One material all through.
    #[default]
    Plain,
    /// The coats on top, the board's own material below them.
    Painted,
    /// The coats over and over again, all the way down.
    Laminated,
}

impl BoardLayers {
    pub fn is_plain(&self) -> bool {
        self.kind == LayerKind::Plain || self.coats.iter().all(|c| c.thickness <= 0.0)
    }

    /// The colour at `depth` below the top, or None where the board's own material shows.
    pub fn colour_at(&self, depth: f64) -> Option<[u8; 3]> {
        if self.is_plain() || depth < 0.0 {
            return None;
        }
        let total: f64 = self.coats.iter().map(|c| c.thickness.max(0.0)).sum();
        let depth = match self.kind {
            LayerKind::Laminated => depth % total,
            _ if depth >= total => return None,
            _ => depth,
        };
        let mut down = 0.0;
        for c in &self.coats {
            down += c.thickness.max(0.0);
            if depth < down {
                return Some(c.colour);
            }
        }
        self.coats.last().map(|c| c.colour)
    }

    /// A painted top to start from: one coat, a fiftieth of the board's thickness.
    pub fn painted(thickness: f64) -> Self {
        BoardLayers { kind: LayerKind::Painted, coats: vec![Coat { thickness: thickness / 50.0, colour: [40, 60, 110] }] }
    }

    /// Plies to start from: two colours, each a tenth of the board's thickness.
    pub fn laminated(thickness: f64) -> Self {
        BoardLayers { kind: LayerKind::Laminated, coats: vec![Coat { thickness: thickness / 10.0, colour: [226, 196, 150] }, Coat { thickness: thickness / 10.0, colour: [120, 78, 44] }] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_shows_only_in_its_own_thickness() {
        let l = BoardLayers::painted(10.0);
        assert_eq!(l.colour_at(0.1), Some([40, 60, 110]));
        assert_eq!(l.colour_at(0.3), None, "below the 0.2 coat, the wood");
    }

    #[test]
    fn plies_repeat_down_the_board() {
        let l = BoardLayers::laminated(10.0);
        let (a, b) = (l.coats[0].colour, l.coats[1].colour);
        assert_eq!(l.colour_at(0.5), Some(a));
        assert_eq!(l.colour_at(1.5), Some(b));
        assert_eq!(l.colour_at(2.5), Some(a));
        assert_eq!(l.colour_at(9.5), Some(b));
    }

    #[test]
    fn a_plain_board_has_no_layers() {
        assert_eq!(BoardLayers::default().colour_at(1.0), None);
        let mut l = BoardLayers::painted(10.0);
        l.coats[0].thickness = 0.0;
        assert_eq!(l.colour_at(0.0), None);
    }
}
