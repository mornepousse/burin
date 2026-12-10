//! The material a job is cut from. Its fields are private to this file, so that the rest of the
//! core and the program can only build one through `JobSize::new` and read it through the
//! getters: nothing changes a size behind the back of the code that was given it.

/// The material: how wide, how tall, how thick.
pub struct JobSize {
    width: f64,
    height: f64,
    thickness: f64,
}

impl JobSize {
    pub const fn new(width: f64, height: f64, thickness: f64) -> JobSize {
        JobSize { width, height, thickness }
    }

    /// The same material with another thickness.
    pub const fn with_thickness(&self, thickness: f64) -> JobSize {
        JobSize { width: self.width, height: self.height, thickness }
    }

    pub const fn width(&self) -> f64 {
        self.width
    }

    pub const fn height(&self) -> f64 {
        self.height
    }

    /// How thick the material is: no V-carve goes deeper.
    pub const fn thickness(&self) -> f64 {
        self.thickness
    }
}
