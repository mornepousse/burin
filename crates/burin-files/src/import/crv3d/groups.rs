//! The groups of shapes on the sheet.

use super::objects::Object;
use crate::import::Budget;
use std::collections::HashMap;

/// How deep groups within groups are kept as such: deeper, a group's shapes come in as one list.
pub(super) const DEEPEST: usize = 64;
/// The shapes looked at to list what the groups hold, all groups together: past it the file is
/// damaged or made to fill the memory.
#[cfg(not(test))]
pub(super) const LISTED_SHAPE_BUDGET: usize = 5_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
pub(super) const LISTED_SHAPE_BUDGET: usize = 100_000;

/// A group of shapes in the drawing, on its layer if the file says which.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGroup {
    pub layer: Option<usize>,
    pub items: Vec<SavedItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SavedItem {
    Shape([u8; 16]),
    Group(SavedGroup),
}

/// Where each object's own part of the list ends: just after it for a shape, after everything
/// it holds, however deep, for a group (whose objects follow it in order). Worked out from the
/// end, each from those after it, so no group is walked more than once.
fn ends(objects: &[Object]) -> Vec<usize> {
    let n = objects.len();
    let mut end = vec![0; n];
    for k in (0..n).rev() {
        end[k] = match objects[k].children {
            None => k + 1,
            Some(count) => {
                let mut next = k + 1;
                for _ in 0..count {
                    let Some(&after) = end.get(next) else { break };
                    next = after;
                }
                next
            }
        };
    }
    end
}

/// The shapes under each group, however deep: those among the objects its part of the list
/// holds. The objects looked at are counted, all groups together; the groups past the count
/// say nothing of their shapes, and then the second value is true.
pub(super) fn group_members(objects: &[Object]) -> (HashMap<[u8; 16], Vec<[u8; 16]>>, bool) {
    let end = ends(objects);
    let mut budget = Budget::of_items(LISTED_SHAPE_BUDGET);
    let mut members = HashMap::new();
    for (k, object) in objects.iter().enumerate() {
        if object.children.is_some() {
            let inside = objects.get(k + 1..end[k]).unwrap_or(&[]);
            if !budget.take_items(inside.len()) {
                break;
            }
            members.insert(object.mark, shapes_among(inside).collect());
        }
    }
    (members, budget.is_used_up())
}

fn shapes_among(objects: &[Object]) -> impl Iterator<Item = [u8; 16]> + '_ {
    objects.iter().filter(|o| o.children.is_none()).map(|o| o.mark)
}

/// The groups on the sheet: those not inside another. The objects a group owns follow it in
/// order. Deeper than `DEEPEST`, a group holds its shapes as one list, and then the second value
/// is true.
pub(super) fn group_tree(objects: &[Object], layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>) -> (Vec<SavedGroup>, bool) {
    let end = ends(objects);
    let flattened = std::cell::Cell::new(false);
    let item = |k: usize, depth: usize| item_at(objects, &end, k, depth, layer_of, &flattened);
    let mut groups = Vec::new();
    let mut k = 0;
    while let Some((found, next)) = item(k, 0) {
        if let SavedItem::Group(group) = found {
            groups.push(group);
        }
        k = next;
    }
    (groups, flattened.get())
}

/// The object at `k` as an item of the tree, and where the next one starts.
fn item_at(
    objects: &[Object],
    end: &[usize],
    k: usize,
    depth: usize,
    layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>,
    flattened: &std::cell::Cell<bool>,
) -> Option<(SavedItem, usize)> {
    let object = objects.get(k)?;
    let Some(count) = object.children else {
        return Some((SavedItem::Shape(object.mark), k + 1));
    };
    let layer = layer_of(&object.layer);
    if depth >= DEEPEST {
        flattened.set(true);
        let items = shapes_among(objects.get(k + 1..end[k]).unwrap_or(&[])).map(SavedItem::Shape).collect();
        return Some((SavedItem::Group(SavedGroup { layer, items }), end[k]));
    }
    let mut items = Vec::new();
    let mut next = k + 1;
    for _ in 0..count {
        let Some((inner, after)) = item_at(objects, end, next, depth + 1, layer_of, flattened) else { break };
        items.push(inner);
        next = after;
    }
    Some((SavedItem::Group(SavedGroup { layer, items }), next))
}
