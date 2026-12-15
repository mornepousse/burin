//! The lines of the built-in G-code writer's file, as they are written one after the other.

use super::*;

/// The file so far, and what its last lines told the machine: whether the last move was a fast
/// one (nothing when the next move must name its own kind again), the cutting rate, and where
/// the tool is.
pub(super) struct GcodeLines<'a> {
    pub(super) text: String,
    post: &'a PostSettings,
    was_rapid: Option<bool>,
    feed: f64,
    pub(super) prev: [f64; 3],
}

impl<'a> GcodeLines<'a> {
    /// The file with its first lines: who wrote it, its unit, and the corner tolerance when asked for.
    pub(super) fn new(post: &'a PostSettings) -> Self {
        let mut s = String::new();
        let _ = writeln!(s, "(Written by Burin)");
        let _ = writeln!(s, "{} G90 G17", if post.inches { "G20" } else { "G21" });
        if let Some(p) = post.blend {
            let _ = writeln!(s, "G64 P{p:.4}");
        }
        Self { text: s, post, was_rapid: None, feed: 0.0, prev: [0.0; 3] }
    }

    /// A point of the job as the file writes it: from the file's origin, in the file's unit.
    fn written(&self, p: [f64; 3]) -> (f64, f64, f64) {
        let (post, k) = (self.post, self.post.scale);
        ((p[0] - post.origin[0]) * k, (p[1] - post.origin[1]) * k, (p[2] + post.z_shift) * k)
    }

    /// Stops for the tool to be fitted, then starts the spindle. `at` is where the paths written
    /// so far have left the tool.
    pub(super) fn change_tool(&mut self, tool: &Tool, at: &mut Option<[f64; 3]>) {
        let post = self.post;
        let name = in_comment(&tool.name);
        let _ = writeln!(self.text, "(Tool: {name})");
        // A tool is changed at the home position, the known clear place the file also ends
        // at: not above the last cut, wherever the path before stopped.
        if at.is_some_and(|p| p != post.home) {
            let h = post.home;
            let (x, y, z) = self.written(h);
            let _ = writeln!(self.text, "G0 X{x:.4} Y{y:.4} Z{z:.4}");
            *at = Some(h);
        }
        let _ = writeln!(self.text, "M5\nM0 (Fit tool: {name})\nS{:.0} M3", tool.rpm);
        // The spindle is given time to reach its speed before the tool moves off and comes down.
        if post.spin_up > 0.0 {
            let _ = writeln!(self.text, "G4 P{:.2}", post.spin_up);
        }
    }

    /// The same cutter at another speed: no stop, the new speed and the time to reach it.
    pub(super) fn change_speed(&mut self, rpm: f64) {
        let _ = writeln!(self.text, "S{rpm:.0} M3");
        if self.post.spin_up > 0.0 {
            let _ = writeln!(self.text, "G4 P{:.2}", self.post.spin_up);
        }
    }

    /// A new toolpath starts: its first move names its kind and its rate, and `first` is where it starts.
    pub(super) fn start_path(&mut self, first: [f64; 3]) {
        self.was_rapid = None;
        self.feed = 0.0;
        self.prev = first;
    }

    /// Writes ` F` and the rate when it isn't the one already written.
    fn rate(&mut self, wanted: f64) {
        if (wanted - self.feed).abs() > burin_geometry::geom::SAME {
            let _ = write!(self.text, " F{wanted:.1}");
            self.feed = wanted;
        }
    }

    pub(super) fn arc(&mut self, end: [f64; 3], centre: [f64; 2], counter_clockwise: bool, tool: &Tool) {
        let k = self.post.scale;
        let (x, y, z) = self.written(end);
        let (ci, cj) = ((centre[0] - self.prev[0]) * k, (centre[1] - self.prev[1]) * k);
        let wanted = arc_rate(tool) * k;
        let _ = write!(self.text, "{} X{x:.4} Y{y:.4} Z{z:.4} I{ci:.4} J{cj:.4}", if counter_clockwise { "G3" } else { "G2" });
        self.rate(wanted);
        self.text.push('\n');
        // The next straight move must name its own kind again.
        self.was_rapid = None;
        self.prev = end;
    }

    /// A straight move, fast or cutting, and the pause after it where the toolpath has one:
    /// at the bottom of a plunge, when the next move is a fast one (`next_is_rapid`).
    pub(super) fn straight(&mut self, m: &Move, path: &PostPath, next_is_rapid: bool) {
        let (x, y, z) = self.written(m.p);
        if m.rapid {
            if self.was_rapid != Some(true) {
                self.text.push_str("G0 ");
            }
            let _ = writeln!(self.text, "X{x:.4} Y{y:.4} Z{z:.4}");
        } else {
            if self.was_rapid != Some(false) {
                self.text.push_str("G1 ");
            }
            let flat = (m.p[0] - self.prev[0]).hypot(m.p[1] - self.prev[1]);
            let wanted = move_rate(path.tool, self.prev, m.p, path.slow) * self.post.scale;
            let _ = write!(self.text, "X{x:.4} Y{y:.4} Z{z:.4}");
            self.rate(wanted);
            self.text.push('\n');
            if path.dwell > 0.0 && flat < burin_geometry::geom::SAME && next_is_rapid {
                let _ = writeln!(self.text, "G4 P{:.2}", path.dwell);
                self.was_rapid = None;
                self.prev = m.p;
                return;
            }
        }
        self.was_rapid = Some(m.rapid);
        self.prev = m.p;
    }
}
