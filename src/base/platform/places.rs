//! Where file boxes open: for each kind of file, the last folder used, the project's, or one chosen
//! once and for all.

use crate::base::i18n::tr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The folders in use while the program runs, and where the open project is.
static FOLDERS_NOW: Mutex<FoldersNow> =
    Mutex::new(FoldersNow { places: Places { ways: BTreeMap::new(), last: BTreeMap::new() }, project: None });

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Project,
    Drawing,
    Picture,
    Model,
    Machine,
    Other,
}

impl Kind {
    /// Every kind of file that has a folder of its own.
    pub const ALL: [Kind; 6] = [Kind::Project, Kind::Drawing, Kind::Picture, Kind::Model, Kind::Machine, Kind::Other];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Project => tr("Projects"),
            Kind::Drawing => tr("Drawings"),
            Kind::Picture => tr("Pictures"),
            Kind::Model => tr("3D models"),
            Kind::Machine => tr("Machine files"),
            Kind::Other => tr("Everything else"),
        }
    }

    /// What kind a file is, by the end of its name.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn of(ending: &str) -> Kind {
        match ending.to_ascii_lowercase().as_str() {
            "burin" | "crv" | "crv3d" => Kind::Project,
            "svg" | "svgz" | "dxf" | "pdf" | "ai" | "eps" => Kind::Drawing,
            "png" | "jpg" | "jpeg" | "bmp" | "webp" => Kind::Picture,
            "stl" | "obj" | "3mf" | "step" | "stp" | "sc" | "3dclip" => Kind::Model,
            "nc" | "gcode" | "ngc" | "tap" | "cnc" => Kind::Machine,
            _ => Kind::Other,
        }
    }
}

/// Where the file boxes of a kind open.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Way {
    /// Where the last file was.
    #[default]
    Last,
    /// The project's folder.
    Project,
    Folder(PathBuf),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Places {
    #[serde(default)]
    pub ways: BTreeMap<Kind, Way>,
    /// Where the last file of each kind was.
    #[serde(default)]
    pub last: BTreeMap<Kind, PathBuf>,
}

impl Places {
    pub fn way(&self, kind: Kind) -> Way {
        self.ways.get(&kind).cloned().unwrap_or_default()
    }

    /// The folder for a kind of file, the project's file being at `project`.
    #[cfg(not(target_arch = "wasm32"))]
    fn folder(&self, kind: Kind, project: Option<&Path>) -> Option<PathBuf> {
        let last = || self.last.get(&kind).cloned();
        match self.way(kind) {
            Way::Last => last(),
            Way::Project => project.and_then(Path::parent).map(Path::to_path_buf).or_else(last),
            Way::Folder(f) => Some(f),
        }
    }

    /// A file of this kind was opened or saved there.
    #[cfg(not(target_arch = "wasm32"))]
    fn went(&mut self, kind: Kind, file: &Path) {
        if let Some(folder) = file.parent().filter(|f| !f.as_os_str().is_empty()) {
            self.last.insert(kind, folder.to_path_buf());
        }
    }
}

/// What the file boxes go by at this moment.
struct FoldersNow {
    places: Places,
    project: Option<PathBuf>,
}

pub fn places() -> Places {
    now(|n| n.places.clone())
}

pub fn set_places(places: Places) {
    now(|n| n.places = places);
}

/// Says where the project open now is.
pub fn set_project(path: Option<&Path>) {
    now(|n| {
        if n.project.as_deref() != path {
            n.project = path.map(Path::to_path_buf);
        }
    });
}

/// Where a file box for this kind opens: a folder that is still there.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn opens_in(kind: Kind) -> Option<PathBuf> {
    now(|n| n.places.folder(kind, n.project.as_deref())).filter(|f| f.is_dir())
}

/// A file of this kind was opened or saved there: its folder is remembered for the next box.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn went(kind: Kind, file: &Path) {
    now(|n| n.places.went(kind, file));
}

fn now<R>(f: impl FnOnce(&mut FoldersNow) -> R) -> R {
    f(&mut FOLDERS_NOW.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_file_has_its_folder() {
        let mut p = Places::default();
        let project = Path::new("/wood/sign/sign.burin");
        assert_eq!(p.folder(Kind::Drawing, Some(project)), None);
        p.went(Kind::of("SVG"), Path::new("/art/leaf.svg"));
        assert_eq!(p.folder(Kind::Drawing, Some(project)), Some("/art".into()));
        assert_eq!(p.folder(Kind::Picture, Some(project)), None, "pictures have theirs");
        p.ways.insert(Kind::Drawing, Way::Project);
        assert_eq!(p.folder(Kind::Drawing, Some(project)), Some("/wood/sign".into()));
        assert_eq!(p.folder(Kind::Drawing, None), Some("/art".into()), "not saved yet: the last one");
        p.ways.insert(Kind::Machine, Way::Folder("/usb".into()));
        assert_eq!(p.folder(Kind::of("tap"), None), Some("/usb".into()));
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Places>(&text).unwrap(), p);
    }
}
