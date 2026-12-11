//! A cutting tool: its shape, its rates, its name, and the tools Burin starts with.

use super::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub kind: ToolKind,
    pub dia: f64,
    pub angle: f64,
    pub pass_depth: f64,
    pub stepover: f64,
    pub feed: f64,
    pub plunge: f64,
    pub rpm: f64,
    /// Show the rates per second. They are kept per minute whichever is shown.
    #[serde(default)]
    pub per_second: bool,
    /// The unit this tool's numbers are in.
    #[serde(default)]
    pub metric: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub number: u32,
    /// A pattern its name is made from, with fields in braces ({kind}, {dia}, {unit}, {angle},
    /// {number}, {flute_length}) and its own variables; empty for a name typed as it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_format: String,
    /// Its own variables for the name, one `name = value` a line (maker, coating, up or down cut).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_values: String,
    /// Its own rates for some materials, kept with it: chosen again with the material.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub for_materials: Vec<crate::cam::rates::MaterialRates>,
    /// How deep the tool can cut before its shank or holder would rub. 0 when not given.
    #[serde(default)]
    pub flute_length: f64,
    /// The group it's kept in in the tool list, if any ("New Group" at first, then tools
    /// dragged onto it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The stepover a V-carve clears with between passes, in the tool's unit; 0 for none. A
    /// tool keeps it beside the usual stepover (falling back to the stepover when it is 0), and a saved tool
    /// writes it just after its name (0.794 for a 3.175 mm V-bit whose stepover is 0.133).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub clear_step: f64,
}

impl Tool {
    pub fn label(&self) -> String {
        let unit = if self.metric { "mm" } else { crate::base::i18n::tr("inch") };
        let kind = self.kind.name();
        match self.kind {
            ToolKind::VBit | ToolKind::Engraving => format!("{kind} ({:.0} deg {} {unit})", self.angle, trim(self.dia)),
            _ => format!("{kind} ({} {unit})", trim(self.dia)),
        }
    }

    /// Its name made from its pattern: its own fields and variables filled in, others left as
    /// written. None without a pattern.
    pub fn name_from_pattern(&self) -> Option<String> {
        if self.name_format.trim().is_empty() {
            return None;
        }
        let unit = if self.metric { "mm" } else { crate::base::i18n::tr("inch") };
        let own: Vec<(String, String)> = self
            .name_values
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .filter(|(k, _)| !k.is_empty())
            .collect();
        let value = |field: &str| -> Option<String> {
            Some(match field {
                "kind" => self.kind.name().to_string(),
                "dia" => trim(self.dia),
                "unit" => unit.to_string(),
                "angle" => trim(self.angle),
                "number" => self.number.to_string(),
                "flute_length" => trim(self.flute_length),
                other => own.iter().find(|(k, _)| k == other)?.1.clone(),
            })
        };
        Some(crate::base::formula::filled(&self.name_format, "{", "}", &value).trim().to_string())
    }

    /// Whether two tools are the same cutter: kind, diameter, angle and units. Every place that
    /// asks whether toolpaths share a tool (groups, merging, copies, tool changes) asks this.
    pub fn same_cutter(&self, other: &Tool) -> bool {
        self.kind == other.kind
            && self.metric == other.metric
            && (self.dia - other.dia).abs() < crate::geometry::geom::NEAR
            && (self.angle - other.angle).abs() < crate::geometry::geom::NEAR
    }

    /// The same tool with its numbers in millimetres or in inches.
    pub fn in_units(&self, metric: bool) -> Tool {
        let mut t = self.clone();
        if self.metric != metric {
            let k = if metric { 25.4 } else { 1.0 / 25.4 };
            t.dia *= k;
            t.pass_depth *= k;
            t.flute_length *= k;
            t.clear_step *= k;
            t.feed *= k;
            t.plunge *= k;
            for r in &mut t.for_materials {
                (r.feed, r.plunge, r.pass_depth) = (r.feed * k, r.plunge * k, r.pass_depth * k);
            }
            t.metric = metric;
        }
        t
    }
}

impl ToolKind {
    pub fn name(self) -> &'static str {
        match self {
            ToolKind::EndMill => crate::base::i18n::tr("End Mill"),
            ToolKind::BallNose => crate::base::i18n::tr("Ball Nose"),
            ToolKind::VBit => crate::base::i18n::tr("V-Bit"),
            ToolKind::Drill => crate::base::i18n::tr_in("tool", "Drill"),
            ToolKind::Engraving => crate::base::i18n::tr("Engraving"),
        }
    }
}

pub fn default_tools() -> Vec<Tool> {
    // The kinds by their bare names, in this list only.
    use ToolKind::*;
    let t = |kind, dia: f64, angle, pass_depth, stepover, feed, plunge, metric: bool, number| {
        let mut tool = Tool {
            per_second: false,
            name: String::new(),
            kind,
            dia,
            angle,
            pass_depth,
            stepover,
            feed,
            plunge,
            rpm: 18000.0,
            metric,
            notes: String::new(),
            number,
            flute_length: 0.0,
            for_materials: Vec::new(),
            name_format: String::new(),
            name_values: String::new(),
            group: String::new(),
            clear_step: 0.0,
        };
        tool.name = tool.label();
        tool
    };
    vec![
        t(EndMill, 0.125, 0.0, 0.0625, 0.4, 60.0, 20.0, false, 1),
        t(EndMill, 0.25, 0.0, 0.125, 0.4, 100.0, 30.0, false, 2),
        t(EndMill, 0.5, 0.0, 0.25, 0.4, 120.0, 30.0, false, 3),
        t(BallNose, 0.0625, 0.0, 0.0625, 0.1, 60.0, 20.0, false, 4),
        t(BallNose, 0.125, 0.0, 0.125, 0.1, 100.0, 30.0, false, 5),
        t(BallNose, 0.25, 0.0, 0.25, 0.15, 120.0, 30.0, false, 6),
        t(VBit, 0.5, 60.0, 0.125, 0.1, 80.0, 30.0, false, 7),
        t(VBit, 1.25, 90.0, 0.25, 0.04, 80.0, 30.0, false, 8),
        t(Engraving, 0.02, 90.0, 0.05, 0.5, 60.0, 20.0, false, 9),
        t(Drill, 0.25, 0.0, 0.25, 1.0, 30.0, 15.0, false, 10),
        t(EndMill, 2.0, 0.0, 2.0, 0.4, 1500.0, 500.0, true, 11),
        t(EndMill, 3.0, 0.0, 3.0, 0.4, 2000.0, 600.0, true, 12),
        t(EndMill, 6.0, 0.0, 6.0, 0.4, 2500.0, 800.0, true, 13),
        t(EndMill, 12.0, 0.0, 6.0, 0.4, 3000.0, 800.0, true, 14),
        t(BallNose, 3.0, 0.0, 3.0, 0.1, 2000.0, 600.0, true, 15),
        t(BallNose, 6.0, 0.0, 6.0, 0.15, 2500.0, 800.0, true, 16),
        t(VBit, 12.0, 60.0, 3.0, 0.1, 2000.0, 600.0, true, 17),
        t(VBit, 25.0, 90.0, 6.0, 0.04, 2000.0, 600.0, true, 18),
        t(Drill, 6.0, 0.0, 6.0, 1.0, 800.0, 400.0, true, 19),
    ]
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}
