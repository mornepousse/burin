//! One machine: its travel, speeds and post processor, and what a job or a tool asks that it cannot do.

use crate::base::i18n::tr;
use crate::project::{Job, Toolpath, Units};
use serde::{Deserialize, Serialize};

/// One machine. Sizes in millimetres, rates in millimetres a minute, acceleration in millimetres a
/// second squared; 0 where it isn't known (then it isn't checked).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MachineProfile {
    pub name: String,
    /// The post processor, by its name in the list of machine files.
    pub post: String,
    /// How far it goes in X, Y and Z.
    pub travel: [f64; 3],
    /// Its fast moves.
    pub rapid: f64,
    /// The fastest it cuts.
    pub max_feed: f64,
    pub accel: f64,
    /// The spindle's slowest and fastest speeds, in turns a minute.
    pub spindle: [f64; 2],
    /// It changes tools by itself; otherwise the file stops for each change.
    #[serde(default)]
    pub tool_changer: bool,
    #[serde(default)]
    pub notes: String,
}

impl MachineProfile {
    pub fn new(name: &str, post: &str) -> Self {
        MachineProfile {
            name: name.into(),
            post: post.into(),
            travel: [600.0, 400.0, 100.0],
            rapid: 5000.0,
            max_feed: 3000.0,
            accel: 500.0,
            spindle: [8000.0, 24000.0],
            tool_changer: false,
            notes: String::new(),
        }
    }
}

/// What a machine finds wrong with the job and its toolpaths, in words.
/// `clear` is the clearance height above the material, in the job's units: the material and it
/// together have to fit under the machine's Z travel.
pub fn job_fits(m: &MachineProfile, job: &Job, clear: f64, toolpaths: &[&Toolpath]) -> Vec<String> {
    let mut out = Vec::new();
    let mm = |v: f64| if job.units == Units::Mm { v } else { v * 25.4 };
    let trim = |v: f64| crate::cam::toolpath::trim((v * 10.0).round() / 10.0);
    let size = [mm(job.width), mm(job.height), mm(job.thickness)];
    for (k, axis) in ["X", "Y", "Z"].iter().enumerate() {
        if m.travel[k] > 0.0 && size[k] > m.travel[k] + crate::geometry::geom::NEAR {
            out.push(tf!("The material is {} mm in {}, past the machine's {} mm.", trim(size[k]), axis, trim(m.travel[k])));
        }
    }
    let lifted = size[2] + mm(clear);
    if m.travel[2] > 0.0 && size[2] <= m.travel[2] + crate::geometry::geom::NEAR && lifted > m.travel[2] + crate::geometry::geom::NEAR {
        out.push(tf!(
            "The material and the clearance height above it take {} mm in Z, past the machine's {} mm.",
            trim(lifted),
            trim(m.travel[2])
        ));
    }
    let mut tools: Vec<&crate::cam::toolpath::Tool> = Vec::new();
    for t in toolpaths {
        let tool = &t.op.tool;
        out.extend(tool_fits(m, tool).into_iter().map(|said| format!("{}: {said}", t.op.name)));
        if !tools.iter().any(|t| t.same_cutter(tool)) {
            tools.push(tool);
        }
    }
    if !m.tool_changer && tools.len() > 1 {
        out.push(tf!("These toolpaths use {} tools and the machine changes them by hand: the file stops for each change.", tools.len()));
    }
    out
}

/// What a machine finds past it in one tool's rates: its feed and its spindle speed. The same
/// words in a toolpath's form and in the checks.
pub fn tool_fits(m: &MachineProfile, tool: &crate::cam::toolpath::Tool) -> Vec<String> {
    let mut out = Vec::new();
    let trim = |v: f64| crate::cam::toolpath::trim((v * 10.0).round() / 10.0);
    let per_min = |v: f64| if tool.metric { v } else { v * 25.4 };
    if m.max_feed > 0.0 && per_min(tool.feed) > m.max_feed + crate::geometry::geom::NEAR {
        out.push(tf!(
            "The feed ({} mm/min) is past the machine's fastest cut ({} mm/min); it will go slower.",
            trim(per_min(tool.feed)),
            trim(m.max_feed)
        ));
    }
    let [low, high] = m.spindle;
    if tool.rpm > 0.0
        && ((low > 0.0 && tool.rpm < low - crate::geometry::geom::NEAR) || (high > 0.0 && tool.rpm > high + crate::geometry::geom::NEAR))
    {
        out.push(tf!("The spindle speed ({} rpm) is outside the machine's {} to {} rpm.", trim(tool.rpm), trim(low), trim(high)));
    }
    out
}

/// What doesn't hold together in a machine's own numbers.
pub fn profile_problems(m: &MachineProfile) -> Vec<&'static str> {
    let mut out = Vec::new();
    if m.spindle[0] > 0.0 && m.spindle[1] > 0.0 && m.spindle[0] > m.spindle[1] {
        out.push(tr("The spindle's slowest speed is above its fastest."));
    }
    if m.rapid > 0.0 && m.max_feed > m.rapid {
        out.push(tr("The fastest cut is quicker than the fast moves: fast moves are usually the quickest."));
    }
    out
}
