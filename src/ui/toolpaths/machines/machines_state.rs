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

impl App {
    /// What the machine in use finds past it in what goes in the file: every visible toolpath of
    /// the side shown (`only` None) or one toolpath. Empty without a machine.
    pub(in crate::ui::toolpaths) fn machine_problems(&self, only: Option<usize>) -> Vec<String> {
        let Some(m) = self.machine_in_use() else { return Vec::new() };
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

    /// The machine in use, if one is.
    pub(crate) fn machine_in_use(&self) -> Option<&MachineProfile> {
        self.machining.machines.chosen.and_then(|i| self.machining.machines.list.get(i))
    }

    /// Brings back the machines kept last time.
    pub(crate) fn restore_machines(&mut self) {
        let Some(kept) = crate::ui::settings::read_json::<Kept>("machines.json") else { return };
        self.machining.machines.list = kept.machines;
        self.machining.machines.chosen = kept.in_use.and_then(|n| self.machining.machines.list.iter().position(|m| m.name == n));
        // The machine in use writes with its own post processor, whatever was chosen last.
        if let Some(m) = self.machine_in_use() {
            let post = m.post.clone();
            if let Some(k) = (0..self.machining.posts.count()).find(|k| self.machining.posts.name(*k) == post) {
                self.machining.posts.index = k;
            }
        }
    }

    /// `name`, or with a number after it when another machine has it already.
    pub(in crate::ui::toolpaths) fn unused_machine_name(&self, name: &str) -> String {
        let taken = |n: &str| self.machining.machines.list.iter().any(|m| m.name == n);
        if !taken(name) {
            return name.to_string();
        }
        (2..1000).map(|k| format!("{name} {k}")).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
    }

    pub(in crate::ui::toolpaths) fn remember_machines(&self) {
        let kept = Kept { machines: self.machining.machines.list.clone(), in_use: self.machine_in_use().map(|m| m.name.clone()) };
        crate::ui::settings::write_json("machines.json", &kept);
    }

    /// Puts machine `i` in use: its post processor is chosen for the machine files.
    pub(crate) fn use_machine(&mut self, i: usize) {
        let Some(m) = self.machining.machines.list.get(i) else { return };
        let post = m.post.clone();
        self.machining.machines.chosen = Some(i);
        self.machining.machines.picking = true;
        self.machining.posts.never_chosen = false;
        if let Some(k) = (0..self.machining.posts.count()).find(|k| self.machining.posts.name(*k) == post) {
            self.machining.posts.index = k;
            self.machining.posts.remember();
            if self.machining.posts.prefers_arcs() {
                self.machining.output.arcs = true;
            }
            self.work.notices.status = tf!("Machine in use: {}.", self.machining.machines.list[i].name);
        } else {
            // A post processor file that isn't loaded any more: say so rather than write with another.
            self.work.notices.status = tf!(
                "Machine in use: {}. Its post processor {} isn't loaded: load it in Machine files.",
                self.machining.machines.list[i].name,
                post
            );
        }
        self.remember_machines();
    }
}
