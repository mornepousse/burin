//! File > Import > Import Toolpaths from Other Programs: a machine file read by gcodein.rs added
//! to the job as a toolpath of its own.

use crate::cam::gcodein::read;
use crate::cam::toolpath::{self, Move, OpKind};
use crate::i18n::tr;
use crate::project::{Toolpath, Units};
use crate::ui::app::*;
use std::sync::Arc;

impl Machining {
    pub(crate) fn import_toolpath_dialog(&mut self, work: &mut Work, layout: &mut WindowLayout) {
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(tr("Machine file"), &["nc", "gcode", "ngc", "tap", "txt", "cnc"]).pick_file()
        else {
            return;
        };
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string());
        match crate::platform::read(&path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes).to_string();
                if let Err(why) = self.import_toolpath(work, layout, &name, &text) {
                    work.notices.message = Some(why);
                }
            }
            Err(e) => work.notices.message = Some(tf!("Could not open {}: {e}", path.display())),
        }
    }

    /// Adds the file's moves as a toolpath of their own, in the job's unit, from the job's zero.
    pub(crate) fn import_toolpath(&mut self, work: &mut Work, layout: &mut WindowLayout, name: &str, text: &str) -> Result<(), String> {
        let read = read(text);
        if !read.moves.iter().any(|m| !m.rapid) {
            return Err(tr("There are no cutting moves in this file.").into());
        }
        let job_metric = work.doc.job.units == Units::Mm;
        let k = match (read.metric.unwrap_or(job_metric), job_metric) {
            (true, false) => 1.0 / 25.4,
            (false, true) => 25.4,
            _ => 1.0,
        };
        // The file counts from the machine's zero; the job from its own corner.
        let zero = work.doc.job.origin();
        let z_shift = if work.doc.job.z_on_bed { -work.doc.job.thickness } else { 0.0 };
        let machine = work.doc.machine_on_job();
        let mut moves = vec![Move { p: machine.home(), rapid: true, join: false }];
        moves.extend(read.moves.iter().map(|m| Move {
            p: [m.p[0] * k + zero[0], m.p[1] * k + zero[1], m.p[2] * k + z_shift],
            rapid: m.rapid,
            join: m.join,
        }));
        moves.push(Move { p: machine.home(), rapid: true, join: false });
        let tool = work.doc.tools.first().cloned().unwrap_or_else(|| toolpath::default_tools().remove(0)).in_units(job_metric);
        let mut op = toolpath::blank_op(OpKind::Profile, name.to_string(), tool, toolpath::deepest_move(&moves), Vec::new());
        op.imported = true;
        let moves = Arc::new(moves);
        work.checkpoint();
        let color = work.doc.toolpaths.next_colour();
        work.doc.toolpaths.push(Toolpath {
            group: None,
            op,
            visible: true,
            color,
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: work.doc.active_face,
            sheet: work.doc.active_sheet,
        });
        work.selection.toolpath = Some(work.doc.toolpaths.len() - 1);
        layout.screen = Screen::Work;
        self.right_open = true;
        self.right = RightMode::Preview;
        work.notices.status = if read.skipped.is_empty() {
            tf!("{} imported. Check its tool: Burin can't read that from the file.", name)
        } else {
            tn!(
                read.skipped.len(),
                "{} imported, but {} line with commands Burin doesn't follow was left out. Check its tool too.",
                "{} imported, but {} lines with commands Burin doesn't follow were left out. Check its tool too.",
                name,
                read.skipped.len()
            )
        };
        Ok(())
    }
}
