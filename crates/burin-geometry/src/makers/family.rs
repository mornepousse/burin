//! The families the catalogue's models are shown in.

/// A family of models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Boxes,
    Storage,
    Wall,
    Mechanical,
    Home,
    Games,
}

impl Family {
    /// Every family, in the order they are shown.
    pub const ALL: [Family; 6] = [Family::Boxes, Family::Storage, Family::Wall, Family::Mechanical, Family::Home, Family::Games];

    /// The English name: the interface translates it.
    pub fn name(self) -> &'static str {
        match self {
            Family::Boxes => "Boxes",
            Family::Storage => "Storage",
            Family::Wall => "On the Wall",
            Family::Mechanical => "Mechanical Parts",
            Family::Home => "Home and Workshop",
            Family::Games => "Games",
        }
    }
}
