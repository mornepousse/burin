//! Post processors that come with Burin, for the controllers most routers use. Each is a .pp file
//! in assets/posts, read with the same reader as the files people load, so they can serve as
//! examples to start a machine's own from.

use crate::postp::PostDef;
use std::sync::OnceLock;

/// The files, in the order they're listed.
const FILES: &[(&str, &str)] = &[
    ("planetcnc.pp", include_str!("../../../../assets/posts/planetcnc.pp")),
    ("planetcnc-atc.pp", include_str!("../../../../assets/posts/planetcnc-atc.pp")),
    ("linuxcnc.pp", include_str!("../../../../assets/posts/linuxcnc.pp")),
    ("mach4.pp", include_str!("../../../../assets/posts/mach4.pp")),
    ("uccnc.pp", include_str!("../../../../assets/posts/uccnc.pp")),
    ("fluidnc.pp", include_str!("../../../../assets/posts/fluidnc.pp")),
    ("masso.pp", include_str!("../../../../assets/posts/masso.pp")),
    ("centroid.pp", include_str!("../../../../assets/posts/centroid.pp")),
    ("carbide-motion.pp", include_str!("../../../../assets/posts/carbide-motion.pp")),
    ("onefinity.pp", include_str!("../../../../assets/posts/onefinity.pp")),
    ("ddcs.pp", include_str!("../../../../assets/posts/ddcs.pp")),
    ("ncstudio.pp", include_str!("../../../../assets/posts/ncstudio.pp")),
    ("syntec-mm.pp", include_str!("../../../../assets/posts/syntec-mm.pp")),
    ("syntec-inch.pp", include_str!("../../../../assets/posts/syntec-inch.pp")),
    ("syntec-60w-e-atc-mm.pp", include_str!("../../../../assets/posts/syntec-60w-e-atc-mm.pp")),
    ("fanuc-mm.pp", include_str!("../../../../assets/posts/fanuc-mm.pp")),
    ("fanuc-inch.pp", include_str!("../../../../assets/posts/fanuc-inch.pp")),
    ("shopbot-mm.pp", include_str!("../../../../assets/posts/shopbot-mm.pp")),
    ("shopbot-inch.pp", include_str!("../../../../assets/posts/shopbot-inch.pp")),
    ("marlin.pp", include_str!("../../../../assets/posts/marlin.pp")),
    ("smoothieware.pp", include_str!("../../../../assets/posts/smoothieware.pp")),
    ("haas-mm.pp", include_str!("../../../../assets/posts/haas-mm.pp")),
    ("haas-inch.pp", include_str!("../../../../assets/posts/haas-inch.pp")),
    ("tormach.pp", include_str!("../../../../assets/posts/tormach.pp")),
    ("sinumerik-mm.pp", include_str!("../../../../assets/posts/sinumerik-mm.pp")),
    ("sinumerik-inch.pp", include_str!("../../../../assets/posts/sinumerik-inch.pp")),
    ("grblhal.pp", include_str!("../../../../assets/posts/grblhal.pp")),
    ("eding.pp", include_str!("../../../../assets/posts/eding.pp")),
    ("winpc-nc-mm.pp", include_str!("../../../../assets/posts/winpc-nc-mm.pp")),
    ("winpc-nc-inch.pp", include_str!("../../../../assets/posts/winpc-nc-inch.pp")),
    ("duet-rrf.pp", include_str!("../../../../assets/posts/duet-rrf.pp")),
    ("richauto.pp", include_str!("../../../../assets/posts/richauto.pp")),
    ("snapmaker.pp", include_str!("../../../../assets/posts/snapmaker.pp")),
    ("estlcam.pp", include_str!("../../../../assets/posts/estlcam.pp")),
    ("carvera.pp", include_str!("../../../../assets/posts/carvera.pp")),
    ("sienci-gsender.pp", include_str!("../../../../assets/posts/sienci-gsender.pp")),
    ("cnc-shark.pp", include_str!("../../../../assets/posts/cnc-shark.pp")),
    ("xcarve.pp", include_str!("../../../../assets/posts/xcarve.pp")),
    ("v1e-jackpot.pp", include_str!("../../../../assets/posts/v1e-jackpot.pp")),
    ("klipper.pp", include_str!("../../../../assets/posts/klipper.pp")),
    ("g2core.pp", include_str!("../../../../assets/posts/g2core.pp")),
    ("bantam.pp", include_str!("../../../../assets/posts/bantam.pp")),
];

/// The post processors that come with Burin.
pub fn library() -> &'static [PostDef] {
    static LIBRARY: OnceLock<Vec<PostDef>> = OnceLock::new();
    LIBRARY.get_or_init(|| FILES.iter().filter_map(|(_, text)| PostDef::parse(text, &|_| None).ok()).collect())
}

/// One of them by file name, as text: to save it and make it a machine's own.
pub fn text_of(name: &str) -> Option<&'static str> {
    let def = library().iter().position(|d| d.name == name)?;
    FILES.get(def).map(|(_, text)| *text)
}

