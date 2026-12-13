//! Help Contents: short pages on each part of the program, in the program itself, so they work
//! offline and in the chosen language.

use crate::i18n::tr;
use crate::ui::app::HelpAndKeys;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::{dialog, theme};
use egui::RichText;

/// The Help Contents command.
pub(super) const HELP_CONTENTS_COMMAND: u32 = 57670;

/// The pages of Help Contents, in the order they are listed.
const PAGES: [Page; 9] = [
    Page {
        title: "Getting Started",
        text: "Start with File > New, or Start a new project on the start screen. Give the size and thickness of the material, \
               where its zero is (a corner or the middle) and whether that zero is on the top of the material or on the table.\n\n\
               You can change all of this later in Edit > Stock & origin. Open a file from another program with File > Open: its \
               drawing, layers, toolpaths and notes come in.",
    },
    Page {
        title: "Drawing",
        text: "In the Design workspace (button at the top left), the Draw tab creates and edits shapes: circles, rectangles, polygons, stars, lines, curves and text. \
               Click a shape to select it; drag it to move it, or drag its handles to scale or turn it.\n\n\
               While moving, turning or scaling, type a value and press Enter for an exact result: x,y or a distance for a move, \
               degrees for a turn, a percentage for a scale. Edit Shapes joins, trims, offsets and lines up shapes. Layers keep \
               shapes apart and can be hidden.",
    },
    Page {
        title: "Modelling",
        text: "The 3D Model tab builds a 3D shape from closed shapes of your drawing: rounded, angled or flat, added to or \
               taken away from each other. The 3D view shows the result. Toolpaths > 3D Roughing and 3D Finishing carve it.",
    },
    Page {
        title: "Toolpaths",
        text: "In the Machining workspace (button at the top left), the Toolpaths panel makes the cuts: profiles around or inside shapes, pockets, V-carving, drilling and 3D. \
               Select the shapes first, then pick a toolpath, a tool and the depths.\n\n\
               Tools live in Toolpaths > Tool Database. Give each tool its flute length, so a cut deeper than the flutes is caught, \
               and use Suggest in the tool to get a feed from the material and the number of flutes.",
    },
    Page {
        title: "Checking Before Cutting",
        text: "Preview Toolpaths carves the material on the screen. Toolpaths > Check Before Cutting lists what could go wrong: \
               a feed of 0, a cut deeper than the flutes, fast moves inside the material, cuts outside the job. A danger stops \
               saving until you choose to save anyway.\n\n\
               In the Toolpaths menu, Toolpath Drawing shows fast moves, plunges and retracts in their own colours.",
    },
    Page {
        title: "Saving for the Machine",
        text: "Save Toolpaths writes the file the machine reads. Choose the post processor that matches your controller. \
               Create Job Sheet gives a page with the tools, the order and the time.\n\n\
               If a cut stopped half way, Toolpaths > Start Again From a Cut writes a file that begins at the cut you choose. \
               Check the first moves before you run it.",
    },
    Page {
        title: "Files and Backups",
        text: "File > Project Backups lists the earlier versions kept each time you save, and brings one back. \
               File > Import Toolpaths from Other Programs reads a machine file made elsewhere; it stays as it is. \
               File > Print makes a PDF of the drawing.",
    },
    Page {
        title: "Keyboard",
        text: "Help > Keyboard Shortcuts lists every shortcut and lets you change them. Escape stops what you are doing; \
               Delete removes the selected shapes.",
    },
    Page {
        title: "Getting Help",
        text: "Help > Send Feedback writes a message about a problem or an idea, with the details that help. \
               Help > Details for Support gives a text to paste when someone asks what computer and version you have.",
    },
];

/// One page of help.
struct Page {
    title: &'static str,
    text: &'static str,
}

impl Page {
    fn shown(&self) -> (&'static str, &'static str) {
        (tr(self.title), tr(self.text))
    }
}

impl HelpAndKeys {
    /// The version, how the 3D view is drawn, the licence and where Burin lives.
    pub(super) fn about_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        egui::Window::new(crate::i18n::tr("About Burin")).open(&mut open).collapsible(false).resizable(false).show_fitting(ctx, |ui| {
            // The version, then how the 3D view is drawn.
            let drawing = crate::ui::startup::drawing_name(&crate::ui::startup::graphics_line(), crate::platform::WEB);
            ui.label(RichText::new(tf!("Burin {} ({})", env!("CARGO_PKG_VERSION"), drawing)).strong().size(16.0));
            ui.label(crate::i18n::tr("Design, model and cut for CNC carving."));
            ui.label(RichText::new(crate::i18n::tr("Free software under the GNU GPL, version 3 or later.")).color(theme::MUTED()));
            ui.hyperlink_to("burin.cc", "https://burin.cc");
            ui.add_space(4.0);
            ui.label(crate::i18n::tr("Check every machine file in a simulator or above the material before cutting."));
            ui.add_space(4.0);
            font_licences(ui);
        });
        self.about_open = open;
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = true;
        dialog::tool_window(ctx, tr("Help Contents"), "help-contents", &mut open)
            .resizable(true)
            .default_size([660.0, 380.0])
            .show_fitting(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(200.0);
                        for (i, page) in PAGES.iter().enumerate() {
                            if ui.selectable_label(self.page == i, page.shown().0).clicked() {
                                self.page = i;
                            }
                        }
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        let (title, text) = PAGES[self.page.min(PAGES.len() - 1)].shown();
                        ui.heading(title);
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            ui.label(text);
                        });
                    });
                });
            });
        self.open = open;
    }
}

/// Where Burin's fonts come from and their licences, which must go with them.
fn font_licences(ui: &mut egui::Ui) {
    ui.collapsing(crate::i18n::tr("Licences of the fonts"), |ui| {
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for text in [
                include_str!("../../assets/fonts/single-line/LICENCES.txt"),
                include_str!("../../assets/fonts/HERSHEY-NOTICE.txt"),
                include_str!("../../assets/fonts/NOTO-OFL.txt"),
            ] {
                ui.label(RichText::new(text).monospace().size(10.0));
                ui.separator();
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::PAGES;

    #[test]
    fn every_help_page_is_written_in_every_language() {
        for text in PAGES.iter().flat_map(|page| [page.title, page.text]) {
            assert!(!text.trim().is_empty() && !text.contains("  "), "a line break left spaces in {text}");
            assert_eq!(crate::i18n::missing_in(text), [""; 0], "{text}");
        }
    }
}
