//! What can be done to a 3D shape beyond its profile: other curves across it, inner outlines as
//! its tops, a limit to its height, a fade to one side, a tilted base.

use crate::geometry::geom::{self, Path, P};
use crate::model3d::relief::{Component, Grid};
use serde::{Deserialize, Serialize};

/// A curve across the shape, from its outline to its middle, in place of its profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Curve {
    /// Hollow: gentle at the outline, steep near the middle.
    Concave,
    /// Level at the outline and at the middle, like an S.
    Smooth,
    /// Drawn: heights, as shares of the shape's, at shares of the way to its middle, in order.
    Own(Vec<P>),
}

impl Curve {
    /// The share of the height reached at a share of the way from the outline to the middle.
    pub fn share(&self, t: f32) -> f32 {
        match self {
            Curve::Concave => 1.0 - (1.0 - t * t).max(0.0).sqrt(),
            Curve::Smooth => t * t * (3.0 - 2.0 * t),
            Curve::Own(pts) => {
                let t = t as f64;
                let k = pts.partition_point(|p| p[0] < t);
                let y = match (k.checked_sub(1).and_then(|k| pts.get(k)), pts.get(k)) {
                    (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (t - a[0]) / (b[0] - a[0]).max(geom::NIL),
                    (Some(a), None) => a[1],
                    (None, Some(b)) => b[1],
                    (None, None) => 1.0,
                };
                y as f32
            }
        }
    }

    /// The curve a drawn line makes: across it from the outline on the left to the middle on the
    /// right, up to its highest point. None when it has no width or no height.
    pub fn drawn(line: &Path) -> Option<Curve> {
        let (lo, hi) = geom::bbox([line])?;
        let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
        if line.closed || w < geom::NEAR || h < geom::NEAR {
            return None;
        }
        let mut pts: Vec<P> = line.pts.iter().map(|p| [(p[0] - lo[0]) / w, (p[1] - lo[1]) / h]).collect();
        if line.pts[0][0] > line.pts[line.pts.len() - 1][0] {
            pts.reverse();
        }
        // It only goes forward: where it would come back, what it does there is left out.
        let mut kept: Vec<P> = Vec::with_capacity(pts.len());
        for p in pts {
            if kept.last().is_none_or(|l| p[0] >= l[0]) {
                kept.push(p);
            }
        }
        (kept.len() > 1).then_some(Curve::Own(kept))
    }
}

/// Lower toward one side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fade {
    /// The way it goes, in degrees from the X axis.
    pub dir: f64,
    /// The share of the height left at the far side.
    pub left: f64,
}

/// A base that rises toward one side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tilt {
    /// The way it rises, in degrees from the X axis.
    pub dir: f64,
    /// How steeply, in degrees.
    pub angle: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shaping {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curve: Option<Curve>,
    /// Outlines inside another are its tops, at full height, rather than holes in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub to_inner: bool,
    /// The shape goes no higher than this over its base: it's cut off level there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade: Option<Fade>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt: Option<Tilt>,
}

impl Shaping {
    /// None when it changes nothing.
    pub fn boxed(self) -> Option<Box<Shaping>> {
        (self != Shaping::default()).then(|| Box::new(self))
    }

    /// Fades and tilts heights already worked out.
    pub(super) fn lean(&self, c: &Component, grid: &mut Grid) {
        let Some((lo, hi)) = extent(c) else { return };
        let span = |dir: f64| {
            let d = [dir.to_radians().cos(), dir.to_radians().sin()];
            let along = [[lo[0], lo[1]], [hi[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]]].map(|p| p[0] * d[0] + p[1] * d[1]);
            (d, along.iter().copied().fold(f64::MAX, f64::min), along.iter().copied().fold(f64::MIN, f64::max))
        };
        let fade = self.fade.map(|f| (span(f.dir), f.left));
        let tilt = self.tilt.map(|t| (span(t.dir), t.angle.to_radians().tan()));
        for iy in 0..grid.ny {
            for ix in 0..grid.nx {
                let h = &mut grid.data[iy * grid.nx + ix];
                if *h == 0.0 {
                    continue;
                }
                let p = [ix as f64 * grid.cell, iy as f64 * grid.cell];
                if let Some(((d, from, to), left)) = fade {
                    let u = ((p[0] * d[0] + p[1] * d[1] - from) / (to - from).max(geom::NIL)).clamp(0.0, 1.0);
                    *h *= (1.0 + (left - 1.0) * u) as f32;
                }
                if let Some(((d, from, _), slope)) = tilt {
                    *h += ((p[0] * d[0] + p[1] * d[1] - from).max(0.0) * slope) as f32;
                }
            }
        }
    }
}

