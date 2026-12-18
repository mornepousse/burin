//! Reads the drawing out of .crv3d project files, so a user's own jobs can come across.
//!
//! The format was worked out only from a user's own project files. Such a file is a
//! compound document holding named streams: the material in one, the vectors in another.

use self::compound::Compound;
use self::document::{read_guides, read_look, read_notes, read_snap_grid};
use self::groups::{group_members, group_tree};
use self::layers::{read_layers, used_layers};
use self::material::read_material;
use self::objects::find_objects;
use self::saved_toolpath::read_toolpaths;
use self::sheet::Sheet;
use super::Budget;
use std::collections::{BTreeSet, HashMap, HashSet};

mod bytes;
mod compound;
mod document;
#[cfg(test)]
mod file_tests;
mod groups;
#[cfg(test)]
mod layer_dump;
mod layers;
mod material;
mod moves;
mod objects;
mod outline;
mod project;
/// Invented project files, built in memory. Always compiled: the program's interface tests and
/// the whole-core tests build their files with these and live in other crates, where this
/// crate's `#[cfg(test)]` code doesn't exist. Nothing here reads a file.
mod samples;
mod saved_options;
mod saved_tool;
mod saved_toolpath;
mod settings;
mod sheet;
mod text_blocks;
mod text_layout;

pub use document::{SavedGrid, SavedGuide};
pub use groups::{SavedGroup, SavedItem};
pub use layers::LayerInfo;
pub use moves::JOIN_KIND;
pub use project::Project;
pub use saved_options::SavedOptions;
pub use saved_tool::SavedTool;
pub use saved_toolpath::SavedToolpath;

/// The most bytes a project's 3D model takes when there is nothing in it (about 4,600 in the
/// user's files).
const EMPTY_MODEL: usize = 20_000;
/// The shapes the toolpaths may name, the groups they name counted by their shapes, all
/// toolpaths together: past it the file is damaged or made to fill the memory.
const SOURCE_BUDGET: usize = 5_000_000;

/// Reads what it can from a project file. An error says why nothing could be read.
pub fn read(bytes: &[u8]) -> Result<Project, String> {
    let file = Compound::open(bytes).ok_or(burin_base::i18n::tr("This is not a project file this program can read."))?;
    let size = file.stream("VectorData", "MaterialSize").ok_or(burin_base::i18n::tr("This project has no material size."))?;
    let d = file
        .stream("VectorData", "2dDataV2")
        .ok_or(burin_base::i18n::tr("This project is in a version this program can't read: it has no drawing where expected."))?;
    let material = read_material(&size)?;
    // The document's own data: its notes and guide lines. Older files may not have it.
    let document = file.stream("VectorData", "DocumentData").unwrap_or_default();
    let model = file.stream("ModelObjects", "ObjectData").unwrap_or_default();
    let found = read_layers(&d);
    let layer_marks: Vec<[u8; 16]> = found.iter().map(|(_, m, _)| *m).collect();
    let objects = find_objects(&d, &layer_marks);
    let sheet = Sheet::new(&d, &found, &objects);
    let mut drawn = sheet.outlines();
    let texts = sheet.texts(&mut drawn);
    let mut used = used_layers(&found, &mut drawn.shapes);
    let mut toolpaths = file.stream("Toolpaths", "ToolpathData").map_or_else(Vec::new, |t| read_toolpaths(&t));
    let (groups, members_cut) = group_members(&objects);
    let sources_cut = !name_shapes_of_groups(&mut toolpaths, &groups);
    sheet.named_shapes(wanted(&toolpaths, &groups, &drawn.marks), &mut drawn, &mut used);
    let layer_of = |mark: &[u8; 16]| sheet.layer_marked(mark).and_then(|p| used.map.get(p).copied()).filter(|l| *l != usize::MAX);
    let (tree, flattened) = group_tree(&objects, &layer_of);
    let (guides_shown, guides) = read_guides(&document);
    Ok(Project {
        inches: material.inches,
        has_model: model.len() > EMPTY_MODEL,
        min: material.min,
        max: material.max,
        datum: material.datum,
        job_type: material.job_type,
        side_flip: material.side_flip,
        layers: used.layers,
        shapes: drawn.shapes,
        marks: drawn.marks,
        tabs: drawn.tabs,
        texts,
        groups: tree,
        toolpaths,
        guides,
        guides_shown,
        snap_grid: read_snap_grid(&document),
        look: read_look(&model),
        notes: read_notes(&document),
        cut_short: members_cut || sources_cut || flattened,
    })
}

/// A toolpath can name a whole group: it means the shapes in it. A group named again and again
/// is not copied past the budget: it then stays as its own mark. False when one did.
fn name_shapes_of_groups(toolpaths: &mut [SavedToolpath], groups: &HashMap<[u8; 16], Vec<[u8; 16]>>) -> bool {
    let mut budget = Budget::of_items(SOURCE_BUDGET);
    for t in toolpaths {
        t.sources = t
            .sources
            .iter()
            .flat_map(|s| groups.get(s).filter(|g| budget.take_items(g.len())).cloned().unwrap_or_else(|| vec![*s]))
            .collect();
    }
    !budget.is_used_up()
}

/// The shapes named by toolpaths and groups that are not drawn yet.
fn wanted(toolpaths: &[SavedToolpath], groups: &HashMap<[u8; 16], Vec<[u8; 16]>>, drawn: &[[u8; 16]]) -> BTreeSet<[u8; 16]> {
    let already: HashSet<&[u8; 16]> = drawn.iter().collect();
    toolpaths
        .iter()
        .flat_map(|t| t.sources.iter().copied())
        .chain(groups.values().flatten().copied())
        .filter(|m| *m != [0; 16] && !already.contains(m))
        .collect()
}

/// The name the program's tests know the sample files by.
#[doc(hidden)]
pub mod tests {
    #[cfg(test)]
    pub(crate) use super::file_tests::local_job;
    pub use super::samples::{material, sample, sample_compound, sample_with_toolpath};
}
