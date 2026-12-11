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
    let get = |name: &str| settings.iter().find(|(n, _)| n == name).map(|(_, v)| v);
    let flag = |name: &str| matches!(get(name), Some(Setting::Flag(true)));
    let num = |name: &str| match get(name) {
        Some(Setting::Number(v)) => Some(*v),
        _ => None,
    };
    let whole = |name: &str| match get(name) {
        Some(Setting::Whole(v)) => Some(*v),
        _ => None,
    };
    // The settings of a neighbouring toolpath can be in reach, so only its own kind's names count.
    let pocket = kind == "Pocket";
    let drill = kind == "Drill";
    let text = |name: &str| match get(name) {
        Some(Setting::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    SavedOptions {
        // Checked on the jobs' own moves: 0 turns the way a climb cut does, 1 the other way.
        climb: whole(if pocket { "_pkpdCutDirection" } else { "_ppdCutDirection" }).map(|d| d == 0),
        tabs: flag("_ppdUseTabs"),
        tab_length: num("_ppdTabLength"),
        tab_thickness: num("_ppdTabThickness"),
        tab_count: whole("tabsNumTabs").map(|n| n as usize),
        ramp: if pocket { flag("_pkpdDoRamping") } else { flag("_mcrdDoRamping") },
        ramp_kind: if pocket { None } else { whole("_mcrdRampingType") },
        ramp_distance: if pocket { num("_pkpdRampDistance") } else { num("_mcrdRampingDistance") },
        ramp_by_angle: !pocket && whole("_mcrdRampingConstraint") == Some(1),
        ramp_angle: num("_mcrdRampingAngle"),
        ramp_angle_limit: num("_mcrdRampingAngleMaxDistance"),
        ramp_on_lead: flag("_mcrdRampOnLeadIn"),
        // The file calls the "add leads" tick by this name.
        lead: flag("_mcldDoRamping"),
        lead_circular: whole("_mcldLeadType") == Some(1),
        lead_length: num("_mcldLeadLength"),
        lead_angle: num("_mcldLinearAngle"),
        lead_radius: num("_mcldCircularRadius"),
        lead_out: flag("_mcldDoLeadOut"),
        overcut: num("_mcldOvercutDistance"),
        last_pass: flag("lpaDoFullPass"),
        last_allowance: num("lpaAllowance"),
        last_reverse: flag("lpaReverse"),
        sharp_corners: flag("_ppdSquareCorners"),
        // Older files spell this one differently; where both are there, the newer spelling counts.
        keep_starts: match get("_ppdKeepStartPoints") {
            Some(Setting::Flag(v)) => *v,
            _ => flag("_ppdKeepStatrPoints"),
        },
        nearest_start: if flag("_ppdUseNearestPoint") { whole("_ppdNearestPointPosition") } else { None },
        peck: flag("_dpdPeckDrill"),
        retract_gap: num("_dpdRetractGap"),
        raster: flag("_pkpdDoRaster"),
        raster_angle: num("_pkpdRasterAngle"),
        // Newer files use the longer name; where there's both, it counts.
        profile_pass: whole("_pkpdProfilePassType").or(whole("_pkpdProfileType")),
        raster_allowance: num("_pkpdRasterAllowance"),
        raster_second: flag("_pkpdDo2ndRaster"),
        last_thickness: if flag("_mctddUseLastPassThickness") { num("_mctddLastPassThickness") } else { None },
        keep_exact: flag("_mctddKeepToolStepdown"),
        zigzag_open: flag("_ppdZigZagOpen"),
        area_clear: flag("_pkpdUseAreaClearTool"),
        sequence: text("_mcsdSequenceOptions").map_or_else(Vec::new, sequence_list),
        selection_order: flag(if pocket {
            "_pkpdUseSelectionOrder"
        } else if drill {
            "_dpdUseSelectionOrder"
        } else {
            "_ppdUseSelectionOrder"
        }),
        flat_depth: if kind == "VCarveToolpath" && flag("_vcpdDoFlatBottom") { num("_vcpdFlatDepth") } else { None },
        special: if pocket {
            whole("_pkpdPocketMode").is_some_and(|m| m != 0) || flag("_pkpdDoEngraving") || flag("_pkpdUseNoseCone")
        } else if kind.starts_with("Profile") {
            whole("_ppdProfileMode").is_some_and(|m| m != 0) || flag("_ppdDoEngraving") || flag("_ppdUseNoseCone") || flag("_ppdDoFluting")
        } else {
            false
        },
    }
}
