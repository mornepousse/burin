//! The machine file read back and compared with the toolpath it was written from.

use crate::cam::toolpath;
use crate::project::toolpaths::{strays, Finding, Level};
use crate::project::{Doc, Toolpath, Units};
use crate::ui::app::*;

/// How far the machine file may stray from the toolpath it was written from, in millimetres: its
/// arcs follow the curves the toolpath draws as small sides, so a little more than the arc tolerance.
/// LinuxCNC refuses arcs whose ends don't agree.
const FILE_STRAY_MM: f64 = 0.2;

impl MachineFiles {
    /// Reads the toolpath's machine file back as the machine would, and checks that it goes where the
    /// toolpath does and cuts all of it. Says nothing for a file Burin can't read back.
    pub(super) fn file_follows(&self, doc: &Doc, tp: &Toolpath) -> Option<Finding> {
        if self.resume.from.is_some() {
            return None;
        }
        let (text, written_from) = self.gcode_and_moves(doc, &[tp], &tp.op.name)?;
        let read = crate::cam::gcodein::read(&text);
        if !read.moves.iter().any(|m| !m.rapid) {
            return None;
        }
        let (origin, z_shift, k) = self.posts.output_space(doc);
        let in_file = |moves: &[toolpath::Move]| -> Vec<toolpath::Move> {
            moves
                .iter()
                .map(|m| toolpath::Move { p: [(m.p[0] - origin[0]) * k, (m.p[1] - origin[1]) * k, (m.p[2] + z_shift) * k], ..*m })
                .collect()
        };
        let cuts = in_file(tp.moves());
        // The file's own trips to the machine's home and its clearance height are fast moves too.
        let machine = doc.machine_on_job();
        let own = [machine.home(), [0.0, 0.0, machine.safe_z()]].map(|p| toolpath::Move { p, rapid: true, join: false });
        let lowest_fast = cuts
            .iter()
            .chain(&in_file(&written_from))
            .chain(&in_file(&own))
            .filter(|m| m.rapid)
            .map(|m| m.p[2])
            .fold(f64::INFINITY, f64::min);
        let expected = Expected { cuts, lowest_fast };
        let mm = if doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
        let limit = FILE_STRAY_MM * mm * k;
        let (count, at) = file_strays(&read, &expected, limit);
        if count == 0 {
            return None;
        }
        let unit = if k * mm > 0.5 { Units::Mm } else { Units::Inches }.word();
        Some(Finding {
            level: Level::Danger,
            toolpath: tp.op.name.clone(),
            text: tn!(
                count,
                "Read back, its machine file strays more than {} {unit} from the toolpath at {} point, near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
                "Read back, its machine file strays more than {} {unit} from the toolpath at {} points, the first near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
                toolpath::trim(limit),
                count,
                toolpath::trim(at[0]),
                toolpath::trim(at[1]),
                toolpath::trim(at[2])
            ),
        })
    }
}

/// What the machine file should follow: the toolpath as it is, and how low its fast moves go, the
/// ways in and out the file is written with counted. The trips to and from the machine's home a
/// machine file adds of its own are not among the toolpath's moves, but they stay above that.
pub(super) struct Expected {
    pub cuts: Vec<toolpath::Move>,
    pub lowest_fast: f64,
}

/// How many points of the file read back stray from the toolpath, and the first of them: every
/// place the file cuts that the toolpath doesn't, every fast move that goes lower than the
/// toolpath's own ever do (a fast move slipped in can plunge into the work), then every place the
/// toolpath cuts that the file misses.
/// A fast move ahead of any height the file gives is at a height not known, and isn't judged.
pub(super) fn file_strays(file: &crate::cam::gcodein::Read, expected: &Expected, limit: f64) -> (usize, [f64; 3]) {
    let read = file.moves.as_slice();
    let cut_points = |moves: &[toolpath::Move]| moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect::<Vec<_>>();
    let (wrong, first) = strays(&cut_points(read), &expected.cuts, limit);
    let too_low: Vec<[f64; 3]> =
        read.iter().skip(file.height_known_from).filter(|m| m.rapid && m.p[2] < expected.lowest_fast - limit).map(|m| m.p).collect();
    let (missed, missed_at) = strays(&cut_points(&expected.cuts), read, limit);
    (wrong + too_low.len() + missed, first.or(too_low.first().copied()).or(missed_at).unwrap_or_default())
}
