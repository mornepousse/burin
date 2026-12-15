//! `Job`: the material a sheet is cut from, its looks and its origin.
//!
//! Its sizes and the origin's offset are private, for one rule: they always make sense (see
//! `keep_sizes_sane`). They are read with their functions and changed with `set_` ones, which
//! bring a size that makes no sense back within what a machine can hold.

use super::{Datum, Units};

use burin_geometry::geom::P;

use serde::{Deserialize, Serialize};

/// The looks a board can have in the 3D view: each one's name and the two colours (red, green,
/// blue) it is drawn with.
pub const MATERIALS: [(&str, [u8; 3], [u8; 3]); 5] = [
    ("Beech Dark", [247, 201, 142], [232, 170, 112]),
    ("Maple", [248, 226, 186], [236, 208, 160]),
    ("Oak", [214, 170, 112], [186, 138, 84]),
    ("Cherry", [190, 112, 76], [160, 84, 54]),
    ("Walnut", [128, 88, 62], [96, 62, 42]),
];

/// The choices of detail for the 3D model: each one's name, the line said under it, and how many
/// points the model's grid has.
pub const RESOLUTIONS: [(&str, &str, usize); 4] = [
    ("Standard (fastest)", "1 million points", 1_000_000),
    ("High", "2 million points", 2_000_000),
    ("Very High", "4 million points", 4_000_000),
    ("Highest", "8 million points", 8_000_000),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    width: f64,
    height: f64,
    thickness: f64,
    /// The board under the material, which the tool may cut into on the way through.
    #[serde(default)]
    spoil_board: f64,
    pub units: Units,
    pub z_on_bed: bool,
    pub datum: Datum,
    use_offset: bool,
    offset: P,
    pub resolution: usize,
    /// How the model looks: `None` means a solid colour.
    pub material: Option<usize>,
    pub solid: [u8; 3],
    /// How the wood looks in the carve preview: `None` means the solid colour.
    pub preview_material: Option<usize>,
    /// The board's own picture, for the look after those of `MATERIALS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<super::pictures::BoardPicture>,
    /// The board as layers in the carve preview: coats of paint on top, or plies.
    #[serde(default, skip_serializing_if = "burin_model3d::layers::BoardLayers::is_plain")]
    pub layers: burin_model3d::layers::BoardLayers,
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
    pub const WIDEST_MM: f64 = 50_000.0;
    pub const THICKEST_MM: f64 = 2_000.0;

    /// The material's width (along X), in its units.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Its depth (along Y).
    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// The board under the material, which the tool may cut into on the way through.
    pub fn spoil_board(&self) -> f64 {
        self.spoil_board
    }

    /// Whether the origin is moved from the datum by `offset`.
    pub fn use_offset(&self) -> bool {
        self.use_offset
    }

    /// How far the origin is moved from the datum, when `use_offset`.
    pub fn offset(&self) -> P {
        self.offset
    }

    pub fn set_width(&mut self, width: f64) {
        self.width = width;
        self.keep_sizes_sane();
    }

    pub fn set_height(&mut self, height: f64) {
        self.height = height;
        self.keep_sizes_sane();
    }

    pub fn set_thickness(&mut self, thickness: f64) {
        self.thickness = thickness;
        self.keep_sizes_sane();
    }

    pub fn set_spoil_board(&mut self, spoil_board: f64) {
        self.spoil_board = spoil_board;
        self.keep_sizes_sane();
    }

    pub fn set_use_offset(&mut self, use_offset: bool) {
        self.use_offset = use_offset;
    }

    pub fn set_offset(&mut self, offset: P) {
        self.offset = offset;
        self.keep_sizes_sane();
    }

    /// The same material in other units: its sizes, origin and picture times `k`.
    pub fn change_units(&mut self, units: Units, k: f64) {
        self.units = units;
        (self.width, self.height, self.thickness, self.spoil_board) =
            (self.width * k, self.height * k, self.thickness * k, self.spoil_board * k);
        self.offset = [self.offset[0] * k, self.offset[1] * k];
        if let Some(p) = &mut self.picture {
            p.wide *= k;
        }
    }

    /// The same job with this width, depth and thickness.
    pub fn with_size(mut self, width: f64, height: f64, thickness: f64) -> Job {
        (self.width, self.height, self.thickness) = (width, height, thickness);
        self.keep_sizes_sane();
        self
    }

    /// Brings sizes that make no sense back within what a machine can hold; true when one changed.
    pub fn keep_sizes_sane(&mut self) -> bool {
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
    pub fn points(&self) -> usize {
        RESOLUTIONS[self.resolution.min(3)].2
    }
    /// How deep the tool may go before anything is wrong: through the material and into its board.
    pub fn deepest_allowed(&self) -> f64 {
        self.thickness + self.spoil_board.max(0.0)
    }
    pub fn unit(&self) -> &'static str {
        self.units.word()
    }
    /// Whether the job counts in millimetres.
    pub fn metric(&self) -> bool {
        self.units == Units::Mm
    }
    /// A length of this job as the screen shows it.
    pub fn shown(&self, length: f64) -> String {
        burin_base::lengths::shown(length, self.metric())
    }
    fn datum_point(&self) -> P {
        self.datum.of_box([0.0, 0.0], [self.width, self.height])
    }
    /// Makes this job position the machine's X0 Y0.
    pub fn set_origin(&mut self, at: P) {
        let d = self.datum_point();
        self.offset = [d[0] - at[0], d[1] - at[1]];
        self.use_offset = self.offset != [0.0, 0.0];
    }
    /// The job position that becomes the machine's X0 Y0.
    pub fn origin(&self) -> P {
        let mut o = self.datum_point();
        if self.use_offset {
            o[0] -= self.offset[0];
            o[1] -= self.offset[1];
        }
        o
    }

    /// How near sizes must be for shapes to be alike when nothing was typed: a tenth of a percent
    /// of the job.
    pub fn similar_tolerance(&self) -> f64 {
        self.width.max(self.height) * 1e-3
    }

    /// The fast moves' rate for the usual estimate, in its units a minute.
    pub fn usual_rapid(&self) -> f64 {
        if self.units == Units::Inches {
            burin_cam::toolpath::RAPID_RATE_MM / 25.4
        } else {
            burin_cam::toolpath::RAPID_RATE_MM
        }
    }

    /// Where a place on one face of the job is on its other face.
    pub fn through(&self, p: P) -> P {
        if self.flip_around_y {
            [self.width - p[0], p[1]]
        } else {
            [p[0], self.height - p[1]]
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_that_makes_no_sense_is_brought_back_when_set() {
        let mut job = Job { units: Units::Mm, ..Job::default() };
        job.set_width(f64::NAN);
        job.set_height(-5.0);
        job.set_thickness(0.0);
        job.set_spoil_board(-1.0);
        job.set_offset([1e9, -1e9]);
        assert_eq!((job.width(), job.height(), job.thickness(), job.spoil_board()), (1.0, 1.0, 0.1, 0.0));
        assert_eq!(job.offset(), [Job::WIDEST_MM, -Job::WIDEST_MM]);
        let job = job.with_size(600.0, 1e12, 18.0);
        assert_eq!((job.width(), job.height(), job.thickness()), (600.0, Job::WIDEST_MM, 18.0));
    }
}
