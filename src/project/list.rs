//! Lists of the project that are types of their own.

/// Makes a type holding a `Vec` work as that list does (looking through, adding to, taking from),
/// so that only what it can do besides needs methods.
macro_rules! works_as_a_list {
    ($list:ident of $item:ty) => {
        impl std::ops::Deref for $list {
            type Target = Vec<$item>;
            fn deref(&self) -> &Vec<$item> {
                &self.0
            }
        }
        impl std::ops::DerefMut for $list {
            fn deref_mut(&mut self) -> &mut Vec<$item> {
                &mut self.0
            }
        }
        impl From<Vec<$item>> for $list {
            fn from(items: Vec<$item>) -> Self {
                $list(items)
            }
        }
        impl FromIterator<$item> for $list {
            fn from_iter<I: IntoIterator<Item = $item>>(items: I) -> Self {
                $list(items.into_iter().collect())
            }
        }
        impl IntoIterator for $list {
            type Item = $item;
            type IntoIter = std::vec::IntoIter<$item>;
            fn into_iter(self) -> Self::IntoIter {
                self.0.into_iter()
            }
        }
        impl<'a> IntoIterator for &'a $list {
            type Item = &'a $item;
            type IntoIter = std::slice::Iter<'a, $item>;
            fn into_iter(self) -> Self::IntoIter {
                self.0.iter()
            }
        }
        impl<'a> IntoIterator for &'a mut $list {
            type Item = &'a mut $item;
            type IntoIter = std::slice::IterMut<'a, $item>;
            fn into_iter(self) -> Self::IntoIter {
                self.0.iter_mut()
            }
        }
    };
}
pub(super) use works_as_a_list;
