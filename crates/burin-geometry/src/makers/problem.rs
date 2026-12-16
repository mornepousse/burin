//! Why a model can't be made with the values chosen.

/// Why a model can't be made with the values chosen. Its texts are English, translated where shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MakerProblem {
    /// A slot, a hole or a pocket narrower than the cutter: what it is ("A slot"), and about how
    /// wide it is, in mm.
    NarrowerThanCutter { what: &'static str, width: f64 },
    /// The settings leave no room, said in a sentence ("Too many holes for the plate").
    NoRoom { what: &'static str },
}
