//! The choices of the Two Rail Sweep form.

#[derive(Clone, Debug, PartialEq)]
pub struct SweepForm {
    pub rails: Vec<u64>,
    pub sections: Vec<u64>,
    pub scale_with_width: bool,
    pub fill_centre: bool,
    pub between_spans: bool,
    pub exact_height: bool,
    pub height: f64,
}

impl Default for SweepForm {
    fn default() -> Self {
        SweepForm {
            rails: Vec::new(),
            sections: Vec::new(),
            scale_with_width: true,
            fill_centre: false,
            between_spans: true,
            exact_height: false,
            height: 1.0,
        }
    }
}
