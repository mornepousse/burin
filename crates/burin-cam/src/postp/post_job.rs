//! The facts about a job that a post processor file can ask for.

/// Facts about the job a post processor file can ask for.
pub struct PostJob<'a> {
    /// Where the machine's origin sits, in job coordinates.
    pub origin: [f64; 2],
    /// Added to Z: the thickness when zero is on the machine bed.
    pub z_shift: f64,
    /// Multiplies every length, when the file's unit differs from the job's.
    pub scale: f64,
    /// The file is written in millimetres (else in inches): the file's own unit, or the job's.
    pub metric: bool,
    /// The job is in millimetres (else in inches): the unit its moves are in, and the one every
    /// tool's numbers are put in before anything is written.
    pub job_metric: bool,
    /// LinuxCNC's corner tolerance, in the file's unit, when asked for: Burin's own `[G64]` field.
    pub blend: Option<f64>,
    pub size: [f64; 3],
    pub home: [f64; 3],
    pub safe_z: f64,
    pub file_name: &'a str,
    /// The job's notes.
    pub notes: &'a str,
    pub date: String,
    pub time: String,
}
