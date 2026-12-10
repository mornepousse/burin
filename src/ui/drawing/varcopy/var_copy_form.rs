//! The values of the open Copy with Variables window.

#[derive(Clone, Debug)]
pub(crate) struct VarCopyForm {
    /// The grid, as Copies in a grid lays it out: the shapes copied in its first place. With data,
    /// as many rows as its lines need.
    pub rows: usize,
    pub cols: usize,
    /// The spacing, across and up: the gap between copies, or (`use_offset`) from one to the next.
    pub dx: f64,
    pub dy: f64,
    pub use_offset: bool,
    /// Columns go to the left, rows downwards, when asked.
    pub copy_left: bool,
    pub copy_down: bool,
    /// Each row or column shifted by this much.
    pub shift: [f64; 2],
    /// The shapes copied and their copies made one group.
    pub group: bool,
    /// Added to each number variable at each copy, by name.
    pub steps: Vec<(String, f64)>,
    /// Lines of data, one per copy.
    pub data: String,
    /// The first line of the data holds the column names.
    pub titles: bool,
    pub problem: Option<String>,
}
