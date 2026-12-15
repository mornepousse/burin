//! Reading plotter and cutter files (.plt, .hpgl, .hgl): the pen's moves (PU, PD, PA, PR), circles
//! (CI), arcs (AA, AR) and rectangles (EA, ER, RA, RR), with the file's own units (IP, SC), each
//! line drawn with the pen down becoming a shape, on a layer by pen when there are several. Labels
//! and encoded lines are left out and counted; what isn't a command is passed over. Burin's own
//! reader.

use super::Layered;
use commands::Commands;
use plotter::Plotter;

mod commands;
mod plotter;
mod scaling;
mod types;

/// Plotter units in an inch: 40 in a millimetre.
const UNITS_PER_INCH: f64 = 1016.0;

/// Reads a plotter file's drawing. `per_inch` is the job's units in an inch (25.4 for
/// millimetres).
pub fn read(bytes: &[u8], per_inch: f64) -> Result<Layered, String> {
    let mut plotter = Plotter::new();
    let mut known = 0;
    for command in Commands::new(bytes) {
        known += usize::from(plotter.run(&command));
    }
    if known == 0 {
        return Err(burin_base::i18n::tr("This file holds no plotter commands Burin knows.").into());
    }
    let (mut lines, left_out, said) = plotter.finish();
    for (_, path) in &mut lines {
        for p in &mut path.pts {
            *p = [p[0] * per_inch / UNITS_PER_INCH, p[1] * per_inch / UNITS_PER_INCH];
        }
    }
    let drawing = Layered::new(lines, |pen| tf!("Pen {}", pen));
    Ok(Layered { left_out, said, ..drawing })
}

#[cfg(test)]
mod tests;
