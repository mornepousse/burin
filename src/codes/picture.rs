//! A code drawn as a picture.

use super::CodeShapes;

/// Dots, dark where the code is cut.
pub struct Picture {
    pub(super) wide: usize,
    pub(super) tall: usize,
    pub(super) dark: Vec<bool>,
    /// How many dots to the unit.
    pub(super) scale: f64,
}

impl Picture {
    /// What the outlines enclose is dark, `scale` dots to the unit.
    pub fn of_outlines(shapes: &CodeShapes, scale: f64) -> Picture {
        let mut p = Picture::blank(shapes, scale);
        for row in 0..p.tall {
            let y = p.place(0, row)[1];
            let mut crossings: Vec<f64> = shapes
                .paths
                .iter()
                .flat_map(|path| path.segments())
                .filter(|(a, b)| (a[1] > y) != (b[1] > y))
                .map(|(a, b)| a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                .collect();
            crossings.sort_by(f64::total_cmp);
            let mut passed = 0;
            for column in 0..p.wide {
                let x = p.place(column, row)[0];
                passed += crossings[passed..].iter().take_while(|c| **c < x).count();
                p.dark[row * p.wide + column] = passed % 2 == 1;
            }
        }
        p
    }

    pub fn wide(&self) -> usize {
        self.wide
    }

    pub fn tall(&self) -> usize {
        self.tall
    }

    pub fn is_dark(&self, column: usize, row: usize) -> bool {
        self.dark[row * self.wide + column]
    }

    /// The share of dark dots, 0 to 255, in squares of `side` dots, row by row from the top; and
    /// how many squares across and down.
    pub fn shades(&self, side: usize) -> ([usize; 2], Vec<u8>) {
        let size = [self.wide.div_ceil(side), self.tall.div_ceil(side)];
        let shade = |x: usize, y: usize| {
            let mut dark = 0;
            for row in y * side..((y + 1) * side).min(self.tall) {
                for column in x * side..((x + 1) * side).min(self.wide) {
                    dark += usize::from(self.is_dark(column, row));
                }
            }
            (dark * 255 / (side * side)) as u8
        };
        let shades = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y))).map(|(x, y)| shade(x, y)).collect();
        (size, shades)
    }

    pub(super) fn blank(shapes: &CodeShapes, scale: f64) -> Picture {
        let (wide, tall) = ((shapes.width * scale).round() as usize, (shapes.height * scale).round() as usize);
        Picture { wide, tall, dark: vec![false; wide * tall], scale }
    }

    /// Where a dot is on the job.
    pub(super) fn place(&self, column: usize, row: usize) -> [f64; 2] {
        [(column as f64 + 0.5) / self.scale, (self.tall as f64 - row as f64 - 0.5) / self.scale]
    }
}
