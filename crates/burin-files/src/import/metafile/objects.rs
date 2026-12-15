//! The objects a metafile makes, by their number: a 16-bit file puts each in the first free place,
//! a 32-bit one says where.

use super::types::Object;
use std::collections::BTreeMap;

/// The most objects kept at once: a 16-bit file can't number more.
const MOST_OBJECTS: usize = 65_536;
/// White, as a colour of a pen or brush.
pub(super) const WHITE: u32 = 0x00FF_FFFF;
/// A standard object's number has its highest bit set.
const STANDARD: u32 = 0x8000_0000;

/// The objects made and not yet deleted.
#[derive(Debug, Default)]
pub(super) struct Objects(BTreeMap<u32, Object>);

impl Objects {
    /// Puts an object in the first free place.
    pub(super) fn add(&mut self, object: Object) {
        let gap = (0u32..).zip(self.0.keys()).find(|(k, used)| k != *used).map(|(k, _)| k);
        let free = gap.or_else(|| u32::try_from(self.0.len()).ok());
        if let Some(free) = free {
            self.put(free, object);
        }
    }

    /// Puts an object at its place, instead of the one there.
    pub(super) fn put(&mut self, at: u32, object: Object) {
        if self.0.len() < MOST_OBJECTS || self.0.contains_key(&at) {
            self.0.insert(at, object);
        }
    }

    /// The object made at a place, or a standard one.
    pub(super) fn get(&self, at: u32) -> Option<Object> {
        if at & STANDARD != 0 {
            return standard(at & !STANDARD);
        }
        self.0.get(&at).copied()
    }

    pub(super) fn delete(&mut self, at: u32) {
        self.0.remove(&at);
    }
}

/// The standard objects: brushes white, three greys, black and none, then pens white, black and
/// none.
fn standard(n: u32) -> Option<Object> {
    Some(match n {
        0 => Object::Brush(Some(WHITE)),
        1 => Object::Brush(Some(0x00C0_C0C0)),
        2 => Object::Brush(Some(0x0080_8080)),
        3 => Object::Brush(Some(0x0040_4040)),
        4 => Object::Brush(Some(0)),
        5 => Object::Brush(None),
        6 => Object::Pen(Some(WHITE)),
        7 => Object::Pen(Some(0)),
        8 => Object::Pen(None),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_object_takes_the_first_free_place() {
        let mut o = Objects::default();
        o.add(Object::Other);
        o.add(Object::Pen(None));
        o.add(Object::Other);
        o.delete(1);
        o.add(Object::Brush(Some(7)));
        assert!(matches!(o.get(1), Some(Object::Brush(Some(7)))));
        o.add(Object::Other);
        assert!(o.get(3).is_some());
        assert!(matches!(o.get(0x8000_0008), Some(Object::Pen(None))));
    }
}
