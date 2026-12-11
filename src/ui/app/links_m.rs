//! What other folders still call on `App` about cutting, each in one line: taken away once they call
//! the object itself.

use super::App;

impl App {
    pub(in crate::ui) fn moves_round_zones<'a>(
        &self,
        moves: &'a [crate::cam::toolpath::Move],
        tool_dia: f64,
    ) -> std::borrow::Cow<'a, [crate::cam::toolpath::Move]> {
        self.work.doc.moves_round_zones(moves, tool_dia)
    }

    pub(in crate::ui) fn usual_rapid(&self) -> f64 {
        self.work.doc.job.usual_rapid()
    }
}
