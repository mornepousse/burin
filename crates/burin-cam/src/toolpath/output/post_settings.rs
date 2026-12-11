//! The settings of the built-in G-code writer.

pub struct PostSettings {
    pub inches: bool,
    /// The job is in millimetres (else in inches): the unit its moves are in, and the one every
    /// tool's numbers are put in before anything is written.
    pub job_metric: bool,
    /// Where the machine's origin sits, in job coordinates.
    pub origin: [f64; 2],
    /// Added to Z: the thickness when zero is on the machine bed.
    pub z_shift: f64,
    /// Multiplies every length, when the output unit differs from the job's.
    pub scale: f64,
    /// When set, curves are written as true arcs, following them within this distance.
    pub arcs: Option<f64>,
    /// When set, written as `G64 P` at the top: how far LinuxCNC may round a corner to keep its
    /// speed. Without it, LinuxCNC rounds as far as it likes (its G-code reference, G64).
    pub blend: Option<f64>,
    /// The home position, in job coordinates: where the tool goes before each tool change.
    pub home: [f64; 3],
    /// Seconds the spindle is given to reach its speed each time it starts, before the tool moves
    /// off; 0 for no wait.
    pub spin_up: f64,
}
