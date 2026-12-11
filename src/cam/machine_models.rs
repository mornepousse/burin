//! Common CNC routers, to start a machine's settings from: how far each goes, its usual speeds and
//! the post processor its controller reads. The numbers are round ones from what the makers say of
//! their machines; each person checks them against their own.

/// The name of the post processor for Carbide Motion.
const CARBIDE: &str = "Carbide Motion (*.nc)";
/// The name of the post processor for Onefinity and Buildbotics controllers.
const ONEFINITY: &str = "Onefinity / Buildbotics (*.nc)";
/// The name of the post processor for the Sienci LongMill with gSender.
const SIENCI: &str = "Sienci LongMill / gSender (*.nc)";
/// The name of the post processor for the Inventables X-Carve and Carvey.
const XCARVE: &str = "Inventables X-Carve / Carvey (*.nc)";
/// The name of the post processor for GRBL, in millimetres.
const GRBL: &str = "GRBL (mm) (*.gcode)";
/// The name of the post processor for Mach3, in millimetres.
const MACH3: &str = "Mach3 (mm) (*.tap)";
/// The name of the post processor for RichAuto DSP handhelds.
const RICHAUTO: &str = "RichAuto DSP (*.nc)";
/// The name of the post processor for Weihong NcStudio.
const NCSTUDIO: &str = "Weihong NcStudio (*.nc)";
/// The name of the post processor for ShopBot, in inches.
const SHOPBOT: &str = "ShopBot (inch) (*.sbp)";
/// The name of the post processor for Snapmaker machines, in millimetres.
const SNAPMAKER: &str = "Snapmaker CNC (mm) (*.gcode)";
/// The name of the post processor for the V1 Engineering Jackpot board.
const JACKPOT: &str = "V1 Engineering Jackpot (*.gcode)";

/// A router's slowest and fastest speed, in turns per minute.
const ROUTER: [f64; 2] = [10000.0, 30000.0];
/// The slowest and fastest speed of a spindle with its own inverter, in turns per minute.
const SPINDLE: [f64; 2] = [6000.0, 24000.0];
/// A small motor's slowest and fastest speed, in turns per minute.
const SMALL: [f64; 2] = [0.0, 10000.0];

