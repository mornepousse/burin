//! The machines this computer knows and the one in use, kept between sessions.

use crate::project::{job_fits, MachineProfile, Toolpath};
use crate::ui::app::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    machines: Vec<MachineProfile>,
    in_use: Option<String>,
}

/// The CNC machines kept on this computer.
#[derive(Default)]
pub struct MachinesState {
    /// The CNC machines kept on this computer, the one in use and the one whose form is open.
    pub list: Vec<crate::project::MachineProfile>,
    pub chosen: Option<usize>,
    pub edit: Option<usize>,
    /// The file form chooses a CNC machine rather than a post processor (kept while none is chosen yet).
    pub picking: bool,
    /// The window that sets up a machine, while open.
    pub setup: Option<crate::ui::toolpaths::machinesetup::MachineSetup>,
}

impl MachinesState {
    /// The machine in use, if one is.
    pub(in crate::ui) fn in_use(&self) -> Option<&MachineProfile> {
        self.chosen.and_then(|i| self.list.get(i))
    }

    /// Brings back the machines kept last time. False when none were.
    pub(in crate::ui) fn restore(&mut self) -> bool {
        let Some(kept) = crate::ui::settings::read_json::<Kept>("machines.json") else { return false };
        self.list = kept.machines;
        self.chosen = kept.in_use.and_then(|n| self.list.iter().position(|m| m.name == n));
        true
    }

    /// `name`, or with a number after it when another machine has it already.
    pub(in crate::ui::toolpaths) fn unused_name(&self, name: &str) -> String {
        let taken = |n: &str| self.list.iter().any(|m| m.name == n);
        if !taken(name) {
            return name.to_string();
        }
        (2..1000).map(|k| format!("{name} {k}")).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
    }

    /// Keeps the machines for next time, and which one is in use.
    pub(in crate::ui) fn remember(&self) {
        let kept = Kept { machines: self.list.clone(), in_use: self.in_use().map(|m| m.name.clone()) };
        crate::ui::settings::write_json("machines.json", &kept);
    }
}

impl App {
    /// What the machine in use finds past it in what goes in the file: every visible toolpath of
    /// the side shown (`only` None) or one toolpath. Empty without a machine.
    pub(in crate::ui::toolpaths) fn machine_problems(&self, only: Option<usize>) -> Vec<String> {
        let Some(m) = self.machining.machines.in_use() else { return Vec::new() };
        let chosen: Vec<&Toolpath> = self
            .work
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && self.work.doc.side().has_toolpath(t), |o| o == *i))
            .map(|(_, t)| t)
            .collect();
        job_fits(m, &self.work.doc.job, self.work.doc.machine.safe_z(), &chosen)
    }
}
