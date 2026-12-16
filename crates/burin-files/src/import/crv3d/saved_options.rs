//! How a saved toolpath was set up.

use super::settings::Setting;

/// How a toolpath was set up, as far as this program can do the same. What the file leaves out is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedOptions {
    pub climb: Option<bool>,
    pub tabs: bool,
    pub tab_length: Option<f64>,
    pub tab_thickness: Option<f64>,
    pub tab_count: Option<usize>,
    pub ramp: bool,
    /// 0 a straight slope, 1 zig-zag, 2 spiral.
    pub ramp_kind: Option<u32>,
    pub ramp_distance: Option<f64>,
    pub ramp_by_angle: bool,
    pub ramp_angle: Option<f64>,
    /// The longest a ramp set by its angle may be.
    pub ramp_angle_limit: Option<f64>,
    pub ramp_on_lead: bool,
    pub lead: bool,
    pub lead_circular: bool,
    pub lead_length: Option<f64>,
    pub lead_angle: Option<f64>,
    pub lead_radius: Option<f64>,
    pub lead_out: bool,
    pub overcut: Option<f64>,
    pub last_pass: bool,
    pub last_allowance: Option<f64>,
    pub last_reverse: bool,
    pub sharp_corners: bool,
    pub keep_starts: bool,
    /// Which point of a shape's box the start was moved nearest to, if one was chosen.
    pub nearest_start: Option<u32>,
    pub peck: bool,
    pub retract_gap: Option<f64>,
    pub raster: bool,
    pub raster_angle: Option<f64>,
    /// 0 no outline pass, 1 first, 2 last.
    pub profile_pass: Option<u32>,
    pub raster_allowance: Option<f64>,
    /// A second set of raster rows at the angle + 90 degrees.
    pub raster_second: bool,
    /// What's left for the last pass, if it was asked for.
    pub last_thickness: Option<f64>,
    pub keep_exact: bool,
    pub zigzag_open: bool,
    /// A pocket cleared with a second tool, which makes a toolpath of its own.
    pub area_clear: bool,
    /// The ways of ordering the shapes that were ticked: 10 order of selection, 0 left to right,
    /// 2 bottom to top, 6 grid, 8 shortest path.
    pub sequence: Vec<u32>,
    pub selection_order: bool,
    /// The flat bottom of a V-carve, when it has one.
    pub flat_depth: Option<f64>,
    /// Made in a way this program can't do again: an inlay, a nose cone, engraved or fluted.
    pub special: bool,
}

/// The settings of one toolpath in a file, asked for by name and by what they hold.
struct SettingReader<'a> {
    settings: &'a [(String, Setting)],
    /// The kind of toolpath the file calls it. The settings of a neighbouring toolpath can be in
    /// reach, so only the names of its own kind count.
    kind: &'a str,
}

impl<'a> SettingReader<'a> {
    fn get(&self, name: &str) -> Option<&'a Setting> {
        self.settings.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }

    fn flag(&self, name: &str) -> bool {
        matches!(self.get(name), Some(Setting::Flag(true)))
    }

    fn num(&self, name: &str) -> Option<f64> {
        match self.get(name) {
            Some(Setting::Number(v)) => Some(*v),
            _ => None,
        }
    }

    fn whole(&self, name: &str) -> Option<u32> {
        match self.get(name) {
            Some(Setting::Whole(v)) => Some(*v),
            _ => None,
        }
    }

    fn text(&self, name: &str) -> Option<&'a str> {
        match self.get(name) {
            Some(Setting::Text(t)) => Some(t.as_str()),
            _ => None,
        }
    }

    fn is_pocket(&self) -> bool {
        self.kind == "Pocket"
    }
}

/// The ways of ordering shapes in a setting such as "V1|3|0|2|6|": a version, how many, then each.
pub(super) fn sequence_list(text: &str) -> Vec<u32> {
    let mut parts = text.split('|');
    if parts.next() != Some("V1") {
        return Vec::new();
    }
    let Some(count) = parts.next().and_then(|n| n.parse::<usize>().ok()) else { return Vec::new() };
    // Codes above the last known one are ignored.
    parts.take(count).filter_map(|p| p.parse().ok()).filter(|code| *code <= 10).collect()
}

pub(super) fn read_options(settings: &[(String, Setting)], kind: &str) -> SavedOptions {
    let r = SettingReader { settings, kind };
    let mut o = SavedOptions::default();
    read_cut_style_and_tabs(&r, &mut o);
    read_ramping(&r, &mut o);
    read_leads(&r, &mut o);
    read_last_pass(&r, &mut o);
    read_start_and_order(&r, &mut o);
    read_pocket_and_drill(&r, &mut o);
    read_special(&r, &mut o);
    o
}

