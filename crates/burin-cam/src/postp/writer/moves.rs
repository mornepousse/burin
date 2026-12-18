//! The moves of a path, each written with the block the post processor's file has for it.

use super::types::{ArcFields, Wrote};
use super::Writer;
use crate::toolpath::Tool;

impl Writer<'_> {
    fn has(&self, block: &str) -> bool {
        self.def.blocks.contains_key(block)
    }

    fn rapid(&mut self, tool: &Tool) {
        let changed = self.wrote != Wrote::Rapid;
        if changed && matches!(self.wrote, Wrote::Header | Wrote::ToolChange) && self.has("INITIAL_RAPID_MOVE") {
            self.write_block(&["INITIAL_RAPID_MOVE"]);
        } else if changed && self.has("FIRST_RAPID_MOVE") {
            self.write_block(&["FIRST_RAPID_MOVE"]);
        } else if self.has("RAPID_MOVE") {
            self.write_block(&["RAPID_MOVE"]);
        } else {
            self.rate = tool.feed;
            self.feed();
            return;
        }
        self.wrote = Wrote::Rapid;
    }

    fn feed(&mut self) {
        if self.wrote != Wrote::Feed {
            self.write_block(&["FIRST_FEED_MOVE", "FEED_MOVE"]);
        } else {
            self.write_block(&["FEED_MOVE", "FIRST_FEED_MOVE"]);
        }
        self.wrote = Wrote::Feed;
    }

    fn plunge(&mut self) {
        if self.wrote != Wrote::Plunge && self.has("FIRST_PLUNGE_MOVE") {
            self.write_block(&["FIRST_PLUNGE_MOVE"]);
        } else if self.has("PLUNGE_MOVE") {
            self.write_block(&["PLUNGE_MOVE"]);
        } else {
            self.feed();
        }
        self.wrote = Wrote::Plunge;
    }

    fn retract(&mut self, tool: &Tool) {
        if self.has("RETRACT_MOVE") {
            self.write_block(&["RETRACT_MOVE"]);
        } else {
            self.rapid(tool);
        }
        self.wrote = Wrote::Retract;
    }

    /// Whether the machine is already where the tool now is, as far as the file's numbers tell.
    pub(super) fn is_there(&self) -> bool {
        ["X", "Y", "Z"].iter().all(|token| {
            let (Some(format), Some(value)) = (self.def.formats.get(*token), self.number(token)) else { return false };
            !format.always && self.last.get(*token) == Some(&format.write(value))
        })
    }

    /// Says so ahead of the move, where the file has a line for a new cutting rate.
    fn note_rate(&mut self) {
        if self.written_rate != Some(self.rate) && self.has("FEED_RATE_CHANGE") {
            self.write_block(&["FEED_RATE_CHANGE"]);
        }
        self.written_rate = Some(self.rate);
    }

    /// An arc from where the tool is to `end`, about `centre`.
    pub(super) fn arc_move(&mut self, tool: &Tool, end: [f64; 3], centre: [f64; 2], counter_clockwise: bool) {
        let before = self.at;
        let radius = (before[0] - centre[0]).hypot(before[1] - centre[1]);
        self.arc = Some(ArcFields { centre, from_start: [centre[0] - before[0], centre[1] - before[1]], radius });
        self.at = end;
        self.rate = crate::toolpath::arc_rate(tool);
        self.note_rate();
        let kind = if counter_clockwise { Wrote::CounterClockwise } else { Wrote::Clockwise };
        let names: [&str; 2] = match (counter_clockwise, self.wrote != kind) {
            (false, true) => ["FIRST_CW_ARC_MOVE", "CW_ARC_MOVE"],
            (false, false) => ["CW_ARC_MOVE", "FIRST_CW_ARC_MOVE"],
            (true, true) => ["FIRST_CCW_ARC_MOVE", "CCW_ARC_MOVE"],
            (true, false) => ["CCW_ARC_MOVE", "FIRST_CCW_ARC_MOVE"],
        };
        self.write_block(&names);
        self.arc = None;
        self.wrote = kind;
    }

    /// A fast move to where the tool now is, `flat` along and `rise` up from where it was: straight
    /// down at the plunge rate when the file asks for that, a retract straight up, or a fast move.
    pub(super) fn fast_move(&mut self, tool: &Tool, flat: f64, rise: f64) {
        if flat < burin_geometry::geom::SAME && rise < 0.0 && !self.def.rapid_plunge {
            self.rate = tool.plunge;
            self.note_rate();
            self.plunge();
        } else if flat < burin_geometry::geom::SAME && rise > 0.0 {
            self.retract(tool);
        } else {
            self.rapid(tool);
        }
    }

    /// A cutting move to where the tool now is, at the rate already set: a plunge straight down, a
    /// retract straight up (at the rate set, where the file has a line for that), or a cut.
    pub(super) fn cutting_move(&mut self, tool: &Tool, flat: f64, rise: f64) {
        self.note_rate();
        if flat < burin_geometry::geom::SAME && rise < 0.0 {
            self.plunge();
        } else if flat < burin_geometry::geom::SAME && rise > 0.0 {
            if self.has("FEED_RETRACT_MOVE") {
                self.write_block(&["FEED_RETRACT_MOVE"]);
                self.wrote = Wrote::Retract;
            } else {
                self.retract(tool);
            }
        } else {
            self.feed();
        }
    }
}
