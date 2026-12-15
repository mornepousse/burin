//! `OpenProjects`: the projects open at once, one tab each.

use crate::ui::app::Work;

/// A project open in a tab but not on the screen: everything that is its own, kept as it was left.
pub(in crate::ui) struct Parked {
    pub work: Work,
    /// The file it came from, offered when it is first saved (see `ProjectFiles::came_from`).
    pub came_from: Option<String>,
}

/// The tabs of the projects open at once, in their order. The one on the screen lives in `App`
/// (its `Work`): its place here is empty. A single project has no other tab.
#[derive(Default)]
pub(in crate::ui) struct OpenProjects {
    /// One per tab; `None` at the place of the project on the screen.
    tabs: Vec<Option<Box<Parked>>>,
    /// Where the project on the screen is among the tabs.
    here: usize,
}

impl OpenProjects {
    /// How many projects are open, the one on the screen with the others.
    pub(in crate::ui) fn count(&self) -> usize {
        self.tabs.len().max(1)
    }

    /// The place of the project on the screen among the tabs.
    pub(in crate::ui) fn here(&self) -> usize {
        self.here
    }

    /// The project kept in this tab, if it isn't the one on the screen.
    pub(in crate::ui) fn parked(&self, tab: usize) -> Option<&Parked> {
        self.tabs.get(tab).and_then(|t| t.as_deref())
    }

    /// The first tab kept with changes not saved, to ask about before the window closes.
    pub(in crate::ui) fn first_unsaved(&self) -> Option<usize> {
        self.tabs.iter().position(|t| t.as_ref().is_some_and(|p| p.work.has_unsaved_work()))
    }

    /// The tab of the project opened from this file, if one is.
    pub(in crate::ui) fn tab_of(&self, path: &std::path::Path) -> Option<usize> {
        self.tabs.iter().position(|t| t.as_ref().is_some_and(|p| p.work.path.as_deref() == Some(path)))
    }

    /// Keeps the project on the screen in its tab, and makes a new tab, just after it, for the
    /// one coming: it becomes the tab on the screen.
    pub(in crate::ui) fn park_for_another(&mut self, leaving: Parked) {
        if self.tabs.is_empty() {
            self.tabs.push(None);
            self.here = 0;
        }
        self.tabs[self.here] = Some(Box::new(leaving));
        self.here += 1;
        self.tabs.insert(self.here, None);
    }

    /// Puts the project on the screen back in its tab and takes this one out of its own: the
    /// project to show. The one leaving is given back when the tab is the one on the screen or
    /// there is no such tab.
    pub(in crate::ui) fn swap(&mut self, tab: usize, leaving: Box<Parked>) -> Result<Box<Parked>, Box<Parked>> {
        let Some(coming) = self.tabs.get_mut(tab).and_then(|t| t.take()) else { return Err(leaving) };
        self.tabs[self.here] = Some(leaving);
        self.here = tab;
        Ok(coming)
    }

    /// Closes the tab on the screen: the project of the tab beside it comes in its place, none
    /// when it was the only one.
    pub(in crate::ui) fn close_here(&mut self) -> Option<Parked> {
        if self.tabs.len() < 2 {
            self.tabs.clear();
            self.here = 0;
            return None;
        }
        self.tabs.remove(self.here);
        // The tab on the right takes its place, or the one on the left at the end of the row.
        self.here = self.here.min(self.tabs.len() - 1);
        let coming = self.tabs[self.here].take().map(|p| *p);
        if self.tabs.len() == 1 {
            self.tabs.clear();
            self.here = 0;
        }
        coming
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Parked {
        Parked { work: Work::default(), came_from: Some(name.into()) }
    }

    #[test]
    fn a_second_project_makes_two_tabs_and_switching_keeps_each_in_its_place() {
        let mut tabs = OpenProjects::default();
        assert_eq!(tabs.count(), 1);
        tabs.park_for_another(named("first"));
        assert_eq!((tabs.count(), tabs.here()), (2, 1));
        assert_eq!(tabs.parked(0).and_then(|p| p.came_from.as_deref()), Some("first"));
        let back = tabs.swap(0, Box::new(named("second"))).ok().unwrap();
        assert_eq!(back.came_from.as_deref(), Some("first"));
        assert_eq!(tabs.here(), 0);
        assert_eq!(tabs.parked(1).and_then(|p| p.came_from.as_deref()), Some("second"));
        // The tab on the screen can't be swapped with itself.
        assert!(tabs.swap(0, Box::new(named("x"))).is_err());
    }

    #[test]
    fn closing_a_tab_brings_the_next_one_and_the_last_leaves_no_row() {
        let mut tabs = OpenProjects::default();
        tabs.park_for_another(named("a"));
        tabs.park_for_another(named("b"));
        // a, b, here.
        assert_eq!((tabs.count(), tabs.here()), (3, 2));
        let coming = tabs.close_here().unwrap();
        assert_eq!(coming.came_from.as_deref(), Some("b"));
        assert_eq!((tabs.count(), tabs.here()), (2, 1));
        let coming = tabs.close_here().unwrap();
        assert_eq!(coming.came_from.as_deref(), Some("a"));
        assert_eq!(tabs.count(), 1);
        assert!(tabs.close_here().is_none());
    }
}
