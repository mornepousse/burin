//! A code drawn as a picture, from its outlines or from the moves that cut it.

use super::super::*;
use crate::cam::toolpath::Move;
use crate::geom::dist2_seg;

/// How many dots a square of the code is drawn with.
const DOTS: f64 = 8.0;

pub(super) struct Picture {
    pub(super) wide: usize,
    pub(super) tall: usize,
    dark: Vec<bool>,
    /// How many dots to the unit.
    scale: f64,
}

impl Picture {
    /// What the outlines enclose is dark.
    pub(super) fn of_outlines(shapes: &CodeShapes) -> Picture {
        let mut p = Picture::blank(shapes);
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
            for column in 0..p.wide {
                let x = p.place(column, row)[0];
                p.dark[row * p.wide + column] = crossings.iter().filter(|c| **c < x).count() % 2 == 1;
            }
        }
        p
    }

    /// What a tool clears is dark: `radius` of it at each depth.
    pub(super) fn of_cuts(shapes: &CodeShapes, moves: &[Move], radius: impl Fn(f64) -> f64) -> Picture {
        let mut p = Picture::blank(shapes);
        for pair in moves.windows(2).filter(|m| !m[1].rapid && m[1].p[2] < 0.0) {
            let (from, to) = (pair[0].p, pair[1].p);
            let steps = ((to[0] - from[0]).hypot(to[1] - from[1]) * p.scale).ceil().max(1.0);
            for k in 0..=steps as usize {
                let at = [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * k as f64 / steps);
                p.disc([at[0], at[1]], radius(-at[2]));
            }
        }
        p
    }

    /// Light for dark.
    pub(super) fn inverted(mut self) -> Picture {
        self.dark.iter_mut().for_each(|d| *d = !*d);
        self
    }

    pub(super) fn is_dark(&self, column: usize, row: usize) -> bool {
        self.dark[row * self.wide + column]
    }

    /// The share of the dots that differ from another picture's.
    pub(super) fn differs(&self, other: &Picture) -> f64 {
        self.dark.iter().zip(&other.dark).filter(|(a, b)| a != b).count() as f64 / self.dark.len() as f64
    }

    /// What a QR reader reads in it.
    pub(super) fn read_qr(&self) -> Option<String> {
        let shade = |x: usize, y: usize| if self.is_dark(x, y) { 0 } else { 255 };
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(self.wide, self.tall, shade);
        let found = image.detect_grids();
        found.first()?.decode().ok().map(|(_, text)| text)
    }

    /// Dark or light in the middle of each square of the code, row by row from the top.
    pub(super) fn squares(&self, module: f64) -> Vec<Vec<bool>> {
        let step = module * self.scale;
        let middles = |dots: usize| (0..(dots as f64 / step).round() as usize).map(move |k| ((k as f64 + 0.5) * step) as usize);
        middles(self.tall).map(|y| middles(self.wide).map(|x| self.is_dark(x, y)).collect()).collect()
    }

    fn blank(shapes: &CodeShapes) -> Picture {
        let scale = DOTS / shapes.module;
        let (wide, tall) = ((shapes.width * scale).round() as usize, (shapes.height * scale).round() as usize);
        Picture { wide, tall, dark: vec![false; wide * tall], scale }
    }

    /// Where a dot is on the job.
    fn place(&self, column: usize, row: usize) -> [f64; 2] {
        [(column as f64 + 0.5) / self.scale, (self.tall as f64 - row as f64 - 0.5) / self.scale]
    }

    fn disc(&mut self, c: [f64; 2], radius: f64) {
        let span = |middle: f64, most: usize| {
            let (lo, hi) = ((middle - radius) * self.scale, (middle + radius) * self.scale);
            (lo.floor().max(0.0) as usize)..(hi.ceil().max(0.0) as usize).min(most)
        };
        let height = self.tall as f64 / self.scale;
        for row in span(height - c[1], self.tall) {
            for column in span(c[0], self.wide) {
                if dist2_seg(self.place(column, row), c, c) <= radius * radius {
                    self.dark[row * self.wide + column] = true;
                }
            }
        }
    }
}
