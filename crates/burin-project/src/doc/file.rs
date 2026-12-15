//! Reading and writing the project as its file holds it.

use super::Doc;
use crate::Vector;

use burin_geometry::geom::{self, Path};

use serde::{Deserialize, Serialize};

/// The format of project files. Raised when a project this Burin saves can't be read right by an
/// older one; 1 is the first that says it (files from before count as 0), 2 the first with levels
/// in the 3D model, and shapes with curves of their own, fades and tilts, 3 the first with codes.
/// A project is marked with the oldest that can read it right.
pub const FORMAT: u32 = 3;

/// The oldest format that reads this project right.
fn oldest_format(doc: &Doc) -> u32 {
    if doc.vectors.iter().any(Vector::holds_a_code) {
        return 3;
    }
    1 + u32::from(!doc.levels.is_empty() || doc.components.iter().any(|c| c.shaping.is_some() || c.face.is_some()))
}

/// Why a project's text couldn't be opened.
#[derive(Debug, PartialEq)]
pub enum Unreadable {
    /// Saved by a newer Burin, in a format this one doesn't know: reading it could lose what it holds.
    Newer {
        format: u32,
        written_by: String,
    },
    NotAProject,
}

impl Unreadable {
    /// What to tell the person about the file at `path`.
    pub fn say(&self, path: &std::path::Path) -> String {
        match self {
            Unreadable::Newer { written_by, .. } if !written_by.is_empty() => {
                tf!(
                    "{} was saved by Burin {}, which is newer than this one ({}). Update Burin to open it.",
                    path.display(),
                    written_by,
                    env!("CARGO_PKG_VERSION")
                )
            }
            Unreadable::Newer { .. } => {
                tf!("{} was saved by a newer Burin than this one ({}). Update Burin to open it.", path.display(), env!("CARGO_PKG_VERSION"))
            }
            Unreadable::NotAProject => tf!("{} is not a project made by this program.", path.display()),
        }
    }
}

/// A project as its file holds it: the format number and the Burin that wrote it, then the project.
#[derive(Serialize)]
struct WrittenProject<'a> {
    format: u32,
    written_by: &'static str,
    #[serde(flatten)]
    doc: &'a Doc,
}

/// The head of a project file, read first to tell whether this Burin can open the rest.
#[derive(Deserialize)]
struct FormatStamp {
    #[serde(default)]
    format: u32,
    #[serde(default)]
    written_by: String,
}

impl Doc {
    /// The project as its file holds it: the format and the Burin that wrote it first, then the
    /// project itself.
    pub fn to_text(&self) -> Result<String, String> {
        serde_json::to_string(&WrittenProject { format: oldest_format(self), written_by: env!("CARGO_PKG_VERSION"), doc: self })
            .map_err(|e| e.to_string())
    }

    /// A project from its file's text, refused when a newer Burin wrote it in a newer format.
    pub fn from_text(text: &str) -> Result<Doc, Unreadable> {
        let stamp: FormatStamp = serde_json::from_str(text).map_err(|_| Unreadable::NotAProject)?;
        if stamp.format > FORMAT {
            return Err(Unreadable::Newer { format: stamp.format, written_by: stamp.written_by });
        }
        let mut doc: Doc = serde_json::from_str(text).map_err(|_| Unreadable::NotAProject)?;
        // Each toolpath's tool is a row of the tool list: an older file's copies find theirs.
        let _ = doc.follow_tool_rows();
        Ok(doc)
    }

    /// Takes out the shapes whose numbers nothing could draw (a damaged file), and brings sizes
    /// of material past making back to what a machine holds: how many shapes went.
    pub fn leave_out_impossible(&mut self) -> usize {
        for job in std::iter::once(&mut self.job).chain(self.sheet_jobs.iter_mut()) {
            job.keep_sizes_sane();
        }
        let sane = |paths: &[Path]| paths.iter().all(|p| geom::sane(&p.pts));
        let before = self.vectors.len() + self.components.len();
        self.vectors.retain(|v| sane(&v.paths) && sane(&v.prim().paths()));
        self.components.retain(|c| {
            sane(&c.paths)
                && geom::sane(&[[c.height, c.base]])
                && c.surface.as_ref().is_none_or(|m| m.data.len() == m.w * m.h && geom::sane(&[m.at, [m.width, 0.0]]))
        });
        before - self.vectors.len() - self.components.len()
    }
}
