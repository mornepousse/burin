//! Burin's own 3D clipart file: the model's components as they are, in Burin's text form.

use crate::base::i18n::tr;
use crate::geometry::geom::{Path, P};
use crate::model3d::relief::Component;

/// The ending of the name of Burin's own 3D clipart file: one component as it is, in Burin's text form.
pub const CLIP3D_EXTENSION: &str = "3dclip";
/// The version of the clipart file written now.
const CLIP3D_VERSION: u32 = 2;

/// Version 1 held one component; version 2 holds the whole model.
#[derive(serde::Serialize, serde::Deserialize)]
struct Clip3d {
    burin_3dclip: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    component: Option<Component>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    components: Vec<Component>,
}

/// Where a set of components lies, from all their outlines.
pub fn components_bbox(cs: &[Component]) -> Option<(P, P)> {
    let all: Vec<Path> = cs.iter().flat_map(|c| c.paths.iter().cloned()).collect();
    crate::geometry::geom::bbox(&all)
}

/// Moves a component by `d`: its outline and, if it has one, its height grid.
pub fn shift_component(c: &mut Component, d: [f64; 2]) {
    for q in c.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += d[0];
        q[1] += d[1];
    }
    if let Some(s) = c.surface.as_mut() {
        s.at = [s.at[0] + d[0], s.at[1] + d[1]];
    }
}

/// The text of a 3D clipart file for the model's components, in their order, kept with the lower
/// left corner of them all at 0, 0.
pub fn clip3d_text(cs: &[Component]) -> String {
    let mut cs = cs.to_vec();
    if let Some((lo, _)) = components_bbox(&cs) {
        for c in &mut cs {
            shift_component(c, [-lo[0], -lo[1]]);
        }
    }
    serde_json::to_string(&Clip3d { burin_3dclip: CLIP3D_VERSION, component: None, components: cs }).unwrap_or_default()
}

/// The components in a 3D clipart file, or why it can't be read.
pub fn read_clip3d(text: &str) -> Result<Vec<Component>, String> {
    match serde_json::from_str::<Clip3d>(text) {
        Ok(f) if f.burin_3dclip > CLIP3D_VERSION => Err(tr("This 3D clipart was made by a newer Burin.").into()),
        Ok(f) => {
            let cs: Vec<Component> = f.component.into_iter().chain(f.components).collect();
            if cs.is_empty() {
                Err(tr("This 3D clipart file has nothing in it.").into())
            } else {
                Ok(cs)
            }
        }
        Err(_) => Err(tr("This is not a Burin 3D clipart file.").into()),
    }
}
