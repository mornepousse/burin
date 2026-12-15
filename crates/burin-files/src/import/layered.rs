//! Lines read from a file that draws with several pens, threads or cut layers: each line, and the
//! layer it goes on when there are several.

use super::{ImportedText, LeftOuts};
use burin_geometry::geom::Path;

/// What a plotter, embroidery or laser cutter's file gave, in the job's units.
#[derive(Debug, Default)]
pub struct Layered {
    pub paths: Vec<Path>,
    /// The layer of each path, by name; empty when the file draws with one pen or thread only.
    pub layers: Vec<String>,
    /// Texts, each with the layer it is on when there are several.
    pub texts: Vec<ImportedText>,
    pub left_out: LeftOuts,
    /// What else there is to say of the file.
    pub said: Vec<String>,
}

impl Layered {
    /// The lines, each with the number of its pen or thread, which `name` turns into a layer's name
    /// when there are several.
    pub(super) fn new(lines: Vec<(usize, Path)>, name: impl Fn(usize) -> String) -> Layered {
        let several = lines.windows(2).any(|w| w[0].0 != w[1].0);
        let layers = if several { lines.iter().map(|l| name(l.0)).collect() } else { Vec::new() };
        let paths = lines.into_iter().map(|l| l.1).collect();
        Layered { paths, layers, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_named_only_when_there_are_several() {
        let line = || Path::open(vec![[0.0, 0.0], [1.0, 0.0]]);
        assert!(Layered::new(vec![(2, line()), (2, line())], |n| n.to_string()).layers.is_empty());
        assert_eq!(Layered::new(vec![(2, line()), (3, line())], |n| n.to_string()).layers, ["2", "3"]);
    }
}