/// Reads the cut direction, the tabs, the corners and the stepdown.
fn read_cut_style_and_tabs(r: &SettingReader, o: &mut SavedOptions) {
    // Checked on the jobs' own moves: 0 turns the way a climb cut does, 1 the other way.
    o.climb = r.whole(if r.is_pocket() { "_pkpdCutDirection" } else { "_ppdCutDirection" }).map(|d| d == 0);
    o.tabs = r.flag("_ppdUseTabs");
    o.tab_length = r.num("_ppdTabLength");
    o.tab_thickness = r.num("_ppdTabThickness");
    o.tab_count = r.whole("tabsNumTabs").map(|n| n as usize);
    o.sharp_corners = r.flag("_ppdSquareCorners");
    o.zigzag_open = r.flag("_ppdZigZagOpen");
    o.keep_exact = r.flag("_mctddKeepToolStepdown");
}

/// Reads how the tool ramps into the material.
fn read_ramping(r: &SettingReader, o: &mut SavedOptions) {
    let pocket = r.is_pocket();
    o.ramp = if pocket { r.flag("_pkpdDoRamping") } else { r.flag("_mcrdDoRamping") };
    o.ramp_kind = if pocket { None } else { r.whole("_mcrdRampingType") };
    o.ramp_distance = if pocket { r.num("_pkpdRampDistance") } else { r.num("_mcrdRampingDistance") };
    o.ramp_by_angle = !pocket && r.whole("_mcrdRampingConstraint") == Some(1);
    o.ramp_angle = r.num("_mcrdRampingAngle");
    o.ramp_angle_limit = r.num("_mcrdRampingAngleMaxDistance");
    o.ramp_on_lead = r.flag("_mcrdRampOnLeadIn");
}

/// Reads the lead-in and lead-out and the overcut.
fn read_leads(r: &SettingReader, o: &mut SavedOptions) {
    // The file calls the "add leads" tick by this name.
    o.lead = r.flag("_mcldDoRamping");
    o.lead_circular = r.whole("_mcldLeadType") == Some(1);
    o.lead_length = r.num("_mcldLeadLength");
    o.lead_angle = r.num("_mcldLinearAngle");
    o.lead_radius = r.num("_mcldCircularRadius");
    o.lead_out = r.flag("_mcldDoLeadOut");
    o.overcut = r.num("_mcldOvercutDistance");
}

/// Reads the last pass and the thickness left for it.
fn read_last_pass(r: &SettingReader, o: &mut SavedOptions) {
    o.last_pass = r.flag("lpaDoFullPass");
    o.last_allowance = r.num("lpaAllowance");
    o.last_reverse = r.flag("lpaReverse");
    o.last_thickness = if r.flag("_mctddUseLastPassThickness") { r.num("_mctddLastPassThickness") } else { None };
}

/// Reads where the cut starts and the order the shapes are cut in.
fn read_start_and_order(r: &SettingReader, o: &mut SavedOptions) {
    // Older files spell this one differently; where both are there, the newer spelling counts.
    o.keep_starts = match r.get("_ppdKeepStartPoints") {
        Some(Setting::Flag(v)) => *v,
        _ => r.flag("_ppdKeepStatrPoints"),
    };
    o.nearest_start = if r.flag("_ppdUseNearestPoint") { r.whole("_ppdNearestPointPosition") } else { None };
    o.sequence = r.text("_mcsdSequenceOptions").map_or_else(Vec::new, sequence_list);
    o.selection_order = r.flag(if r.is_pocket() {
        "_pkpdUseSelectionOrder"
    } else if r.kind == "Drill" {
        "_dpdUseSelectionOrder"
    } else {
        "_ppdUseSelectionOrder"
    });
}

/// Reads the raster rows, the outline pass, the area-clear tool and the peck drilling.
fn read_pocket_and_drill(r: &SettingReader, o: &mut SavedOptions) {
    o.peck = r.flag("_dpdPeckDrill");
    o.retract_gap = r.num("_dpdRetractGap");
    o.raster = r.flag("_pkpdDoRaster");
    o.raster_angle = r.num("_pkpdRasterAngle");
    // Newer files use the longer name; where there's both, it counts.
    o.profile_pass = r.whole("_pkpdProfilePassType").or(r.whole("_pkpdProfileType"));
    o.raster_allowance = r.num("_pkpdRasterAllowance");
    o.raster_second = r.flag("_pkpdDo2ndRaster");
    o.area_clear = r.flag("_pkpdUseAreaClearTool");
}

/// Reads the flat bottom of a V-carve and whether the toolpath is made in a way this program cannot do again.
fn read_special(r: &SettingReader, o: &mut SavedOptions) {
    o.flat_depth = if r.kind == "VCarveToolpath" && r.flag("_vcpdDoFlatBottom") { r.num("_vcpdFlatDepth") } else { None };
    o.special = if r.is_pocket() {
        r.whole("_pkpdPocketMode").is_some_and(|m| m != 0) || r.flag("_pkpdDoEngraving") || r.flag("_pkpdUseNoseCone")
    } else if r.kind.starts_with("Profile") {
        r.whole("_ppdProfileMode").is_some_and(|m| m != 0)
            || r.flag("_ppdDoEngraving")
            || r.flag("_ppdUseNoseCone")
            || r.flag("_ppdDoFluting")
    } else {
        false
    };
}
