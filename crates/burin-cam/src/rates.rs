//! Starting points for a tool's speeds, from the material and the tool's size. Burin's own, from the
//! usual chip load rule: feed = chip load per tooth × teeth × spindle speed. General figures for
//! router bits; a tool maker's own are better.

use crate::toolpath::Tool;
use burin_model3d::relief::ToolKind;

/// The materials there are rates for, in the order they are offered.
pub const MATERIALS: [Material; 6] =
    [Material::Softwood, Material::Hardwood, Material::Mdf, Material::Plywood, Material::Plastic, Material::Aluminium];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Softwood,
    Hardwood,
    Mdf,
    Plywood,
    Plastic,
    Aluminium,
}

impl Material {
    /// How it is kept in files: the same in every language.
    pub fn key(self) -> &'static str {
        match self {
            Material::Softwood => "softwood",
            Material::Hardwood => "hardwood",
            Material::Mdf => "mdf",
            Material::Plywood => "plywood",
            Material::Plastic => "plastic",
            Material::Aluminium => "aluminium",
        }
    }

    pub fn from_key(key: &str) -> Option<Material> {
        MATERIALS.iter().copied().find(|m| m.key() == key)
    }

    pub fn name(self) -> &'static str {
        match self {
            Material::Softwood => burin_base::i18n::tr("Softwood"),
            Material::Hardwood => burin_base::i18n::tr("Hardwood"),
            Material::Mdf => burin_base::i18n::tr("MDF"),
            Material::Plywood => burin_base::i18n::tr("Plywood"),
            Material::Plastic => burin_base::i18n::tr("Acrylic and plastics"),
            Material::Aluminium => burin_base::i18n::tr("Aluminium"),
        }
    }

    /// Chip load in millimetres per tooth for a 3, 6 and 12 mm tool.
    fn chip_loads(self) -> [f64; 3] {
        match self {
            Material::Softwood => [0.08, 0.25, 0.45],
            Material::Hardwood => [0.06, 0.20, 0.40],
            Material::Mdf => [0.10, 0.30, 0.50],
            Material::Plywood => [0.08, 0.25, 0.45],
            Material::Plastic => [0.05, 0.15, 0.25],
            Material::Aluminium => [0.02, 0.05, 0.08],
        }
    }

    /// How deep one pass goes, in tool diameters.
    fn pass_in_diameters(self) -> f64 {
        match self {
            Material::Plastic => 0.5,
            Material::Aluminium => 0.25,
            _ => 1.0,
        }
    }
}

/// A tool's own rates for one material, kept with the tool, in its unit; on one CNC machine only
/// when `machine` names it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialRates {
    pub material: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub machine: String,
    pub feed: f64,
    pub plunge: f64,
    pub rpm: f64,
    pub pass_depth: f64,
    pub stepover: f64,
}

/// Keeps the tool's present rates as its own for `material`, on `machine` only when one is given,
/// in place of any it had for the same.
pub fn keep_for(tool: &mut Tool, material: Material, machine: Option<&str>) {
    let rates = MaterialRates {
        material: material.key().into(),
        machine: machine.unwrap_or_default().into(),
        feed: tool.feed,
        plunge: tool.plunge,
        rpm: tool.rpm,
        pass_depth: tool.pass_depth,
        stepover: tool.stepover,
    };
    tool.for_materials.retain(|r| r.material != rates.material || r.machine != rates.machine);
    tool.for_materials.push(rates);
}

/// Puts the tool's own rates for `material` back, when it has some: those for `machine` first,
/// then those for any machine. Whether it did.
pub fn use_for(tool: &mut Tool, material: Material, machine: Option<&str>) -> bool {
    let kept = |on: &str| tool.for_materials.iter().find(|r| r.material == material.key() && r.machine == on).cloned();
    let Some(r) = machine.filter(|m| !m.is_empty()).and_then(kept).or_else(|| kept("")) else { return false };
    (tool.feed, tool.plunge, tool.rpm, tool.pass_depth, tool.stepover) = (r.feed, r.plunge, r.rpm, r.pass_depth, r.stepover);
    true
}

/// Every tool of a list with rates kept for `material` takes them. How many did.
pub fn use_for_all(tools: &mut [Tool], material: Material, machine: Option<&str>) -> usize {
    tools.iter_mut().map(|t| use_for(t, material, machine)).filter(|took| *took).count()
}

/// What a tool's rates would be: same spindle speed (18000 if none), feed from the chip load, plunge
/// a third of that, pass depth from the material. In the tool's own unit.
pub fn suggest(tool: &Tool, material: Material, flutes: u32) -> Tool {
    let mut t = tool.clone();
    let k = if tool.metric { 1.0 } else { 25.4 };
    let dia_mm = tool.dia * k;
    // A V-bit or engraver cuts with a point narrower than its diameter.
    let cutting_mm = if matches!(tool.kind, ToolKind::VBit | ToolKind::Engraving) { (dia_mm * 0.5).max(1.0) } else { dia_mm };
    if t.rpm <= 0.0 {
        t.rpm = 18000.0;
    }
    let feed_mm = chip_load(material, cutting_mm) * flutes.max(1) as f64 * t.rpm;
    t.feed = feed_mm / k;
    t.plunge = t.feed / 3.0;
    t.pass_depth = (dia_mm * material.pass_in_diameters()).max(0.1) / k;
    t
}

