//! The facts about a job that a PlanetCNC file states or needs.

pub struct PlanetJob<'a> {
    pub name: &'a str,
    pub created: String,
    /// Width, height and thickness of the material, in millimetres.
    pub material: [f64; 3],
    /// Where the machine's origin sits, in job coordinates.
    pub origin: [f64; 2],
    /// Added to Z: the thickness when zero is on the machine bed.
    pub z_shift: f64,
    /// Job units to millimetres.
    pub scale: f64,
    /// The job is in millimetres (else in inches): the unit its moves are in, and the one every
    /// tool's numbers are put in before anything is written.
    pub job_metric: bool,
    /// When set, curves are written as true arcs, following them within this distance.
    pub arcs: Option<f64>,
}
