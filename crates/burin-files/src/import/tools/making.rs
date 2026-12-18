//! A tool of Burin's tool list made from what a file says of it; what it doesn't say comes from
//! Burin's own tool of the same kind.

use super::kinds::kind_named;
use super::row::Row;
use super::types::{Field, LeftOutTool};
use burin_cam::toolpath::{default_tools, Tool};
use burin_model3d::relief::ToolKind;

/// The largest diameter taken, in millimetres: a bigger one is a mistake in the file.
const LARGEST_DIAMETER_MM: f64 = 500.0;
/// The largest tool number taken: a bigger one is a mistake in the file.
const LARGEST_NUMBER: f64 = 99_999.0;

/// The tool a row says, or why it can't be one.
pub(super) fn tool_from(row: &Row, metric_when_unsaid: bool) -> Result<Tool, LeftOutTool> {
    let metric = row.metric().unwrap_or(metric_when_unsaid);
    let angle = row.number(Field::Angle).or_else(|| row.number(Field::HalfAngle).map(|a| a * 2.0)).filter(|a| *a > 0.0 && *a < 180.0);
    let kind = match row.text(Field::Kind) {
        Some(named) => kind_named(named).ok_or(LeftOutTool::UnknownKind)?,
        None if angle.is_some() => ToolKind::VBit,
        None => ToolKind::EndMill,
    };
    let dia = diameter(row, kind, metric)?;
    let angle = match kind {
        ToolKind::VBit | ToolKind::Engraving => angle.ok_or(LeftOutTool::NoAngle)?,
        _ => 0.0,
    };
    let mut tool = burin_tool_like(kind, metric).ok_or(LeftOutTool::UnknownKind)?;
    tool.dia = dia;
    tool.angle = angle;
    tool.pass_depth = positive(row, Field::Stepdown).unwrap_or(if kind == ToolKind::Drill { dia } else { dia * 0.5 });
    tool.stepover = stepover(row, dia).unwrap_or(tool.stepover);
    tool.feed = positive(row, Field::Feed).unwrap_or(tool.feed);
    tool.plunge = positive(row, Field::Plunge).unwrap_or(tool.plunge);
    tool.rpm = positive(row, Field::Spindle).unwrap_or(tool.rpm);
    tool.flute_length = positive(row, Field::FluteLength).unwrap_or(0.0);
    tool.number = positive(row, Field::Number).filter(|n| *n <= LARGEST_NUMBER).map_or(0, |n| n.round() as u32);
    tool.notes = notes(row);
    tool.name = row.text(Field::Name).map_or_else(|| tool.label(), burin_cam::toolpath::one_line);
    Ok(tool)
}

/// The diameter that cuts: an engraving tool's flat tip when the file gives it.
fn diameter(row: &Row, kind: ToolKind, metric: bool) -> Result<f64, LeftOutTool> {
    let tip = if kind == ToolKind::Engraving { positive(row, Field::TipDiameter) } else { None };
    let largest = if metric { LARGEST_DIAMETER_MM } else { LARGEST_DIAMETER_MM / 25.4 };
    tip.or_else(|| positive(row, Field::Diameter)).filter(|d| *d <= largest).ok_or(LeftOutTool::NoDiameter)
}

/// Burin's own tool of this kind in these units, whose rates stand in for those not given.
fn burin_tool_like(kind: ToolKind, metric: bool) -> Option<Tool> {
    let tools = default_tools();
    let same_units = tools.iter().find(|t| t.kind == kind && t.metric == metric);
    let any_units = tools.iter().find(|t| t.kind == kind);
    let mut tool = same_units.or(any_units)?.in_units(metric);
    tool.kind = kind;
    tool.id = 0;
    tool.group.clear();
    Some(tool)
}

/// A number above 0.
fn positive(row: &Row, field: Field) -> Option<f64> {
    row.number(field).filter(|v| *v > 0.0)
}

/// The stepover as a share of the diameter. Written with % it is a percentage; a number up to 1 is
/// the share itself; a larger one is a length when it fits in the diameter, else a percentage.
fn stepover(row: &Row, dia: f64) -> Option<f64> {
    let v = positive(row, Field::Stepover)?;
    let share = if row.in_percent(Field::Stepover) {
        v / 100.0
    } else if v <= 1.0 {
        v
    } else if v <= dia {
        v / dia
    } else {
        v / 100.0
    };
    (share > 0.0 && share <= 1.0).then_some(share)
}

/// The notes the file gives, with what Burin keeps no field for: the flutes and the corner radius.
fn notes(row: &Row) -> String {
    let mut lines: Vec<String> = row.text(Field::Notes).map(str::to_string).into_iter().collect();
    if let Some(n) = positive(row, Field::Flutes).filter(|n| *n < 100.0) {
        let n = n.round() as usize;
        lines.push(tn!(n, "{} flute", "{} flutes", n));
    }
    if let Some(r) = positive(row, Field::CornerRadius) {
        lines.push(tf!("Corner radius {}", r));
    }
    lines.join("\n")
}
