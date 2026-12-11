//! The machine file read back and compared with the toolpath it was written from.

use crate::cam::toolpath;
use crate::project::toolpaths::{strays, Finding, Level};
use crate::project::{Toolpath, Units};
use crate::ui::app::*;

/// How far the machine file may stray from the toolpath it was written from, in millimetres: its
/// arcs follow the curves the toolpath draws as small sides, so a little more than the arc tolerance.
/// LinuxCNC refuses arcs whose ends don't agree.
const FILE_STRAY_MM: f64 = 0.2;

impl App {
    /// Reads the toolpath's machine file back as the machine would, and checks that it goes where the
    /// toolpath does and cuts all of it. Says nothing for a file Burin can't read back.
    pub(super) fn file_follows(&self, tp: &Toolpath) -> Option<Finding> {
        if self.machining.resume.from.is_some() {
            return None;
        }
        let text = self.machining.gcode_from(&self.work.doc, &[tp], &tp.op.name)?;
        let read = crate::cam::gcodein::read(&text);
        if !read.moves.iter().any(|m| !m.rapid) {
            return None;
        }
        let (origin, z_shift, k) = self.machining.posts.output_space(&self.work.doc);
        let expected: Vec<toolpath::Move> = tp
            .moves
            .iter()
            .map(|m| toolpath::Move { p: [(m.p[0] - origin[0]) * k, (m.p[1] - origin[1]) * k, (m.p[2] + z_shift) * k], ..*m })
            .collect();
        let mm = if self.work.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
        let limit = FILE_STRAY_MM * mm * k;
        let cuts = |moves: &[toolpath::Move]| moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect::<Vec<_>>();
        // Where the file cuts that the toolpath doesn't go, then what the toolpath cuts that the file misses.
        let (wrong, first) = strays(&cuts(&read.moves), &expected, limit);
        let (missed, missed_at) = strays(&cuts(&expected), &read.moves, limit);
        if wrong + missed == 0 {
            return None;
        }
        let at = first.or(missed_at).unwrap_or_default();
        let unit = if k * mm > 0.5 { "mm" } else { "in" };
        Some(Finding {
            level: Level::Danger,
            toolpath: tp.op.name.clone(),
            text: tn!(
                wrong + missed,
                "Read back, its machine file strays more than {} {unit} from the toolpath at {} point, near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
                "Read back, its machine file strays more than {} {unit} from the toolpath at {} points, the first near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
                toolpath::trim(limit),
                wrong + missed,
                toolpath::trim(at[0]),
                toolpath::trim(at[1]),
                toolpath::trim(at[2])
            ),
        })
    }
}
