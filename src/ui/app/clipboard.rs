//! `Clipboard`: copy and paste.

use super::{WindowLayout, Work};
use crate::geom::Path;
use crate::project::{Prim, Units, Vector};

/// Copy and paste: the shapes copied, and what goes to the computer's own clipboard so that other
/// programs can paste them too.
#[derive(Default)]
pub(in crate::ui) struct Clipboard {
    /// The shapes last copied or cut.
    shapes: Vec<Vector>,
    /// Text for the computer's clipboard, put there at the end of the frame (`ui/mod.rs`): the copied
    /// shapes as an SVG drawing. Without text there, the window library drops Ctrl+V altogether.
    text_out: Option<String>,
    /// What Burin last put on the computer's clipboard, to tell its own copy from another program's.
    text_sent: Option<String>,
}

impl Clipboard {
    /// How many shapes wait to be pasted.
    pub(in crate::ui) fn held(&self) -> usize {
        self.shapes.len()
    }

    /// What to put on the computer's clipboard, once.
    pub(in crate::ui) fn take_text_out(&mut self) -> Option<String> {
        self.text_out.take()
    }

    /// What Burin last put on the computer's clipboard.
    #[cfg(test)]
    pub(in crate::ui) fn text_sent(&self) -> Option<&str> {
        self.text_sent.as_deref()
    }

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
        let svg = crate::export::svg_text(&paths, work.doc.job.width(), work.doc.job.height(), unit);
        self.text_sent = Some(svg.clone());
        self.text_out = Some(svg);
    }

    /// Ctrl+V with what the computer's clipboard holds: an SVG drawing another program put there
    /// comes in as shapes, selected, where it was drawn; anything else (Burin's own copy, other
    /// text, a picture, nothing) pastes the shapes Burin copied.
    pub(in crate::ui) fn paste_from(&self, work: &mut Work, layout: &mut WindowLayout, text: Option<String>) {
        let foreign_svg = text.filter(|t| Some(t) != self.text_sent.as_ref() && t.contains("<svg"));
        let Some(svg) = foreign_svg else {
            self.paste(work);
            return;
        };
        let per_inch = if work.doc.job.units == Units::Mm { 25.4 } else { 1.0 };
        match crate::import::svg::read(&svg, per_inch) {
            Ok(mut d) if !d.objects.is_empty() => {
                // Texts are written only by an import.
                d.left_out.add_some(crate::import::LeftOut::Text, d.texts.len());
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

    pub(in crate::ui) fn paste(&self, work: &mut Work) {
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
            let original = v.id();
            work.doc.renumber(&mut v);
            pairs.push((original, v.id()));
            // Each shape stays on its own layer (the person's report: a selection over several
            // layers came back on one). A layer gone or locked since the copy gives the active one.
            let kept = work.doc.layers.get(v.layer).is_some_and(|l| !l.locked);
            if !kept {
                v.layer = work.doc.active_layer;
            }
            // Pasted onto the sheet and side showing, wherever it was copied from.
            v.sheet = work.doc.active_sheet;
            v.face = work.doc.active_face;
            work.selection.shapes.push(v.id());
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
