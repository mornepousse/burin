//! A board seen as layers in the carve preview: coats of paint on top, or plies that repeat down
//! the board, so a carving shows which layer each cut reaches; or a thin board lit from behind,
//! as a lithophane looks hanging in a window. Burin's own extra.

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
    /// Lit from behind: the light that comes through what is left of the board. The one coat
    /// holds the lamp's colour and the thickness that lets half of its light through.
    Backlit,
}

/// How a screen's values stand to amounts of light.
const SCREEN_GAMMA: f64 = 2.2;

impl BoardLayers {
    pub fn is_plain(&self) -> bool {
        self.kind == LayerKind::Plain || self.coats.iter().all(|c| c.thickness <= 0.0)
    }

    /// The colour at `depth` below the top, or None where the board's own material shows.
    pub fn colour_at(&self, depth: f64) -> Option<[u8; 3]> {
        if self.is_plain() || depth < 0.0 || self.kind == LayerKind::Backlit {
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

    /// What shows through `left` of material, lit from behind: the lamp's colour, halved for each
    /// half-light thickness it crosses. None unless the board is lit from behind.
    pub fn glow(&self, left: f64) -> Option<[f32; 3]> {
        if self.kind != LayerKind::Backlit || self.is_plain() {
            return None;
        }
        let lamp = self.coats[0];
        let through = 0.5f64.powf(left.max(0.0) / lamp.thickness);
        // A screen's values aren't amounts of light: half the light shows as 186 of 255, not 127.
        let shown = through.powf(1.0 / SCREEN_GAMMA) as f32;
        Some(lamp.colour.map(|v| v as f32 * shown))
    }

    /// A lamp behind the board to start from: warm white, half the light through a quarter of the
    /// board, so a lithophane's thin and thick parts show clearly apart.
    pub fn backlit(thickness: f64) -> Self {
        BoardLayers { kind: LayerKind::Backlit, coats: vec![Coat { thickness: thickness / 4.0, colour: [255, 236, 200] }] }
    }

    /// A painted top to start from: one coat, a fiftieth of the board's thickness.
    pub fn painted(thickness: f64) -> Self {
        BoardLayers { kind: LayerKind::Painted, coats: vec![Coat { thickness: thickness / 50.0, colour: [40, 60, 110] }] }
    }

    /// Plies to start from: two colours, each a tenth of the board's thickness.
    pub fn laminated(thickness: f64) -> Self {
        BoardLayers {
            kind: LayerKind::Laminated,
            coats: vec![
                Coat { thickness: thickness / 10.0, colour: [226, 196, 150] },
                Coat { thickness: thickness / 10.0, colour: [120, 78, 44] },
            ],
        }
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
    fn a_thin_spot_lets_more_light_through_than_a_thick_one() {
        let l = BoardLayers::backlit(2.0);
        let thin = l.glow(0.5).unwrap();
        let thick = l.glow(2.5).unwrap();
        // 16 times the light, as a screen shows it.
        assert!((thin[0] / thick[0] - 16f32.powf(1.0 / 2.2)).abs() < 0.01, "{thin:?} {thick:?}");
        assert!((thin[0] - 186.1).abs() < 0.2, "half the light through half a millimetre: {thin:?}");
        assert_eq!(l.colour_at(1.0), None, "a lit board has no coloured layers");
        assert_eq!(BoardLayers::painted(3.0).glow(1.0), None);
    }

    #[test]
    fn a_plain_board_has_no_layers() {
        assert_eq!(BoardLayers::default().colour_at(1.0), None);
        let mut l = BoardLayers::painted(10.0);
        l.coats[0].thickness = 0.0;
        assert_eq!(l.colour_at(0.0), None);
    }
}
