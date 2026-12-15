//! Opening a project file, whatever state it is in.

use crate::import::crv3d::Project;
use crate::project::job_file::{doc_from, not_read};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::files::import_notice::FileNotice;

impl App {
    /// Starts a new job from a .crv3d project file: its material, layers, shapes and toolpaths.
    pub(crate) fn open_project(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let p = crate::import::crv3d::read(&bytes)?;
        let (doc, impossible) = doc_from(&p);
        self.files.keep_in_a_tab(&mut self.work);
        self.show_opened(doc, &p, impossible);
        self.files.import_notice.clear();
        let notice = FileNotice { said: not_read(&p), ..FileNotice::of(path) };
        self.files.import_notice.add(notice, true);
        self.files.remember(path.to_path_buf());
        self.files.came_from = file_stem(path);
        Ok(())
    }

    /// The job read from the file becomes the one on the screen, and the status says what came in.
    fn show_opened(&mut self, doc: Doc, p: &Project, impossible: usize) {
        let (shapes, layers, toolpaths) = (p.shapes.len(), p.layers.len().max(1), p.toolpaths.len());
        self.work.doc = doc;
        self.reset_state();
        self.drawing.view2d.guides_shown = p.guides_shown;
        // The file's snap grid: shown or not, snapping or not, and its spacing.
        if let Some(g) = p.snap_grid {
            self.drawing.view2d.grid = g.visible;
            self.drawing.view2d.snap = g.snap;
            if g.spacing > 0.0 {
                self.drawing.view2d.grid_spacing = g.spacing;
            }
        }
        self.layout.screen = Screen::Work;
        // A separate file from the one it came from: saving asks where. The original file is still
        // there, so nothing is lost by leaving until something here changes.
        self.work.path = None;
        self.work.dirty = false;
        let on_layers = tn!(layers, "{layers} layer", "{layers} layers");
        let cut_by = tn!(toolpaths, "{toolpaths} toolpath", "{toolpaths} toolpaths");
        let drawn = tn!(shapes, "{shapes} shape", "{shapes} shapes");
        self.work.notices.status = tf!("{drawn} on {on_layers}, {cut_by}.");
        if impossible > 0 {
            self.work.notices.status = format!(
                "{} {}",
                self.work.notices.status,
                tn!(
                    impossible,
                    "{} shape with impossible coordinates was left out (the file may be damaged).",
                    "{} shapes with impossible coordinates were left out (the file may be damaged).",
                    impossible
                )
            );
        }
        if toolpaths > 0 {
            self.machining.right_open = true;
            self.machining.right = RightMode::List;
        }
    }
}

/// A file's name without its folder or its ending: `panel` for `…/panel.crv3d`.
pub(in crate::ui) fn file_stem(path: &std::path::Path) -> Option<String> {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty())
}
