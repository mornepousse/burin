//! The pictures on the job, listed below the layers: shown or hidden, found on the drawing, taken away.

use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::icon_button;
use crate::ui::icons::Icon;
use egui::Ui;

/// What to do with a picture of the list, once it is drawn.
#[derive(Clone, Copy)]
enum Wanted {
    Show(usize),
    Find(usize),
    Remove(usize),
}

impl App {
    /// Below the layers: each picture placed on the job, as a picture isn't on any layer.
    pub(super) fn pictures_section(&mut self, ui: &mut Ui) {
        if self.work.doc.bitmaps.is_empty() {
            return;
        }
        ui.add_space(8.0);
        ui.separator();
        crate::ui::small_caps(ui, tr("Pictures"));
        let mut wanted = None;
        for (i, b) in self.work.doc.bitmaps.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let eye = if b.visible { Icon::Eye } else { Icon::EyeOff };
                if icon_button(ui, eye, &tf!("Show or hide {}", b.name), true, false).clicked() {
                    wanted = Some(Wanted::Show(i));
                }
                if icon_button(ui, Icon::Select, &tf!("Find {} on the drawing", b.name), true, false).clicked() {
                    wanted = Some(Wanted::Find(i));
                }
                let room = (ui.available_width() - 26.0).max(40.0);
                ui.add_sized([room, 18.0], egui::Label::new(b.name.as_str()).truncate());
                if icon_button(ui, Icon::Delete, &tf!("Remove {}", b.name), true, false).clicked() {
                    wanted = Some(Wanted::Remove(i));
                }
            });
        }
        crate::ui::panels::note(ui, tr("A picture is behind the drawing, on no layer. Choose one to move, size or turn it."));
        if let Some(wanted) = wanted {
            self.do_wanted_of_picture(wanted);
        }
    }

    fn do_wanted_of_picture(&mut self, wanted: Wanted) {
        let (work, board) = (&mut self.work, &mut self.drawing);
        match wanted {
            Wanted::Show(i) => {
                work.checkpoint();
                work.doc.bitmaps[i].visible = !work.doc.bitmaps[i].visible;
                board.view2d.pictures_shown |= work.doc.bitmaps[i].visible;
                work.dirty = true;
            }
            Wanted::Find(i) => {
                work.doc.bitmaps[i].visible = true;
                board.view2d.pictures_shown = true;
                self.layout.view3d = false;
                work.selection.shapes.clear();
                work.selection.handles_on = None;
                board.in_hand.tool = crate::ui::app::Tool2::Select;
                (board.pictures.chosen, board.pictures.active) = (Some(i), i);
                if let Some(tall) = board.pictures.picture_tall(&work.doc, i) {
                    let corners = work.doc.bitmaps[i].corners(tall);
                    let lo = corners.iter().fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
                    let hi = corners.iter().fold([f64::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
                    let rect = board.view2d.camera.rect;
                    board.view2d.camera.fit_box(lo, hi, rect);
                }
                work.notices.status = tr("Drag its middle to move the picture, a corner to size it, the round handle to turn it.").into();
            }
            Wanted::Remove(i) => {
                work.checkpoint();
                work.doc.bitmaps.remove(i);
                (board.pictures.chosen, board.pictures.active) = (None, 0);
                work.dirty = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::pictures::Image;
    use std::sync::Arc;

    /// The person's report: after tracing, the picture couldn't be found, hidden or taken away. The
    /// traced outlines lie over it, so a click on the drawing chooses them, never the picture.
    #[test]
    fn a_picture_is_hidden_found_and_removed_from_the_list() {
        let mut a = App::for_tests();
        a.new_file();
        let white = Image { w: 4, h: 2, rgba: Arc::new(vec![255; 4 * 2 * 4]) };
        a.place_bitmap("plan.png".into(), "memory".into(), white);
        a.work.selection.shapes = vec![7];
        a.do_wanted_of_picture(Wanted::Show(0));
        assert!(!a.work.doc.bitmaps[0].visible, "hidden");
        a.do_wanted_of_picture(Wanted::Find(0));
        assert!(a.work.doc.bitmaps[0].visible && a.work.selection.shapes.is_empty(), "shown again and chosen");
        assert_eq!(a.drawing.pictures.chosen, Some(0));
        a.do_wanted_of_picture(Wanted::Remove(0));
        assert!(a.work.doc.bitmaps.is_empty() && a.drawing.pictures.chosen.is_none());
        a.do_undo();
        assert_eq!(a.work.doc.bitmaps.len(), 1, "taking it away can be undone");
    }
}
