//! The groups of shapes on the sheet.

use super::objects::Object;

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

/// The shapes under each group, however deep. The objects a group owns follow it in order.
pub(super) fn group_members(objects: &[Object]) -> std::collections::HashMap<[u8; 16], Vec<[u8; 16]>> {
    fn take(objects: &[Object], k: usize, into: &mut Vec<[u8; 16]>) -> usize {
        let Some(object) = objects.get(k) else { return k };
        let Some(count) = object.children else {
            into.push(object.mark);
            return k + 1;
        };
        let mut next = k + 1;
        for _ in 0..count {
            next = take(objects, next, into);
        }
        next
    }
    let mut members = std::collections::HashMap::new();
    for (k, object) in objects.iter().enumerate() {
        if object.children.is_some() {
            let mut list = Vec::new();
            take(objects, k, &mut list);
            members.insert(object.mark, list);
        }
    }
    members
}

/// The groups on the sheet: those not inside another. The objects a group owns follow it in order.
pub(super) fn group_tree(objects: &[Object], layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>) -> Vec<SavedGroup> {
    fn item(objects: &[Object], k: usize, layer_of: &dyn Fn(&[u8; 16]) -> Option<usize>) -> Option<(SavedItem, usize)> {
        let object = objects.get(k)?;
        let Some(count) = object.children else {
            return Some((SavedItem::Shape(object.mark), k + 1));
        };
        let mut items = Vec::new();
        let mut next = k + 1;
        for _ in 0..count {
            let Some((inner, after)) = item(objects, next, layer_of) else { break };
            items.push(inner);
            next = after;
        }
        Some((SavedItem::Group(SavedGroup { layer: layer_of(&object.layer), items }), next))
    }
    let mut groups = Vec::new();
    let mut k = 0;
    while let Some((found, next)) = item(objects, k, layer_of) {
        if let SavedItem::Group(group) = found {
            groups.push(group);
        }
        k = next;
    }
    groups
}
