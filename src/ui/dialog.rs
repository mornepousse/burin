//! The two window shapes most of the program's dialogs share, so a window is not built by hand each time.
//!
//! Each function returns an `egui::Window` already set up; the caller adds what is specific to its
//! window (`default_width`, `resizable(true)`…) and ends with `.show(ctx, |ui| …)` as before, so what
//! the body returns and how the caller reads the result stay in the caller's hands.
//!
//! - [`modal`]: a question the person must answer now ("this cuts through the material, go on?").
//!   Fixed in the middle of the screen, cannot be moved or resized, has no close button and no id
//!   of its own: the caller owns the state that says whether it is shown.
//! - [`tool_window`]: a window that stays open beside the work (a form with Apply and Close). Opens in
//!   the middle of the screen, can be moved, remembers where the person put it (that is what its id
//!   is for), and closes with its title-bar button through the `open` flag.
//! - [`tool_window_at`]: the same, but first shown at a given spot (beside the properties card, near a
//!   corner) instead of the middle.
//!
//! The id is hashed from the text given (`egui::Id::unique` is a stable hash, not a fresh id), so the
//! same text keeps a window's remembered position and focus from one frame and one run to the next.
//! Never change an id text without meaning to forget the window's position.
//!
//! Windows that fit neither shape (no title bar, fixed size, no id of their own) stay hand-written.
//!
//! Every window is shown with [`FitsTheScreen::show_fitting`]: a window taller than the screen
//! scrolls, so that in a small browser window or on a small screen a long window's bottom (and its
//! buttons) is never out of reach. A window that fits is shown as it always was.

use egui::{Align2, Context, InnerResponse, IntoAtoms, Pos2, ScrollArea, Ui, Window};

/// The room left free above and below a window as tall as the screen, and for its title bar, in points.
const ROOM_AROUND: f32 = 16.0;
const TITLE_BAR: f32 = 40.0;
/// The least height a window's content is given, however small the screen, in points.
const LEAST_HEIGHT: f32 = 120.0;

/// A window shown no taller than the screen.
pub(super) trait FitsTheScreen {
    /// Shows the window as `show` does, its content scrolling when taller than the screen.
    fn show_fitting<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<Option<R>>>;
}

impl FitsTheScreen for Window<'_> {
    fn show_fitting<R>(self, ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<InnerResponse<Option<R>>> {
        let most = (ctx.content_rect().height() - 2.0 * ROOM_AROUND - TITLE_BAR).max(LEAST_HEIGHT);
        self.show(ctx, |ui| {
            // Shown as it always was while it fits; only a window found taller than the screen
            // scrolls, from the next frame on, and goes back once its content fits again.
            let key = ui.scope_id().with("too-tall");
            let too_tall = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
            let (inner, height) = if too_tall {
                // As tall as the screen allows, so the window grows to it instead of keeping its first height.
                let out =
                    ScrollArea::vertical().id_salt("fits-the-screen").max_height(most).min_scrolled_height(most).show(ui, add_contents);
                (out.inner, out.content_size.y)
            } else {
                let out = ui.scope(add_contents);
                (out.inner, out.response.rect.height())
            };
            if (height > most) != too_tall {
                ui.data_mut(|d| d.insert_temp(key, height > most));
                ui.ctx().request_repaint();
            }
            inner
        })
    }
}

/// A question window: centred on the screen, fixed, no close button. Shown only while the caller draws it.
pub(super) fn modal<'a>(title: impl IntoAtoms<'a>) -> Window<'a> {
    Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
}

/// A movable form, first shown in the middle of the screen. Not resizable: add `.resizable(true)` for one
/// whose content grows, and `.default_width(..)` for one that needs a set width.
pub(super) fn tool_window<'a>(ctx: &Context, title: impl IntoAtoms<'a>, id: &str, open: &'a mut bool) -> Window<'a> {
    tool_window_at(title, id, open, Align2::CENTER_CENTER, ctx.content_rect().center())
}

/// A movable form, first shown with its `pivot` corner at `pos`. Not resizable, like [`tool_window`].
pub(super) fn tool_window_at<'a>(title: impl IntoAtoms<'a>, id: &str, open: &'a mut bool, pivot: Align2, pos: Pos2) -> Window<'a> {
    Window::new(title).id(egui::Id::unique(id)).open(open).collapsible(false).resizable(false).pivot(pivot).default_pos(pos)
}
