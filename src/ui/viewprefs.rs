//! The 3D view's choices that are kept from one session to the next: `3dViewDrawOrigin` and `3dViewDrawMaterialBlock`, both off at
//! first, and `3dViewShadedBackgroundStyle`, on at first. Light Follows Viewer isn't
//! among them: each session starts with it off.

use crate::app::settings_file;

const FILE: &str = "view3d.txt";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewPrefs {
    pub draw_origin: bool,
    pub draw_block: bool,
    pub shaded_background: bool,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        ViewPrefs { draw_origin: false, draw_block: false, shaded_background: true }
    }
}

pub fn from_text(text: &str) -> ViewPrefs {
    let mut p = ViewPrefs::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let on = value.trim() == "yes";
        match key.trim() {
            "draw_origin" => p.draw_origin = on,
            "draw_block" => p.draw_block = on,
            "shaded_background" => p.shaded_background = on,
            _ => {}
        }
    }
    p
}

pub fn to_text(p: ViewPrefs) -> String {
    let word = |b: bool| if b { "yes" } else { "no" };
    format!("draw_origin={}\ndraw_block={}\nshaded_background={}\n", word(p.draw_origin), word(p.draw_block), word(p.shaded_background))
}

pub fn load() -> ViewPrefs {
    if cfg!(test) {
        return ViewPrefs::default();
    }
    settings_file(FILE).and_then(|f| crate::platform::read_to_string(f).ok()).map_or_else(ViewPrefs::default, |t| from_text(&t))
}

pub fn save(p: ViewPrefs) {
    if cfg!(test) {
        return;
    }
    if let Some(file) = settings_file(FILE) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::platform::write(file, to_text(p));
    }
}

/// What the views show of toolpaths, the block and the model.
pub struct ShownState {
    pub guides: bool,
    pub vectors: bool,
    pub toolpaths: bool,
    pub model2d: bool,
    pub tool: bool,
    /// How toolpaths are drawn: each kind of move can be shown or not, and 2D previews filled.
    pub plunges: bool,
    pub retracts: bool,
    pub joins: bool,
    /// The main light turns with the view. Off at the start.
    pub light_follows_viewer: bool,
    /// Higher parts cast shadows in the 3D view. Off at the start.
    pub shadows: bool,
    /// Draw Modeling Plane, on at first and not kept.
    pub modeling_plane: bool,
    pub solid_previews: bool,
    pub shaded_background: bool,
    pub origin: bool,
    pub block: bool,
    pub rapids: bool,
}

impl Default for ShownState {
    fn default() -> Self {
        ShownState {
            guides: true,
            vectors: true,
            toolpaths: true,
            model2d: false,
            tool: true,
            plunges: true,
            retracts: true,
            joins: true,
            light_follows_viewer: false,
            shadows: false,
            modeling_plane: true,
            solid_previews: false,
            shaded_background: crate::viewprefs::load().shaded_background,
            origin: crate::viewprefs::load().draw_origin,
            block: crate::viewprefs::load().draw_block,
            rapids: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_choices_are_written_and_read_back() {
        let p = ViewPrefs { draw_origin: true, draw_block: false, shaded_background: false };
        assert_eq!(from_text(&to_text(p)), p);
        assert_eq!(from_text(""), ViewPrefs::default(), "at the start: no origin, no block, shaded");
        assert_eq!(from_text("draw_block=yes\nsomething=else"), ViewPrefs { draw_block: true, ..ViewPrefs::default() });
    }
}
