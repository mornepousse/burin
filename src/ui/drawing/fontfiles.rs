//! Fonts from files: dropped on the window, imported, or chosen from the list of fonts. Burin keeps
//! them in a folder of its own, without installing them on the computer.

use crate::fonts;
use crate::i18n::tr;
use crate::ui::app::{App, DrawingBoard, LeftForm, Work};
use crate::ui::files::importing::FONTS;
use std::path::{Path, PathBuf};

/// Set in the context's data when the list of fonts asks for a font's file.
const WANTED: &str = "font-file-wanted";

/// The button that asks for a font's file. True when it was clicked.
pub(super) fn font_file_button(ui: &mut egui::Ui) -> bool {
    let asked = crate::ui::worded_button(ui, true, crate::ui::icons::Icon::Import, tr("Add a font file..."))
        .on_hover_text(tr("A TTF, OTF or WOFF file: Burin keeps it and lists it with the others, without installing it on the computer."))
        .clicked();
    if asked {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(WANTED), true));
    }
    asked
}

impl App {
    /// Asks for a font's file when its button was clicked in the frame before.
    pub(in crate::ui) fn pick_wanted_font(&mut self, ctx: &egui::Context) {
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique(WANTED))).is_none() {
            return;
        }
        // In the web version the file comes back through `open_picked`, a moment later.
        let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Fonts"), &FONTS).pick_files() else { return };
        self.import_files(&files);
    }
}

impl DrawingBoard {
    /// Adds a font's file to the list of fonts, and writes the text being drawn in it.
    pub(in crate::ui) fn import_font(&mut self, work: &mut Work, path: &Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().to_string());
        use_added_fonts();
        let family = fonts::add_font(&name, bytes)?;
        if let LeftForm::Draw(f) = &mut self.left {
            f.text_style.font = family.clone();
        }
        work.notices.status = tf!("The font {} is in the list of fonts.", family);
        Ok(())
    }
}

/// Has the fonts added to Burin listed with the computer's: before any font is asked for.
pub(in crate::ui) fn use_added_fonts() {
    let folder = if crate::platform::WEB {
        // For as long as the page is open.
        Some(PathBuf::from("/fonts"))
    } else {
        crate::ui::settings::folder().map(|f| f.join("fonts"))
    };
    if let Some(folder) = folder {
        fonts::keep_added_fonts_in(folder);
    }
}
