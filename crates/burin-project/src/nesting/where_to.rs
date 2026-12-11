//! Where nesting lays the parts out.

/// The sheet nesting lays the parts out on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnSheet {
    /// The one showing.
    #[default]
    Shown,
    Number(usize),
    New,
}

/// Where nesting lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Where {
    pub sheet: OnSheet,
    /// Keeps clear of the shapes that are on the sheet already.
    pub around: bool,
    /// The 3D shapes a part holds, and what's drawn on the other face of it, go along with it.
    pub along: bool,
}

impl Default for Where {
    fn default() -> Self {
        Where { sheet: OnSheet::Shown, around: false, along: true }
    }
}
