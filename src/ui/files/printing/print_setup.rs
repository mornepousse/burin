//! How a drawing is put on paper: the sheet, its direction, and whether it is shrunk to fit.

use super::paper::Paper;
use super::MARGIN_PT;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PrintSetup {
    pub paper: Paper,
    pub landscape: bool,
    /// Shrunk to one page rather than at its real size over several.
    pub fit: bool,
}

impl PrintSetup {
    /// For a job of `size` points.
    pub(super) fn layout(&self, size: [f64; 2]) -> Layout {
        let Some([w, h]) = self.paper.size() else {
            return Layout { page: size, scale: 1.0, across: 1, up: 1 };
        };
        let page = if self.landscape { [h, w] } else { [w, h] };
        let room = [page[0] - 2.0 * MARGIN_PT, page[1] - 2.0 * MARGIN_PT];
        if self.fit {
            let scale = (room[0] / size[0].max(crate::geom::SAME)).min(room[1] / size[1].max(crate::geom::SAME)).min(1.0);
            return Layout { page, scale, across: 1, up: 1 };
        }
        // A whisker over a page is still one page: 0.1 mm.
        let count = |job: f64, room: f64| ((job - 0.28) / room).ceil().max(1.0) as usize;
        Layout { page, scale: 1.0, across: count(size[0], room[0]), up: count(size[1], room[1]) }
    }
}

impl Default for PrintSetup {
    fn default() -> Self {
        PrintSetup { paper: Paper::JobSize, landscape: false, fit: false }
    }
}

/// How the drawing goes on the paper: the page size, its scale, and how many pages across and up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Layout {
    pub(super) page: [f64; 2],
    pub(super) scale: f64,
    pub(super) across: usize,
    pub(super) up: usize,
}
