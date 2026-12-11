//! Copying the selected shapes and pasting them back.

use crate::geom::Path;
use crate::project::{Prim, Units};
use crate::ui::app::*;

impl App {
    /// Keeps the selected shapes for pasting, and puts them on the computer's clipboard too, as an
    /// SVG drawing at their real size. Two reasons: on a computer the window library only passes
    /// Ctrl+V on when that clipboard holds text, so with nothing there pasting did nothing (the
    /// person's report); and the shapes can then be pasted into a drawing program. Burin's own.
    pub(crate) fn copy_selected(&mut self) {
        self.clipboard.shapes = self.work.chosen_vectors().cloned().collect();
        if self.clipboard.shapes.is_empty() {
            return;
        }
        let paths: Vec<Path> = self.clipboard.shapes.iter().flat_map(|v| v.paths.iter().cloned()).collect();
        let unit = if self.work.doc.job.units == Units::Mm { "mm" } else { "in" };
        let svg = crate::export::svg_text(&paths, self.work.doc.job.width, self.work.doc.job.height, unit);
        self.clipboard.text_sent = Some(svg.clone());
        self.clipboard.text_out = Some(svg);
    }

    /// Ctrl+V with what the computer's clipboard holds: an SVG drawing another program put there
    /// comes in as shapes, selected, where it was drawn; anything else (Burin's own copy, other
    /// text, a picture, nothing) pastes the shapes Burin copied.
    pub(crate) fn paste_from(&mut self, text: Option<String>) {
        let foreign_svg = text.filter(|t| Some(t) != self.clipboard.text_sent.as_ref() && t.contains("<svg"));
        let Some(svg) = foreign_svg else {
            self.paste();
            return;
        };
        let per_inch = if self.work.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
        match crate::import::svg::read(&svg, per_inch) {
            Ok(d) if !d.objects.is_empty() => {
                self.work.checkpoint();
                self.work.selection.shapes.clear();
                for paths in d.objects {
                    let id = self.work.doc.add_vector(paths, Prim::Free);
                    self.work.selection.shapes.push(id);
                }
                self.layout.view3d = false;
                self.work.selection.handles_on = Some(self.work.selection.shapes.clone());
                self.work.notices.status = tn!(
                    self.work.selection.shapes.len(),
                    "Pasted {} shape from the clipboard's drawing.",
                    "Pasted {} shapes from the clipboard's drawing.",
                    self.work.selection.shapes.len()
                );
                if let Some(left) = d.left_out.sentence() {
                    self.work.notices.status += &format!(" {left}");
                }
            }
            _ => self.paste(),
        }
    }

    pub(crate) fn paste(&mut self) {
        if self.clipboard.shapes.is_empty() {
            return;
        }
        self.work.checkpoint();
        // The copy goes exactly where the original is, to be moved from there by a known
        // distance (the person's way: copy, paste, move in relative).
        let items = self.clipboard.shapes.clone();
        self.work.selection.shapes.clear();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id;
            v.id = self.work.doc.new_id();
            pairs.push((original, v.id));
            v.layer = self.work.doc.active_layer;
            // Pasted onto the sheet and side showing, wherever it was copied from.
            v.sheet = self.work.doc.active_sheet;
            v.face = self.work.doc.active_face;
            self.work.selection.shapes.push(v.id);
            self.work.doc.vectors.push(v);
        }
        let pasted = self.work.selection.shapes.clone();
        self.work.doc.pieces_mut().sort_out_copies(&pasted);
        self.work.doc.join_copies_to_toolpaths(&pairs);
        // The copy comes selected with its handles showing, ready to be moved or sized, as the
        // second click on a shape gives (seen by the person).
        self.work.selection.handles_on = Some(self.work.selection.shapes.clone());
    }
}
