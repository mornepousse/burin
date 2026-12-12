//! The invented jobs, each with the toolpaths it shows; `jobs` lists them all.

use super::*;

mod first;
mod own;

use first::*;
use own::*;

pub(crate) const SMALL: JobSize = JobSize::new(120.0, 80.0, 12.0);

pub(crate) fn small_job(name: &'static str, ops: Vec<Op>) -> Job {
    Job {
        name,
        metric: true,
        size: SMALL,
        machine: MACHINE,
        origin: [0.0, 0.0],
        z_on_bed: false,
        corner_share: None,
        model: None,
        ops,
        given: Vec::new(),
        writers: &WRITERS,
    }
}

/// A small job written one way only.
pub(crate) fn own_job(name: &'static str, ops: Vec<Op>) -> Job {
    Job { writers: OWN_ONLY, ..small_job(name, ops) }
}

pub(crate) fn jobs() -> Vec<Job> {
    vec![
        profiles(),
        pockets(),
        holes(),
        carving(),
        strokes(),
        relief(),
        inches(),
        pictures(),
        merged(),
        kept_arcs(),
        entries(),
        clearing(),
        flats(),
        surfaces(),
        orders(),
        lines(),
        parts(),
    ]
}