/// The models, the kinds many sell first, then by maker.
pub const MODELS: &[MachineModel] = &[
    m("", "Small desktop router 3018", GRBL, [300.0, 180.0, 45.0], 2000.0, 1000.0, 100.0, SMALL),
    m("", "Desktop router 3040", MACH3, [400.0, 300.0, 70.0], 3000.0, 2000.0, 200.0, SPINDLE),
    m("", "Desktop router 6040", MACH3, [600.0, 400.0, 75.0], 4000.0, 3000.0, 300.0, SPINDLE),
    m("", "Workshop router 6090", NCSTUDIO, [600.0, 900.0, 120.0], 8000.0, 6000.0, 400.0, SPINDLE),
    m("", "Workshop router 1325, DSP handheld", RICHAUTO, [1300.0, 2500.0, 200.0], 20000.0, 12000.0, 500.0, SPINDLE),
    m("", "Workshop router 1325, controlled from a computer", NCSTUDIO, [1300.0, 2500.0, 200.0], 20000.0, 12000.0, 500.0, SPINDLE),
    m("Avid CNC", "PRO 4848", "Mach4 (*.tap)", [1245.0, 1270.0, 200.0], 15000.0, 10000.0, 700.0, SPINDLE),
    m("Bantam Tools", "Desktop CNC", "Bantam Tools (*.gcode)", [178.0, 229.0, 84.0], 5000.0, 2500.0, 400.0, [8000.0, 26000.0]),
    m("Carbide 3D", "Nomad 3", CARBIDE, [203.0, 203.0, 76.0], 2500.0, 2500.0, 400.0, [9000.0, 24000.0]),
    m("Carbide 3D", "Shapeoko 4 Standard", CARBIDE, [438.0, 438.0, 95.0], 10000.0, 5000.0, 500.0, ROUTER),
    m("Carbide 3D", "Shapeoko 4 XL", CARBIDE, [838.0, 438.0, 95.0], 10000.0, 5000.0, 500.0, ROUTER),
    m("Carbide 3D", "Shapeoko 4 XXL", CARBIDE, [838.0, 838.0, 95.0], 10000.0, 5000.0, 500.0, ROUTER),
    m("Carbide 3D", "Shapeoko 5 Pro 4x4", CARBIDE, [1245.0, 1245.0, 150.0], 10000.0, 7000.0, 500.0, ROUTER),
    m("CNC-STEP", "High-Z S-720/T", "WinPC-NC (MM) (*.nc)", [720.0, 420.0, 110.0], 3600.0, 3000.0, 300.0, SPINDLE),
    m("FoxAlien", "Masuter", GRBL, [400.0, 380.0, 55.0], 5000.0, 2000.0, 200.0, SMALL),
    m("Genmitsu", "3018-PROVer", GRBL, [300.0, 180.0, 45.0], 2000.0, 1000.0, 100.0, SMALL),
    m("Genmitsu", "4040-PRO", GRBL, [400.0, 400.0, 78.0], 5000.0, 3000.0, 300.0, SMALL),
    m("Genmitsu", "PROVerXL 4030", GRBL, [400.0, 300.0, 110.0], 5000.0, 3000.0, 300.0, SMALL),
    m("Inventables", "X-Carve 1000 mm", XCARVE, [750.0, 750.0, 65.0], 8000.0, 5000.0, 400.0, ROUTER),
    m("Inventables", "X-Carve Pro 4x4", XCARVE, [1220.0, 1220.0, 95.0], 10000.0, 8000.0, 500.0, SPINDLE),
    MachineModel {
        tool_changer: true,
        ..m("Makera", "Carvera", "Makera Carvera (mm) (*.cnc)", [360.0, 240.0, 140.0], 3000.0, 3000.0, 300.0, [6000.0, 15000.0])
    },
    m("Onefinity", "Machinist X-35", ONEFINITY, [816.0, 406.0, 133.0], 10000.0, 7000.0, 750.0, ROUTER),
    m("Onefinity", "Woodworker X-50", ONEFINITY, [816.0, 816.0, 133.0], 10000.0, 7000.0, 750.0, ROUTER),
    m("Onefinity", "Journeyman X-50", ONEFINITY, [1220.0, 816.0, 133.0], 10000.0, 7000.0, 750.0, ROUTER),
    m("OpenBuilds", "LEAD 1010", GRBL, [730.0, 810.0, 90.0], 6000.0, 4000.0, 300.0, ROUTER),
    m("ShopBot", "Desktop", SHOPBOT, [610.0, 457.0, 90.0], 7600.0, 5000.0, 400.0, SPINDLE),
    m("ShopBot", "PRSalpha 96-48", SHOPBOT, [2440.0, 1220.0, 150.0], 43000.0, 15000.0, 700.0, SPINDLE),
    m("Sienci Labs", "LongMill 30x30", SIENCI, [810.0, 850.0, 114.0], 4000.0, 4000.0, 400.0, ROUTER),
    m("Sienci Labs", "LongMill 48x30", SIENCI, [1270.0, 850.0, 114.0], 4000.0, 4000.0, 400.0, ROUTER),
    m("Snapmaker", "2.0 A250", SNAPMAKER, [230.0, 250.0, 180.0], 1500.0, 1200.0, 300.0, [6000.0, 12000.0]),
    m("Snapmaker", "2.0 A350", SNAPMAKER, [320.0, 350.0, 275.0], 1500.0, 1200.0, 300.0, [6000.0, 12000.0]),
    m("Stepcraft", "D.420", "UCCNC (*.nc)", [300.0, 420.0, 140.0], 3000.0, 3000.0, 300.0, ROUTER),
    m("Stepcraft", "D.600", "UCCNC (*.nc)", [420.0, 600.0, 140.0], 3000.0, 3000.0, 300.0, ROUTER),
    m("Stepcraft", "D.840", "UCCNC (*.nc)", [600.0, 840.0, 140.0], 3000.0, 3000.0, 300.0, ROUTER),
    m("Tormach", "PCNC 440", "Tormach PathPilot (*.nc)", [254.0, 159.0, 254.0], 3400.0, 2500.0, 300.0, [350.0, 10000.0]),
    m("TwoTrees", "TTC450", GRBL, [460.0, 460.0, 80.0], 5000.0, 2000.0, 200.0, SMALL),
    m("V1 Engineering", "MPCNC", JACKPOT, [600.0, 600.0, 80.0], 4000.0, 1500.0, 180.0, ROUTER),
    m("V1 Engineering", "LowRider", JACKPOT, [1220.0, 2440.0, 80.0], 4000.0, 2000.0, 180.0, ROUTER),
];

