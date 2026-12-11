//! `NewJob`: the sizes a new job starts with, remembered from the last one.

use super::*;
use crate::project::{Datum, Job, Toolpath, Units};
use serde::{Deserialize, Serialize};

/// How many of the 3D detail choices, from the first, a new job remembers for the next one; the
/// highest isn't kept (saved when the index is below 3).
const NEW_JOB_REMEMBERED_RESOLUTIONS: usize = 3;

/// What a new job starts from: the material of the last new job confirmed: the units, the Z and
/// X/Y zeros, the size, the job type and its flip. The 3D detail comes along only when it isn't
/// the highest (it is saved below 3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::ui) struct NewJob {
    pub units: Units,
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub z_on_bed: bool,
    pub datum: Datum,
    pub two_sided: bool,
    pub flip_around_y: bool,
    pub resolution: Option<usize>,
}

impl NewJob {
    pub(in crate::ui) fn of(job: &Job) -> NewJob {
        NewJob {
            units: job.units,
            width: job.width,
            height: job.height,
            thickness: job.thickness,
            z_on_bed: job.z_on_bed,
            datum: job.datum,
            two_sided: job.two_sided,
            flip_around_y: job.flip_around_y,
            resolution: (job.resolution < NEW_JOB_REMEMBERED_RESOLUTIONS).then_some(job.resolution),
        }
    }

    /// Puts these on a job, keeping what isn't saved (its zero offset, colours and the rest).
    pub(in crate::ui) fn apply(&self, job: &mut Job) {
        job.units = self.units;
        if self.width > 0.0 && self.height > 0.0 && self.thickness > 0.0 {
            (job.width, job.height, job.thickness) = (self.width, self.height, self.thickness);
        }
        job.z_on_bed = self.z_on_bed;
        job.datum = self.datum;
        job.two_sided = self.two_sided;
        job.flip_around_y = self.flip_around_y;
        if let Some(r) = self.resolution.filter(|r| *r < NEW_JOB_REMEMBERED_RESOLUTIONS) {
            job.resolution = r;
        }
    }
}

impl App {
    /// The toolpath at this place of the carve's queue.
    pub(in crate::ui) fn queued(&self, i: usize) -> Option<&Toolpath> {
        if self.model3d.carve.anim.staged.is_empty() {
            self.work.doc.toolpaths.get(i)
        } else {
            self.model3d.carve.anim.staged.get(i).map(|(_, t)| t)
        }
    }
}

pub(in crate::ui) fn saved_new_job() -> Option<NewJob> {
    crate::ui::settings::read_json("new-job.json")
}

pub(in crate::ui) fn remember_new_job(job: &Job) {
    crate::ui::settings::write_json("new-job.json", &NewJob::of(job));
}