/// The box a component takes on the job.
pub fn extent(c: &Component) -> Option<(P, P)> {
    if let Some(b) = geom::bbox(&c.paths) {
        return Some(b);
    }
    let m = c.surface.as_ref()?;
    Some((m.at, [m.at[0] + m.width, m.at[1] + m.width * m.h as f64 / m.w.max(1) as f64]))
}

/// The closed outlines of a shape: the ones around it, and those inside another.
pub(super) fn outer_and_inner(paths: &[Path]) -> (Vec<Path>, Vec<Path>) {
    let closed: Vec<&Path> = paths.iter().filter(|p| p.closed && !p.pts.is_empty()).collect();
    let (mut outer, mut inner) = (Vec::new(), Vec::new());
    for (k, p) in closed.iter().enumerate() {
        let within = closed.iter().enumerate().any(|(j, q)| j != k && geom::inside_even_odd([*q], p.pts[0]));
        if within { &mut inner } else { &mut outer }.push((*p).clone());
    }
    (outer, inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::geom::rect;
    use crate::model3d::relief::{component_height, Profile};

    fn block(shaping: Shaping) -> Component {
        Component {
            paths: vec![Path::closed(rect([5.0, 5.0], 8.0, 8.0, 0.0))],
            profile: Profile::Flat,
            height: 1.0,
            shaping: shaping.boxed(),
            ..Default::default()
        }
    }

    fn at(c: &Component, x: f64, y: f64) -> f32 {
        component_height(c, 10.0, 10.0, 40_000).sample(x, y)
    }

    #[test]
    fn the_curves_start_at_the_outline_and_end_at_the_top() {
        let own = Curve::drawn(&Path::open(vec![[4.0, 1.0], [5.0, 3.0], [8.0, 2.0]])).unwrap();
        for (curve, middle) in [(Curve::Concave, 0.134), (Curve::Smooth, 0.5)] {
            assert!(curve.share(0.0).abs() < 1e-6 && (curve.share(1.0) - 1.0).abs() < 1e-6);
            assert!((curve.share(0.5) - middle).abs() < 0.01, "{curve:?}");
        }
        assert!((own.share(0.25) - 1.0).abs() < 1e-6 && (own.share(1.0) - 0.5).abs() < 1e-6);
        assert!(Curve::drawn(&Path::open(vec![[0.0, 1.0], [5.0, 1.0]])).is_none(), "no height");
        // Drawn from the right to the left, it's the same.
        assert_eq!(Curve::drawn(&Path::open(vec![[8.0, 2.0], [5.0, 3.0], [4.0, 1.0]])), Some(own));
    }

    #[test]
    fn a_shape_fades_tilts_and_stops_at_its_limit() {
        let fade = block(Shaping { fade: Some(Fade { dir: 0.0, left: 0.0 }), ..Default::default() });
        assert!((at(&fade, 2.0, 5.0) - 0.875).abs() < 0.02 && (at(&fade, 8.0, 5.0) - 0.125).abs() < 0.02);
        let tilt = block(Shaping { tilt: Some(Tilt { dir: 90.0, angle: 45.0 }), ..Default::default() });
        assert!((at(&tilt, 5.0, 2.0) - 2.0).abs() < 0.02 && (at(&tilt, 5.0, 8.0) - 8.0).abs() < 0.02);
        assert_eq!(at(&tilt, 0.5, 5.0), 0.0, "nothing outside it");
        let mut dome = block(Shaping { limit: Some(0.5), ..Default::default() });
        dome.profile = Profile::Round;
        assert!((at(&dome, 5.0, 5.0) - 0.5).abs() < 1e-5);
    }

    #[test]
    fn an_inner_outline_is_the_top_of_the_shape() {
        let mut c = block(Shaping { to_inner: true, ..Default::default() });
        c.paths.push(Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0)));
        c.profile = Profile::Angular;
        assert!((at(&c, 5.0, 5.0) - 1.0).abs() < 1e-5, "the top");
        assert!((at(&c, 2.0, 5.0) - 0.5).abs() < 0.05, "half way up: {}", at(&c, 2.0, 5.0));
        c.shaping = None;
        assert_eq!(at(&c, 5.0, 5.0), 0.0, "a hole otherwise");
    }
}
