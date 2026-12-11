//! The data the copies' texts are filled from, and one copy's line of it.

/// The data the copies' texts are filled from: its column names, its lines, and the `##name##`s
/// of the selected texts.
pub(super) struct CopyData {
    pub(super) names: Vec<String>,
    pub(super) lines: Vec<Vec<String>>,
    pub(super) data_names: Vec<String>,
    /// The first line of the data holds the column names.
    pub(super) titles: bool,
}

impl CopyData {
    /// A line of the data, counted from 0, when there is one.
    pub(super) fn line(&self, line: Option<usize>) -> DataLine<'_> {
        DataLine { data: self, line: line.and_then(|k| self.lines.get(k)) }
    }

    /// Which column a `##name##` is filled from.
    fn column_of(&self, name: &str) -> Option<usize> {
        // Without column names, the data's columns go to the {name}s in the order they come.
        if self.titles {
            self.names.iter().position(|n| n == name)
        } else {
            self.data_names.iter().position(|n| n == name)
        }
    }
}

/// One copy's line of the data.
#[derive(Clone, Copy)]
pub(super) struct DataLine<'a> {
    data: &'a CopyData,
    line: Option<&'a Vec<String>>,
}

impl DataLine<'_> {
    /// The text of the column `name` in this line.
    pub(super) fn column(&self, name: &str) -> Option<String> {
        self.line.and_then(|l| self.data.column_of(name).and_then(|c| l.get(c).cloned()))
    }
}
