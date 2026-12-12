//! Printing a drawing: the paper, how the job is laid out on it (at its real size over several
//! pages, or shrunk to one), and the PDF of those pages. The window that sets it up is in the
//! interface.

pub use paper::Paper;
pub use pdf::pdf;
pub use print_setup::PrintSetup;

mod paper;
mod pdf;
mod print_setup;
#[cfg(test)]
mod tests;

/// Room left round each page, where printers often can't print: 10 mm, in points.
const MARGIN_PT: f64 = 10.0 * 72.0 / 25.4;
