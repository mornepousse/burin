//! A bolt with its nut, instead of a wood screw: the nut is held in a T-shaped slot cut into the panel
//! the bolt goes into, from the bottom of the gap the bolt's finger sits in.

/// A bolt and its nut, in the job's unit.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Nut {
    /// The nut's width across its flats.
    pub width: f64,
    pub thickness: f64,
    /// The bolt's length under its head.
    pub length: f64,
}

/// The T-shaped slot for one nut, from the bottom of a gap: how far from its middle each side goes,
/// and how deep, all from the gap's bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TSlot {
    /// Half the width of the channel the bolt goes down.
    pub channel: f64,
    /// Half the width of the pocket the nut sits in.
    pub nut: f64,
    /// Where the pocket starts and ends, from the gap's bottom.
    pub pocket: [f64; 2],
    /// How deep the channel goes, past the bolt's end.
    pub reach: f64,
}

impl TSlot {
    /// The slot for `nut` on a bolt through a hole `bolt` wide, in a board `t` thick, with `play`
    /// left round the nut. The bolt goes through the other panel's finger, `t`, then into this one;
    /// the nut sits a nut's thickness short of the bolt's end, and the channel goes half a nut past it.
    pub(crate) fn new(nut: &Nut, bolt: f64, t: f64, play: f64) -> TSlot {
        let into = nut.length - t;
        let start = into - 2.0 * nut.thickness;
        TSlot {
            channel: bolt / 2.0,
            nut: nut.width / 2.0 + play,
            pocket: [start - play, start + nut.thickness + play],
            reach: into + nut.thickness / 2.0,
        }
    }

    /// The outline of the slot, going along the gap's bottom (`depth` in) past its middle `at`, as
    /// (distance along, depth) points.
    pub(crate) fn outline(&self, at: f64, depth: f64) -> [[f64; 2]; 12] {
        let (c, n, [a, b], r) = (self.channel, self.nut, self.pocket, self.reach);
        [
            [at - c, depth],
            [at - c, depth + a],
            [at - n, depth + a],
            [at - n, depth + b],
            [at - c, depth + b],
            [at - c, depth + r],
            [at + c, depth + r],
            [at + c, depth + b],
            [at + n, depth + b],
            [at + n, depth + a],
            [at + c, depth + a],
            [at + c, depth],
        ]
    }
}
