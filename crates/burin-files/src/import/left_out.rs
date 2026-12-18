//! What a reader met in a file and didn't bring in, counted by kind, so it is said.

use burin_base::i18n::tr;
use std::collections::BTreeMap;

/// A kind of thing in a drawing file that doesn't come in as shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOut {
    Text,
    Dimension,
    Hatch,
    Picture,
    Point,
    /// On a hidden layer, or hidden itself.
    Hidden,
    /// The page the drawing is printed on: its frame and title block.
    Paper,
    /// A block or a copied shape the file doesn't hold.
    Missing,
    Solid,
    /// More copies of copies than Burin draws.
    TooMany,
    /// Past the most points, text or work one file may give (`Budget`).
    TooBig,
    Other,
}

impl LeftOut {
    fn words(self) -> &'static str {
        match self {
            LeftOut::Text => tr("texts"),
            LeftOut::Dimension => tr("dimensions"),
            LeftOut::Hatch => tr("hatchings"),
            LeftOut::Picture => tr("pictures"),
            LeftOut::Point => tr("single points"),
            LeftOut::Hidden => tr("hidden shapes"),
            LeftOut::Paper => tr("lines of the printed page's layout"),
            LeftOut::Missing => tr("copies of shapes the file doesn't hold"),
            LeftOut::Solid => tr("3D shapes"),
            LeftOut::TooMany => tr("copies of copies, too many to draw"),
            LeftOut::TooBig => tr("shapes and texts past the most one file may give"),
            LeftOut::Other => tr("other things"),
        }
    }
}

/// How many of each kind were left out of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeftOuts(BTreeMap<LeftOut, usize>);

impl LeftOuts {
    pub fn add(&mut self, kind: LeftOut) {
        self.add_some(kind, 1);
    }

    pub fn add_some(&mut self, kind: LeftOut, count: usize) {
        if count > 0 {
            *self.0.entry(kind).or_default() += count;
        }
    }

    pub fn of(&self, kind: LeftOut) -> usize {
        self.0.get(&kind).copied().unwrap_or(0)
    }

    /// What was left out, said in a sentence or two; none when nothing was.
    pub fn sentence(&self) -> Option<String> {
        if self.0.is_empty() {
            return None;
        }
        let list: Vec<String> = self.0.iter().map(|(kind, count)| format!("{} ({count})", kind.words())).collect();
        let mut said = tf!("Left out: {}.", list.join(", "));
        if self.of(LeftOut::Text) > 0 {
            said += " ";
            said += tr("Texts must be turned into outlines in the program that made the file.");
        }
        Some(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_out_is_counted_by_kind() {
        let mut l = LeftOuts::default();
        assert_eq!(l.sentence(), None);
        l.add(LeftOut::Hatch);
        l.add_some(LeftOut::Text, 2);
        l.add_some(LeftOut::Point, 0);
        let said = l.sentence().unwrap();
        assert!(said.starts_with("Left out: texts (2), hatchings (1).") && said.contains("outlines"), "{said}");
    }
}
