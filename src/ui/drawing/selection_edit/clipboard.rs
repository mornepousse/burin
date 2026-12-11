//! Copying the selected shapes and pasting them back.

use crate::geom::Path;
use crate::project::{Prim, Units};
use crate::ui::app::*;

impl Clipboard {
    /// Keeps the selected shapes for pasting, and puts them on the computer's clipboard too, as an
    /// SVG drawing at their real size. Two reasons: on a computer the window library only passes
    /// Ctrl+V on when that clipboard holds text, so with nothing there pasting did nothing (the
    /// person's report); and the shapes can then be pasted into a drawing program. Burin's own.
    pub(in crate::ui) fn copy_selected(&mut self, work: &Work) {
        self.shapes = work.chosen_vectors().cloned().collect();
        if self.shapes.is_empty() {
            return;
        }
        let paths: Vec<Path> = self.shapes.iter().flat_map(|v| v.paths.iter().cloned()).collect();
        let unit = if work.doc.job.units == Units::Mm { "mm" } else { "in" };
        let svg = crate::export::svg_text(&paths, work.doc.job.width, work.doc.job.height, unit);
        self.text_sent = Some(svg.clone());
        self.text_out = Some(svg);
    }

    /// Ctrl+V with what the computer's clipboard holds: an SVG drawing another program put there
    /// comes in as shapes, selected, where it was drawn; anything else (Burin's own copy, other
    /// text, a picture, nothing) pastes the shapes Burin copied.
    pub(in crate::ui) fn paste_from(&mut self, work: &mut Work, layout: &mut WindowLayout, text: Option<String>) {
        let foreign_svg = text.filter(|t| Some(t) != self.text_sent.as_ref() && t.contains("<svg"));
        let Some(svg) = foreign_svg else {
            self.paste(work);
            return;
        };
        let per_inch = if work.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
        match crate::import::svg::read(&svg, per_inch) {
            Ok(d) if !d.objects.is_empty() => {
                work.checkpoint();
                work.selection.shapes.clear();
                for paths in d.objects {
                    let id = work.doc.add_vector(paths, Prim::Free);
                    work.selection.shapes.push(id);
                }
                layout.view3d = false;
                work.selection.handles_on = Some(work.selection.shapes.clone());
                work.notices.status = tn!(
                    work.selection.shapes.len(),
                    "Pasted {} shape from the clipboard's drawing.",
                    "Pasted {} shapes from the clipboard's drawing.",
                    work.selection.shapes.len()
                );
                if let Some(left) = d.left_out.sentence() {
                    work.notices.status += &format!(" {left}");
                }
            }
            _ => self.paste(work),
        }
    }

    pub(in crate::ui) fn paste(&mut self, work: &mut Work) {
        if self.shapes.is_empty() {
            return;
        }
        work.checkpoint();
        // The copy goes exactly where the original is, to be moved from there by a known
        // distance (the person's way: copy, paste, move in relative).
        let items = self.shapes.clone();
        work.selection.shapes.clear();
        let mut pairs = Vec::new();
        for mut v in items {
            let original = v.id;
            v.id = work.doc.new_id();
            pairs.push((original, v.id));
            v.layer = work.doc.active_layer;
            // Pasted onto the sheet and side showing, wherever it was copied from.
            v.sheet = work.doc.active_sheet;
            v.face = work.doc.active_face;
            work.selection.shapes.push(v.id);
            work.doc.vectors.push(v);
        }
        let pasted = work.selection.shapes.clone();
        work.doc.pieces_mut().sort_out_copies(&pasted);
        work.doc.join_copies_to_toolpaths(&pairs);
        // The copy comes selected with its handles showing, ready to be moved or sized, as the
        // second click on a shape gives (seen by the person).
        work.selection.handles_on = Some(work.selection.shapes.clone());
    }
}