/// Between the three sizes in a straight line, held at the ends.
fn chip_load(material: Material, dia_mm: f64) -> f64 {
    let [a, b, c] = material.chip_loads();
    match dia_mm {
        d if d <= 3.0 => a * (d / 3.0).max(0.25),
        d if d <= 6.0 => a + (b - a) * (d - 3.0) / 3.0,
        d if d <= 12.0 => b + (c - b) * (d - 6.0) / 6.0,
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_follow_the_chip_load_rule() {
        let mut t = crate::toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        t.dia = 6.0;
        t.rpm = 18000.0;
        let s = suggest(&t, Material::Mdf, 2);
        assert!((s.feed - 0.30 * 2.0 * 18000.0).abs() < 1e-9, "{}", s.feed);
        assert!((s.plunge - s.feed / 3.0).abs() < 1e-9);
        assert!((s.pass_depth - 6.0).abs() < 1e-9);
        assert!((chip_load(Material::Hardwood, 9.0) - 0.30).abs() < 1e-9);
        let mut inch = t.in_units(false);
        inch.rpm = 0.0;
        let s = suggest(&inch, Material::Aluminium, 3);
        assert_eq!(s.rpm, 18000.0);
        assert!((s.feed * 25.4 - 0.05 * 3.0 * 18000.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod own_rates_tests {
    use super::*;

    #[test]
    fn a_tool_keeps_its_own_rates_for_each_material() {
        let mut t = crate::toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        (t.feed, t.plunge, t.rpm) = (2000.0, 600.0, 18000.0);
        keep_for(&mut t, Material::Mdf, None);
        (t.feed, t.plunge, t.rpm) = (900.0, 300.0, 16000.0);
        keep_for(&mut t, Material::Hardwood, None);
        assert!(use_for(&mut t, Material::Mdf, None));
        assert_eq!((t.feed, t.plunge, t.rpm), (2000.0, 600.0, 18000.0));
        assert!(!use_for(&mut t, Material::Aluminium, None), "none kept for it: left as they are");
        assert_eq!(t.feed, 2000.0);
        // Kept again for the same material: replaced, not added.
        keep_for(&mut t, Material::Mdf, None);
        assert_eq!(t.for_materials.len(), 2);
        // In inches, its own rates follow.
        let inch = t.in_units(false);
        let mut back = inch.clone();
        assert!(use_for(&mut back, Material::Hardwood, None));
        assert!((back.feed - 900.0 / 25.4).abs() < 1e-9 && back.rpm == 16000.0);
        assert_eq!(Material::from_key("mdf"), Some(Material::Mdf));
    }

    #[test]
    fn a_machines_own_rates_come_before_those_for_any_machine() {
        let mut t = crate::toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        t.feed = 1000.0;
        keep_for(&mut t, Material::Mdf, None);
        t.feed = 2500.0;
        keep_for(&mut t, Material::Mdf, Some("Big router"));
        assert_eq!(t.for_materials.len(), 2, "both kept");
        assert!(use_for(&mut t, Material::Mdf, Some("Small mill")));
        assert_eq!(t.feed, 1000.0, "another machine: those for any machine");
        assert!(use_for(&mut t, Material::Mdf, Some("Big router")));
        assert_eq!(t.feed, 2500.0);
        assert!(use_for(&mut t, Material::Mdf, None));
        assert_eq!(t.feed, 1000.0, "no machine: those for any");
        // Only for a machine: other machines keep their rates as they are.
        let mut only = crate::toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        only.feed = 700.0;
        keep_for(&mut only, Material::Mdf, Some("Big router"));
        only.feed = 1.0;
        assert!(!use_for(&mut only, Material::Mdf, Some("Small mill")));
        assert_eq!(only.feed, 1.0);
    }

    #[test]
    fn a_new_material_gives_every_tool_its_rates_for_it() {
        let metric: Vec<Tool> = crate::toolpath::default_tools().into_iter().filter(|t| t.metric).take(3).collect();
        let mut tools = metric.clone();
        tools[0].feed = 1111.0;
        keep_for(&mut tools[0], Material::Mdf, None);
        tools[2].feed = 3333.0;
        keep_for(&mut tools[2], Material::Mdf, None);
        (tools[0].feed, tools[2].feed) = (1.0, 3.0);
        assert_eq!(use_for_all(&mut tools, Material::Mdf, None), 2);
        assert_eq!((tools[0].feed, tools[1].feed, tools[2].feed), (1111.0, metric[1].feed, 3333.0), "the one with none kept is left");
    }
}
