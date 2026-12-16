//! The screens the program can open on with `--open <name>`, for pictures of it (the
//! `--screenshot` checks, the documentation) and for tests: each sets up a job and the panels
//! as that screen shows them.
//!
//! Nobody reaches these from the program itself, so the `unwrap`s here are fine: a screen that
//! can't be set up should stop there and say so, rather than give a picture of something else.

#![allow(clippy::expect_used, clippy::unwrap_used, reason = "see above")]

use crate::ui::app::App;

mod dialogs;
mod drawing;
mod job;
mod machines;
mod model;
mod samples;
mod sheets;
#[cfg(test)]
mod tests;
mod toolpaths;

// The tests of other files draw with these.
#[cfg(test)]
pub(in crate::ui) use samples::{invented_picture, tab_demo};

/// A screen's name, and the function that sets it up.
type Screen = (&'static str, fn(&mut App));

/// Every screen `--open` knows.
const SCREENS: &[Screen] = &[
    // Shapes drawn, edited, moved and measured on the 2D drawing.
    ("job", drawing::job),
    ("drawing", drawing::drawing),
    ("measure", drawing::measure),
    ("inspect", drawing::inspect),
    ("circle", drawing::circle),
    ("picturehandles", drawing::picturehandles),
    ("spelling", drawing::spelling),
    ("turnedbox", drawing::turnedbox),
    ("gridspacing", drawing::gridspacing),
    ("railpairs", drawing::railpairs),
    ("railsweep", drawing::railsweep),
    ("kerning", drawing::kerning),
    ("upright", drawing::upright),
    ("textfit", drawing::textfit),
    ("fonts", drawing::fonts),
    ("fonts-symbols", drawing::fonts_symbols),
    ("missing-fonts", drawing::missing_fonts),
    ("fonts-single-line", drawing::fonts_single_line),
    ("single-line-sheet", drawing::single_line_sheet),
    ("trim_before", drawing::trim_before),
    ("trim_after", drawing::trim_after),
    ("tee_before", drawing::tee_before),
    ("tee_after", drawing::tee_after),
    ("sweep", drawing::sweep),
    ("editcircle", drawing::editcircle),
    ("editpolygon", drawing::editpolygon),
    ("editturnedtext", drawing::edit_turned_text),
    ("trace", drawing::trace),
    ("traced", drawing::traced),
    ("distort", drawing::distort),
    ("distorted", drawing::distorted),
    ("grid", drawing::grid),
    ("grid3d", drawing::grid3d),
    ("sketch", drawing::sketch),
    ("similar", drawing::similar),
    ("rules", drawing::rules),
    ("paths2d", drawing::paths2d),
    ("move", drawing::move_screen),
    ("align", drawing::align),
    ("array", drawing::array),
    ("lines", drawing::lines),
    ("validate", drawing::validate),
    ("dimension", drawing::dimension),
    ("handles", drawing::handles),
    ("dimension-handles", drawing::dimension_handles),
    ("text-on-curve", drawing::text_on_curve),
    ("code", drawing::code),
    ("code-narrow", drawing::code_narrow),
    ("code-bars", drawing::code_bars),
    ("code-wrong", drawing::code_wrong),
    ("code-contact", drawing::code_contact),
    ("code-remarks", drawing::code_remarks),
    ("code-copies", drawing::code_copies),
    ("code-list", drawing::code_list),
    ("code-search", drawing::code_search),
    ("rotate", drawing::rotate),
    ("pencil", drawing::pencil),
    ("anchors", drawing::anchors),
    ("smooth_shapes", drawing::smooth_shapes),
    ("smooth_part", drawing::smooth_part),
    ("smoothed", drawing::smoothed),
    ("shapeform", drawing::shapeform),
    ("shape-handles", drawing::shape_handles),
    ("varshape", drawing::varshape),
    ("varcopy", drawing::varcopy),
    ("anglearc", drawing::anglearc),
    ("sketchcard", drawing::sketchcard),
    ("guideprops", drawing::guideprops),
    // The 3D model, its components, textures and the carved preview.
    ("smooth", model::smooth),
    ("modelimport", model::modelimport),
    ("boardpicture", model::boardpicture),
    ("replacebelow", model::replacebelow),
    ("modeltrim", model::modeltrim),
    ("extrude", model::extrude),
    ("draw-in-3d", model::draw_in_3d),
    ("model-levels", model::model_levels),
    ("extrudecomp", model::extrudecomp),
    ("emboss", model::emboss),
    ("sculpt", model::sculpt),
    ("relief", model::relief),
    ("relief3d", model::relief3d),
    ("flute", model::flute),
    ("chamfer", model::chamfer),
    ("thread", model::thread),
    ("photo", model::photo),
    ("photo3d", model::photo3d),
    ("painted3d", model::painted3d),
    ("plies3d", model::plies3d),
    ("lithophane3d", model::lithophane3d),
    ("engraving", model::engraving),
    ("engraving3d", model::engraving3d),
    ("moulding", model::moulding),
    ("sharp3d", model::sharp3d),
    ("sharp3dfar", model::sharp3dfar),
    ("toodeep", model::toodeep),
    ("model", model::model),
    ("drawmoves", model::drawmoves),
    ("wavetexture", model::wavetexture),
    ("texture", model::texture),
    ("zeroplane", model::zeroplane),
    ("tiled", model::tiled),
    ("stacked", model::stacked),
    ("turnspin", model::turnspin),
    ("distortcomp", model::distortcomp),
    ("draftmodel", model::draftmodel),
    ("slicemodel", model::slicemodel),
    ("offsetmodel", model::offsetmodel),
    ("splitcomp", model::splitcomp),
    ("texturesum", model::texturesum),
    ("shadows", model::shadows),
    ("tabs", model::tabs),
    ("tabs-before", model::tabs_before),
    ("carved", model::carved),
    // Toolpath settings and their lists.
    ("adaptive", toolpaths::adaptive),
    ("restpocket", toolpaths::restpocket),
    ("pocketchain", toolpaths::pocketchain),
    ("profile", toolpaths::profile),
    ("op-shapes", toolpaths::op_shapes),
    ("3d", toolpaths::screen_3d),
    ("cut", toolpaths::cut),
    ("allowance", toolpaths::allowance),
    ("progress", toolpaths::progress),
    ("toolrates", toolpaths::toolrates),
    ("ramp", toolpaths::ramp),
    ("leads", toolpaths::leads),
    ("order", toolpaths::order),
    ("startat", toolpaths::startat),
    ("corners", toolpaths::corners),
    ("handtabs", toolpaths::handtabs),
    ("pocketraster", toolpaths::pocketraster),
    ("pocketadaptive", toolpaths::pocketadaptive),
    ("drillpeck", toolpaths::drillpeck),
    ("engravefill", toolpaths::engravefill),
    ("passes", toolpaths::passes),
    ("selector", toolpaths::selector),
    ("through", toolpaths::through),
    ("pieces", toolpaths::pieces),
    ("savepiece", toolpaths::savepiece),
    ("checks", toolpaths::checks),
    ("joins", toolpaths::joins),
    ("missinglayers", toolpaths::missinglayers),
    ("tpgroups", toolpaths::tpgroups),
    ("toolpatharray", toolpaths::toolpatharray),
    ("finishchain", toolpaths::finishchain),
    ("inlay", toolpaths::inlay),
    ("merge", toolpaths::merge),
    ("grouped", toolpaths::grouped),
    // Job setup: material, zero, faces, no-go areas.
    ("origin", job::origin),
    ("origin_set", job::origin_set),
    ("millimetres", job::millimetres),
    ("board", job::board),
    ("boardmaterial", job::boardmaterial),
    ("boardalert", job::boardalert),
    ("zero", job::zero),
    ("material-changed", job::material_changed),
    ("plates", job::plates),
    ("boxmaker", job::boxmaker),
    ("makers", job::makers),
    ("butterflykeys", job::butterflykeys),
    ("allsides", job::allsides),
    ("multisided", job::multisided),
    ("bottomside", job::bottomside),
    ("nogo", job::nogo),
    // Sheets, pieces and nesting.
    ("nestshape", sheets::nestshape),
    ("nestfill", sheets::nestfill),
    ("nestoutline", sheets::nestoutline),
    ("partinpart", sheets::partinpart),
    ("nestturn", sheets::nestturn),
    ("nestsheets", sheets::nestsheets),
    ("sheets", sheets::sheets),
    ("piece", sheets::piece),
    // Tools, machines, post processors, templates and the command palette.
    ("tools", machines::tools),
    ("plaque", machines::plaque),
    ("coaster", machines::coaster),
    ("box", machines::box_screen),
    ("palette", machines::palette),
    ("toolgroups", machines::toolgroups),
    ("modeling", machines::modeling),
    ("clipart", machines::clipart),
    ("layers", machines::layers),
    ("material", machines::material),
    ("pocket", machines::pocket),
    ("vcarve", machines::vcarve),
    ("vcarveflats", machines::vcarveflats),
    ("texturecut", machines::texturecut),
    ("rough", machines::rough),
    ("finish", machines::finish),
    ("drill", machines::drill),
    ("engrave", machines::engrave),
    ("save", machines::save),
    ("machining", machines::machining),
    ("posts", machines::posts),
    ("machines", machines::machines),
    ("savemachine", machines::savemachine),
    ("machinesetup", machines::machinesetup),
    ("machinesetup2", machines::machinesetup2),
    ("postlib", machines::postlib),
    // Files, preferences, help and the other dialogs.
    ("unsaved", dialogs::unsaved),
    ("import", dialogs::import),
    ("importdrill", dialogs::importdrill),
    ("preferences", dialogs::preferences),
    ("backups", dialogs::backups),
    ("feedback", dialogs::feedback),
    ("crashes", dialogs::crashes),
    ("lasttime", dialogs::lasttime),
    ("support", dialogs::support),
    ("variables", dialogs::variables),
    ("printsetup", dialogs::printsetup),
    ("help", dialogs::help),
    ("sample3d", model::sample3d),
];

/// The name of every screen.
#[cfg(test)]
pub(super) fn names() -> impl Iterator<Item = &'static str> {
    SCREENS.iter().map(|(name, _)| *name)
}

/// Opens one of the known screens, for checking the look against the pictures.
pub(super) fn open_state(app: &mut App, state: &str) {
    // The numbers below are in inches; only this one shows a new job as it really starts.
    app.files.metric_by_default = state == "millimetres";
    app.machining.background_recalc = false;
    // The pictures show a toolpath just made in the 3D view, as when the person ticks the option.
    app.machining.auto_open_3d = true;
    app.model3d.view.surface.in_background = false;
    if state.starts_with("file:") {
        model::open_carved_job(app, state);
        return;
    }
    if let Some((_, open)) = SCREENS.iter().find(|(name, _)| *name == state) {
        open(app);
    }
}
