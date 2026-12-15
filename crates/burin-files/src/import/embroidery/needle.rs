//! The needle of an embroidery machine: where it is, and the runs of stitches it has sewn.

use burin_geometry::geom::P;

/// Where the needle is and what it has sewn, in tenths of a millimetre.
#[derive(Debug, Default)]
pub(super) struct Needle {
    at: P,
    /// Which thread is on, counted from 0.
    thread: usize,
    /// The run being sewn.
    run: Vec<P>,
    /// The runs sewn, each with its thread.
    runs: Vec<(usize, Vec<P>)>,
}

impl Needle {
    /// A stitch: the needle goes by `d` and goes through the cloth there.
    pub(super) fn stitch(&mut self, d: P) {
        if self.run.is_empty() {
            self.run.push(self.at);
        }
        self.at = [self.at[0] + d[0], self.at[1] + d[1]];
        if self.run.last() != Some(&self.at) {
            self.run.push(self.at);
        }
    }

    /// A jump: the needle goes by `d` without sewing, which ends the run.
    pub(super) fn jump(&mut self, d: P) {
        self.end_run();
        self.at = [self.at[0] + d[0], self.at[1] + d[1]];
    }

    /// The next thread is put on.
    pub(super) fn change_thread(&mut self) {
        self.end_run();
        self.thread += 1;
    }

    /// The runs sewn, each with its thread; a run that didn't go anywhere is left out.
    pub(super) fn finish(mut self) -> Vec<(usize, Vec<P>)> {
        self.end_run();
        self.runs
    }

    fn end_run(&mut self) {
        let run = std::mem::take(&mut self.run);
        if run.len() > 1 {
            self.runs.push((self.thread, run));
        }
    }
}