/// A post processor's text with another POST_NAME.
pub fn renamed(text: &str, name: &str) -> String {
    text.lines()
        .map(|l| if l.trim_start().to_uppercase().starts_with("POST_NAME") { format!("POST_NAME = \"{name}\"") } else { l.to_string() })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::postp::{render, PostJob};
    use crate::toolpath::{default_tools, Move, PostPath};

    fn job() -> PostJob<'static> {
        PostJob {
            origin: [0.0, 0.0],
            z_shift: 0.0,
            scale: 1.0,
            metric: true,
            job_metric: true,
            blend: Some(0.03),
            size: [100.0, 50.0, 10.0],
            home: [0.0, 0.0, 20.0],
            safe_z: 5.0,
            file_name: "plate",
            notes: "A note (with brackets)",
            date: "2026-12-09".into(),
            time: "12:00".into(),
        }
    }

    /// A hole drilled with a pause at the bottom, then a circle cut: straight moves, a plunge, a
    /// dwell and, with arcs on, arcs both ways round.
    fn moves() -> Vec<Move> {
        let r = |p| Move { p, rapid: true, join: false };
        let f = |p| Move { p, rapid: false, join: false };
        let mut m = vec![
            r([0.0, 0.0, 20.0]),
            r([10.0, 10.0, 5.0]),
            f([10.0, 10.0, -2.0]),
            r([10.0, 10.0, 5.0]),
            r([60.0, 25.0, 5.0]),
            f([60.0, 25.0, -1.0]),
        ];
        m.extend((0..=72).map(|k| {
            let a = k as f64 / 72.0 * std::f64::consts::TAU;
            f([50.0 + 10.0 * a.cos(), 25.0 + 10.0 * a.sin(), -1.0])
        }));
        m.extend((0..=36).map(|k| {
            let a = -(k as f64) / 36.0 * std::f64::consts::PI;
            f([50.0 + 10.0 * a.cos(), 25.0 + 10.0 * a.sin(), -1.0])
        }));
        m.push(r([40.0, 25.0, 5.0]));
        m
    }

    #[test]
    fn every_post_that_comes_with_burin_reads_and_writes_a_file() {
        assert_eq!(library().len(), FILES.len(), "every file reads");
        let tools = default_tools();
        let metric: Vec<_> = tools.iter().filter(|t| t.metric).take(2).cloned().collect();
        let m = moves();
        let mut names = std::collections::BTreeSet::new();
        for def in library() {
            assert!(names.insert(def.name.clone()), "{} twice", def.name);
            assert!(!crate::toolpath::POSTS.iter().any(|p| p.0 == def.name), "{} is also one of Burin's own", def.name);
            assert!(def.notes.is_empty(), "{}: {:?}", def.name, def.notes);
            // In its own unit, or in the job's with the code that says which.
            let head = def.blocks.get("HEADER").map(|l| l.join(" ")).unwrap_or_default();
            assert!(def.metric.is_some() || head.contains("[UNIT_CODE]") || head.contains("[UNITS]"), "{} says its unit", def.name);
            let text = text_of(&def.name).unwrap();
            let copy = PostDef::parse(&renamed(text, "Mine (*.nc)"), &|_| None).unwrap();
            assert_eq!(copy.name, "Mine (*.nc)");
            assert_eq!(copy.blocks, def.blocks, "a copy writes the same");
            let paths = [
                PostPath { name: "Holes", tool: &metric[0], moves: &m, dwell: 0.5, steps: None, notes: "", slow: None },
                PostPath { name: "Outline", tool: &metric[1], moves: &m, dwell: 0.0, steps: None, notes: "", slow: None },
            ];
            for arcs in [None, Some(0.01)] {
                let text = render(def, &paths, &job(), arcs);
                // To read what each writes: BURIN_DUMP_POSTS=folder cargo test library.
                if let (Some(dir), Some(_)) = (std::env::var_os("BURIN_DUMP_POSTS"), arcs) {
                    let _ = std::fs::write(
                        std::path::Path::new(&dir).join(format!(
                            "{}.{}",
                            def.name.split(" (").next().unwrap_or("post").replace([' ', '/'], "_"),
                            def.extension
                        )),
                        &text,
                    );
                }
                // Brackets of tool names are fine; a field left as written isn't.
                for field in ["[X]", "[Y]", "[Z]", "[F]", "[S]", "[T]", "[I]", "[J]", "[R]", "[DWELL]", "[SAFEZ]", "[N]"] {
                    assert!(!text.contains(field), "{}: {field} left unwritten:\n{text}", def.name);
                }
                assert!(text.lines().count() > 20, "{}", def.name);
                if def.name.starts_with("LinuxCNC") {
                    assert!(text.contains("G64 P0.0300"), "the corner tolerance asked for");
                    let plain = render(def, &paths, &PostJob { blend: None, ..job() }, arcs);
                    assert!(!plain.contains("G64") && !plain.contains("\n\r\n"), "nothing, not even an empty line, without it");
                }
                if arcs.is_some() && def.can_write_arcs() {
                    assert!(text.contains("G2") || text.contains("CG"), "{}: arcs written", def.name);
                }
            }
        }
    }
}
