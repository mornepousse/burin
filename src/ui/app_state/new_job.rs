//! `NewJob`: the sizes a new job starts with, remembered from the last one.

use crate::project::{Datum, Doc, Job, Units};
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
            width: job.width(),
            height: job.height(),
            thickness: job.thickness(),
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
            job.set_width(self.width);
            job.set_height(self.height);
            job.set_thickness(self.thickness);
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

pub(in crate::ui) fn saved_new_job() -> Option<NewJob> {
    crate::ui::settings::read_json("new-job.json")
}

pub(in crate::ui) fn remember_new_job(job: &Job) {
    crate::ui::settings::write_json("new-job.json", &NewJob::of(job));
}

/// The heights fast moves travel at, slow down from, and start and end at, as last set: a new job
/// starts with them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Heights {
    units: Units,
    travel: f64,
    slow: f64,
    home_z: f64,
}

/// Keeps this job's heights for the next new job.
pub(in crate::ui) fn remember_heights(doc: &Doc) {
    let m = &doc.machine;
    let kept = Heights { units: doc.job.units, travel: m.safe_z(), slow: m.plunge_gap(), home_z: m.home()[2] };
    crate::ui::settings::write_json("heights.json", &kept);
}

/// A new job's heights: the last ones set, in its unit.
pub(in crate::ui) fn use_remembered_heights(doc: &mut Doc) {
    let Some(h) = crate::ui::settings::read_json::<Heights>("heights.json") else { return };
    let k = match (h.units, doc.job.units) {
        (a, b) if a == b => 1.0,
        (Units::Inches, _) => 25.4,
        _ => 1.0 / 25.4,
    };
    let m = doc.machine;
    let home = m.home();
    doc.machine = m.with_safe_z(h.travel * k).with_plunge_gap(h.slow * k).with_home([home[0], home[1], h.home_z * k]);
}
