//! Replace below: everything in a component lower than a plane goes, or is made level, or gives its
//! place to another component. The plane is typed, dragged in the 3D view, or set by double-clicking
//! the place of the model to cut at.

use crate::i18n::tr;
use crate::model3d::relief::{Component, Grid, HeightMap};
use crate::project::Doc;
use crate::ui::app::{Model3d, WindowLayout, Work};
use egui::Pos2;
use std::sync::Arc;

mod plane;
#[cfg(test)]
mod tests;
mod window;

pub(crate) use plane::model_sunk;

/// What comes in the place of what's under the plane.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    Nothing,
    /// Flat, at the plane's height.
    Level,
    /// Another component, by its place in the list.
    Component(usize),
}

/// The Replace below window while it's open.
pub(crate) struct ReplaceBelow {
    comp: usize,
    /// The component as it was, put back on Cancel, and its heights.
    was: Component,
    heights: Grid,
    /// What this last put in the component: anything else there, and the window has been overtaken.
    made: Option<Arc<Vec<u16>>>,
    pub plane: f64,
    with: Under,
    /// The handle held: where it was taken, and the plane then.
    pub(super) held: Option<(Pos2, f64)>,
}

impl ReplaceBelow {
    pub(crate) fn is_held(&self) -> bool {
        self.held.is_some()
    }
}

/// The heights with everything under `plane` replaced. With another component, that one shows
/// wherever the first isn't higher than the plane; otherwise only where the first stood at all.
fn replaced(heights: &Grid, plane: f64, level: bool, other: Option<&Grid>) -> Grid {
    let low = plane as f32;
    let new = |k: usize, h: f32| match other {
        _ if h >= low && h > 0.0 => h,
        Some(o) => o.data.get(k).copied().unwrap_or(0.0),
        None if level && h > 0.0 => low,
        None => 0.0,
    };
    Grid { data: heights.data.iter().enumerate().map(|(k, h)| new(k, *h)).collect(), ..heights.clone() }
}

impl Model3d {
    pub(crate) fn open_replace_below(&mut self, work: &mut Work, layout: &mut WindowLayout) {
        let comp = match (work.selection.component, work.doc.components.len()) {
            (Some(i), n) if i < n => i,
            (_, 1) => 0,
            _ => {
                work.notices.message = Some(tr("Choose a component in the Modeling tab first.").into());
                return;
            }
        };
        let heights = work.doc.model().component_heights(comp);
        let top = heights.max() as f64;
        if top <= 0.0 {
            work.notices.message = Some(tr("The chosen component has nothing in it.").into());
            return;
        }
        work.selection.component = Some(comp);
        layout.view3d = true;
        self.replace_below = Some(ReplaceBelow {
            comp,
            was: work.doc.components[comp].clone(),
            heights,
            made: None,
            plane: top * 0.1,
            with: Under::Nothing,
            held: None,
        });
        self.replace_below_now(work);
        work.notices.status = tr("Drag the plane in the 3D view, or double-click the height to cut at.").into();
    }

    /// Whether the component is still the one the window works on.
    fn replace_below_holds(&self, doc: &Doc) -> bool {
        let Some(r) = &self.replace_below else { return false };
        let Some(c) = doc.components.get(r.comp) else { return false };
        let same = |s: &Option<HeightMap>| match (&r.made, s) {
            (Some(m), Some(s)) => Arc::ptr_eq(m, &s.data),
            _ => false,
        };
        c.name == r.was.name && (same(&c.surface) || r.made.is_none())
    }

    /// Shows the component as the window has it now.
    pub(crate) fn replace_below_now(&mut self, work: &mut Work) {
        let Some(mut r) = self.replace_below.take() else { return };
        let other = match r.with {
            Under::Component(i) if i < work.doc.components.len() => Some(work.doc.model().component_heights(i)),
            _ => None,
        };
        let grid = replaced(&r.heights, r.plane, r.with == Under::Level, other.as_ref());
        let mut c = r.was.clone();
        match crate::ui::model::modeltools::surface_from(&grid) {
            Some((surface, top)) => {
                r.made = Some(surface.data.clone());
                c.paths = crate::ui::model::modeltools::outline_of(&grid);
                (c.surface, c.height, c.base, c.shaping) = (Some(surface), top, 0.0, None);
                c.profile = crate::model3d::relief::Profile::Flat;
                c.file = None;
            }
            None => {
                r.made = None;
                c.height = 0.0;
                c.base = 0.0;
            }
        }
        work.doc.components[r.comp] = c;
        work.model_dirty = true;
        self.view.carve.sim = None;
        self.replace_below = Some(r);
    }

    /// Closes the window, keeping the change as one step of undo, or putting the component back.
    fn end_replace_below(&mut self, work: &mut Work, keep: bool) {
        let holds = self.replace_below_holds(&work.doc);
        let Some(r) = self.replace_below.take().filter(|_| holds) else { return };
        let new = std::mem::replace(&mut work.doc.components[r.comp], r.was);
        work.model_dirty = true;
        if !keep {
            return;
        }
        work.checkpoint();
        work.doc.components[r.comp] = new;
        // The other's shape is in this one now: shown as well, it would count twice.
        if let Under::Component(i) = r.with {
            if let Some(o) = work.doc.components.get_mut(i) {
                o.visible = false;
                work.notices.status = tf!("{} is now part of it, and hidden on its own.", o.name);
            }
        }
        work.dirty = true;
    }
}
