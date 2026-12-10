//! The 3D view's choices that are kept from one session to the next. Light Follows Viewer isn't
//! among them: each session starts with it off.

/// The file the 3D view's choices are kept in, among the settings.
const VIEW_PREFS_FILE: &str = "view3d.txt";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ViewPrefs {
    pub draw_origin: bool,
    pub draw_block: bool,
    pub shaded_background: bool,
    /// Without perspective.
    pub flat: bool,
    /// The drawing shows in the 3D view, and is worked on there.
    pub drawing3d: bool,
    /// The line at the foot of the 3D view that says what the mouse does.
    pub live_help: bool,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        ViewPrefs { draw_origin: false, draw_block: false, shaded_background: true, flat: false, drawing3d: false, live_help: true }
    }
}

/// What the views show of toolpaths, the block and the model.
pub(crate) struct ShownState {
    pub guides: bool,
    pub vectors: bool,
    pub pictures: bool,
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
    /// The list of layers leaves out those that hold nothing.
    pub full_layers_only: bool,
    /// The 3D view without perspective.
    pub flat: bool,
    /// The drawing shows in the 3D view, and is worked on there.
    pub drawing3d: bool,
    /// The line at the foot of the 3D view that says what the mouse does.
    pub live_help: bool,
}

impl Default for ShownState {
    fn default() -> Self {
        ShownState {
            full_layers_only: false,
            flat: crate::ui::model::viewprefs::load().flat,
            drawing3d: crate::ui::model::viewprefs::load().drawing3d,
            live_help: crate::ui::model::viewprefs::load().live_help,
            guides: true,
            vectors: true,
            pictures: true,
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
            shaded_background: crate::ui::model::viewprefs::load().shaded_background,
            origin: crate::ui::model::viewprefs::load().draw_origin,
            block: crate::ui::model::viewprefs::load().draw_block,
            rapids: true,
        }
    }
}

fn from_text(text: &str) -> ViewPrefs {
    let mut p = ViewPrefs::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let on = value.trim() == "yes";
        match key.trim() {
            "draw_origin" => p.draw_origin = on,
            "draw_block" => p.draw_block = on,
            "shaded_background" => p.shaded_background = on,
            "flat" => p.flat = on,
            "drawing3d" => p.drawing3d = on,
            "live_help" => p.live_help = on,
            _ => {}
        }
    }
    p
}

fn to_text(p: ViewPrefs) -> String {
    let word = |b: bool| if b { "yes" } else { "no" };
    [
        ("draw_origin", p.draw_origin),
        ("draw_block", p.draw_block),
        ("shaded_background", p.shaded_background),
        ("flat", p.flat),
        ("drawing3d", p.drawing3d),
        ("live_help", p.live_help),
    ]
    .map(|(name, on)| format!("{name}={}\n", word(on)))
    .concat()
}

fn load() -> ViewPrefs {
    crate::ui::settings::read(VIEW_PREFS_FILE).map_or_else(ViewPrefs::default, |t| from_text(&t))
}

pub(crate) fn save(p: ViewPrefs) {
    crate::ui::settings::write(VIEW_PREFS_FILE, to_text(p));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_choices_are_written_and_read_back() {
        let p = ViewPrefs { draw_origin: true, draw_block: false, shaded_background: false, flat: true, drawing3d: true, live_help: false };
        assert_eq!(from_text(&to_text(p)), p);
        assert_eq!(from_text(""), ViewPrefs::default(), "at the start: no origin, no block, shaded");
        assert_eq!(from_text("draw_block=yes\nsomething=else"), ViewPrefs { draw_block: true, ..ViewPrefs::default() });
    }
}