/// One model. Sizes in millimetres, rates in millimetres a minute.
#[derive(Clone, Copy, Debug)]
pub struct MachineModel {
    /// Who makes it; empty for a kind of machine many sell.
    pub maker: &'static str,
    pub model: &'static str,
    /// The post processor, by its name in the list of machine files.
    pub post: &'static str,
    pub travel: [f64; 3],
    pub rapid: f64,
    pub max_feed: f64,
    pub accel: f64,
    /// The slowest and fastest the spindle or router it usually has turns.
    pub spindle: [f64; 2],
    pub tool_changer: bool,
}

impl MachineModel {
    pub fn name(&self) -> String {
        if self.maker.is_empty() {
            crate::base::i18n::tr(self.model).to_string()
        } else {
            format!("{} {}", self.maker, self.model)
        }
    }

    /// Whether every word typed is in its name or its post processor's.
    pub fn matches(&self, typed: &str) -> bool {
        let name = format!("{} {}", self.name(), self.post).to_lowercase();
        typed.to_lowercase().split_whitespace().all(|w| name.contains(w))
    }
}

#[allow(clippy::too_many_arguments)] // One line of the table below.
const fn m(
    maker: &'static str,
    model: &'static str,
    post: &'static str,
    travel: [f64; 3],
    rapid: f64,
    max_feed: f64,
    accel: f64,
    spindle: [f64; 2],
) -> MachineModel {
    MachineModel { maker, model, post, travel, rapid, max_feed, accel, spindle, tool_changer: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_without_a_maker_has_its_name_in_every_language() {
        for m in MODELS.iter().filter(|m| m.maker.is_empty()) {
            assert_eq!(crate::base::i18n::missing_in(m.model), [""; 0], "{}", m.model);
        }
    }

    #[test]
    fn every_model_writes_with_a_post_processor_burin_has() {
        for m in MODELS {
            let known = crate::cam::toolpath::POSTS.iter().any(|p| p.0 == m.post)
                || crate::cam::postp::library::library().iter().any(|d| d.name == m.post);
            assert!(known, "{}: {}", m.name(), m.post);
            assert!(m.travel.iter().all(|v| *v > 0.0) && m.max_feed <= m.rapid && m.spindle[0] < m.spindle[1], "{}", m.name());
        }
    }

    #[test]
    fn no_two_models_have_the_same_name() {
        for (i, a) in MODELS.iter().enumerate() {
            assert!(MODELS[i + 1..].iter().all(|b| b.name() != a.name()), "{}", a.name());
        }
    }

    #[test]
    fn a_model_is_found_by_any_of_its_words() {
        let found = |t: &str| MODELS.iter().filter(|m| m.matches(t)).count();
        assert_eq!(found("shapeoko xxl"), 1);
        assert!(found("grbl") > 3);
        assert_eq!(found(""), MODELS.len());
        assert_eq!(found("nothing of the kind"), 0);
    }
}
