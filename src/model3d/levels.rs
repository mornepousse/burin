//! Levels of the 3D model: each puts together its own components first, and only then goes over the
//! levels before it. A level can be clipped to the inside of some closed shapes.

use crate::geometry::geom::Path;
use crate::model3d::relief::{raster_mask, Combine, Combined, Component, Grid};
use serde::{Deserialize, Serialize};

/// What a level is clipped by: the shapes of the drawing, and their lines when it was clipped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub shapes: Vec<u64>,
    pub paths: Vec<Path>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelLevel {
    pub id: u64,
    pub name: String,
    pub combine: Combine,
    pub visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<Clip>,
}

impl ModelLevel {
    pub fn new(id: u64, name: String) -> ModelLevel {
        ModelLevel { id, name, combine: Combine::Add, visible: true, clip: None }
    }
}

/// The place in `levels` of the one this component is on: the first when its own is gone.
pub fn level_of(c: &Component, levels: &[ModelLevel]) -> usize {
    levels.iter().position(|l| Some(l.id) == c.level).unwrap_or(0)
}

/// Whether the component is in the model: shown, on a level that's shown.
pub fn is_shown(c: &Component, levels: &[ModelLevel]) -> bool {
    c.visible && levels.get(level_of(c, levels)).is_none_or(|l| l.visible)
}

/// The whole model, level after level. With no levels, all the components are put together in order.
pub fn compose(components: &[Component], levels: &[ModelLevel], width: f64, height: f64, points: usize) -> Option<Grid> {
    if levels.is_empty() {
        return crate::model3d::relief::compose(components, width, height, points);
    }
    let mut out: Option<Combined> = None;
    for (k, level) in levels.iter().enumerate().filter(|(_, l)| l.visible) {
        let Some(mut own) = Combined::of(components.iter().filter(|c| level_of(c, levels) == k), width, height, points) else {
            continue;
        };
        if let Some(clip) = &level.clip {
            let inside = raster_mask(&clip.paths, own.grid.nx, own.grid.ny, own.grid.cell);
            for ((v, held), inside) in own.grid.data.iter_mut().zip(&mut own.holds).zip(inside) {
                if !inside {
                    (*v, *held) = (0.0, false);
                }
            }
        }
        match &mut out {
            Some(all) => all.put(level.combine, own.grid.data.iter().zip(&own.holds).map(|(v, held)| held.then_some(*v))),
            None => out = Some(own),
        }
    }
    out.map(|c| c.grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::geom::rect;
    use crate::model3d::relief::Profile;

    fn block(x: f64, height: f64, combine: Combine, level: u64) -> Component {
        Component {
            paths: vec![Path::closed(rect([x, 5.0], 4.0, 8.0, 0.0))],
            profile: Profile::Flat,
            height,
            combine,
            level: Some(level),
            ..Default::default()
        }
    }

    #[test]
    fn a_level_is_put_together_before_it_goes_over_the_others() {
        let parts = [block(5.0, 1.0, Combine::Add, 0), block(5.0, 0.5, Combine::Add, 1), block(5.0, 0.2, Combine::Add, 1)];
        let mut levels = vec![ModelLevel::new(0, "a".into()), ModelLevel::new(1, "b".into())];
        let at = |levels: &[ModelLevel]| compose(&parts, levels, 10.0, 10.0, 10_000).unwrap().sample(5.0, 5.0);
        assert!((at(&levels) - 1.7).abs() < 1e-5);
        levels[1].combine = Combine::Subtract;
        assert!((at(&levels) - 0.3).abs() < 1e-5);
        levels[1].combine = Combine::Low;
        assert!((at(&levels) - 0.7).abs() < 1e-5);
        levels[1].visible = false;
        assert!((at(&levels) - 1.0).abs() < 1e-5);
        // The other way round: the first level shown starts the model.
        levels[1].visible = true;
        levels[0].visible = false;
        assert!((at(&levels) - 0.7).abs() < 1e-5);
    }

    #[test]
    fn a_clipped_level_has_nothing_outside_the_shapes() {
        let parts = [block(5.0, 1.0, Combine::Add, 0), block(5.0, 0.4, Combine::Low, 1)];
        let mut levels = vec![ModelLevel::new(0, "a".into()), ModelLevel::new(1, "b".into())];
        levels[1].combine = Combine::Low;
        levels[1].clip = Some(Clip { shapes: vec![], paths: vec![Path::closed(rect([5.0, 3.0], 2.0, 2.0, 0.0))] });
        let g = compose(&parts, &levels, 10.0, 10.0, 10_000).unwrap();
        assert!((g.sample(5.0, 3.0) - 0.4).abs() < 1e-5 && (g.sample(5.0, 7.0) - 1.0).abs() < 1e-5);
    }
}
