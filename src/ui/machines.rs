//! CNC machines: each one's name, the post processor its files are written with, how far it
//! travels, its speeds, its acceleration, its spindle and whether it changes tools by itself. The
//! machine in use picks the post processor, checks the job against what the machine can do, and
//! makes the machining time follow its speeds and acceleration. Kept for this computer, with the
//! post processors, not in the jobs; they can be written to a file and read back.

use crate::app::*;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::theme;
use egui::{RichText, Ui};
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Kept {
    machines: Vec<MachineProfile>,
    in_use: Option<String>,
}

fn machines_file() -> Option<std::path::PathBuf> {
    crate::app::settings_file("machines.json")
}

/// What a machine finds wrong with the job and its toolpaths, in words.
/// `clear` is the clearance height above the material, in the job's units: the material and it
/// together have to fit under the machine's Z travel.
pub fn job_fits(m: &MachineProfile, job: &Job, clear: f64, toolpaths: &[&Toolpath]) -> Vec<String> {
    let mut out = Vec::new();
    let mm = |v: f64| if job.units == Units::Mm { v } else { v * 25.4 };
    let trim = |v: f64| crate::toolpath::trim((v * 10.0).round() / 10.0);
    let size = [mm(job.width), mm(job.height), mm(job.thickness)];
    for (k, axis) in ["X", "Y", "Z"].iter().enumerate() {
        if m.travel[k] > 0.0 && size[k] > m.travel[k] + 1e-6 {
            out.push(tf!("The material is {} mm in {}, past the machine's {} mm.", trim(size[k]), axis, trim(m.travel[k])));
        }
    }
    let lifted = size[2] + mm(clear);
    if m.travel[2] > 0.0 && size[2] <= m.travel[2] + 1e-6 && lifted > m.travel[2] + 1e-6 {
        out.push(tf!(
            "The material and the clearance height above it take {} mm in Z, past the machine's {} mm.",
            trim(lifted),
            trim(m.travel[2])
        ));
    }
    let mut tools: Vec<&crate::toolpath::Tool> = Vec::new();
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
pub fn tool_fits(m: &MachineProfile, tool: &crate::toolpath::Tool) -> Vec<String> {
    let mut out = Vec::new();
    let trim = |v: f64| crate::toolpath::trim((v * 10.0).round() / 10.0);
    let per_min = |v: f64| if tool.metric { v } else { v * 25.4 };
    if m.max_feed > 0.0 && per_min(tool.feed) > m.max_feed + 1e-6 {
        out.push(tf!(
            "The feed ({} mm/min) is past the machine's fastest cut ({} mm/min); it will go slower.",
            trim(per_min(tool.feed)),
            trim(m.max_feed)
        ));
    }
    let [low, high] = m.spindle;
    if tool.rpm > 0.0 && ((low > 0.0 && tool.rpm < low - 1e-6) || (high > 0.0 && tool.rpm > high + 1e-6)) {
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

/// The CNC machines kept on this computer.
#[derive(Default)]
pub struct MachinesState {
    /// The CNC machines kept on this computer, the one in use and the one whose form is open.
    pub list: Vec<crate::machines::MachineProfile>,
    pub chosen: Option<usize>,
    pub edit: Option<usize>,
    /// The file form chooses a CNC machine rather than a post processor (kept while none is chosen yet).
    pub picking: bool,
    /// The window that sets up a machine, while open.
    pub setup: Option<crate::machinesetup::MachineSetup>,
}

impl App {
    /// What the machine in use finds past it in what goes in the file: every visible toolpath of
    /// the side shown (`only` None) or one toolpath. Empty without a machine.
    pub(crate) fn machine_problems(&self, only: Option<usize>) -> Vec<String> {
        let Some(m) = self.machine_in_use() else { return Vec::new() };
        let chosen: Vec<&Toolpath> = self
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && self.doc.toolpath_on_side(t), |o| o == *i))
            .map(|(_, t)| t)
            .collect();
        job_fits(m, &self.doc.job, self.doc.machine.safe_z, &chosen)
    }

    /// The machine in use, if one is.
    pub(crate) fn machine_in_use(&self) -> Option<&MachineProfile> {
        self.machines.chosen.and_then(|i| self.machines.list.get(i))
    }

    /// Brings back the machines kept last time.
    pub fn restore_machines(&mut self) {
        if cfg!(test) {
            return;
        }
        let Some(text) = machines_file().and_then(|f| crate::platform::read_to_string(f).ok()) else { return };
        let Ok(kept) = serde_json::from_str::<Kept>(&text) else { return };
        self.machines.list = kept.machines;
        self.machines.chosen = kept.in_use.and_then(|n| self.machines.list.iter().position(|m| m.name == n));
        // The machine in use writes with its own post processor, whatever was chosen last.
        if let Some(m) = self.machine_in_use() {
            let post = m.post.clone();
            if let Some(k) = (0..self.post_count()).find(|k| self.post_name(*k) == post) {
                self.posts.index = k;
            }
        }
    }

    /// `name`, or with a number after it when another machine has it already.
    pub(crate) fn unused_machine_name(&self, name: &str) -> String {
        let taken = |n: &str| self.machines.list.iter().any(|m| m.name == n);
        if !taken(name) {
            return name.to_string();
        }
        (2..1000).map(|k| format!("{name} {k}")).find(|n| !taken(n)).unwrap_or_else(|| name.to_string())
    }

    pub fn remember_machines(&self) {
        if cfg!(test) {
            return;
        }
        let kept = Kept { machines: self.machines.list.clone(), in_use: self.machine_in_use().map(|m| m.name.clone()) };
        if let (Some(file), Ok(text)) = (machines_file(), serde_json::to_string_pretty(&kept)) {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = crate::platform::write(file, text);
        }
    }

    /// Puts machine `i` in use: its post processor is chosen for the machine files.
    pub(crate) fn use_machine(&mut self, i: usize) {
        let Some(m) = self.machines.list.get(i) else { return };
        let post = m.post.clone();
        self.machines.chosen = Some(i);
        self.machines.picking = true;
        self.posts.never_chosen = false;
        if let Some(k) = (0..self.post_count()).find(|k| self.post_name(*k) == post) {
            self.posts.index = k;
            self.remember_posts();
            if self.is_planetcnc() {
                self.output.arcs = true;
            }
            self.status = tf!("Machine in use: {}.", self.machines.list[i].name);
        } else {
            // A post processor file that isn't loaded any more: say so rather than write with another.
            self.status =
                tf!("Machine in use: {}. Its post processor {} isn't loaded: load it in Machine files.", self.machines.list[i].name, post);
        }
        self.remember_machines();
    }

    /// The machine form being edited (its place in the list).
    fn machine_editing(&self) -> Option<usize> {
        self.machines.edit.filter(|i| *i < self.machines.list.len())
    }

    pub(crate) fn machines_panel(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.set_width(width - 26.0);
                ui.spacing_mut().item_spacing.y = 5.0;
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
                    crate::icons::paint(ui.painter(), r, Icon::Machine, true);
                    crate::ui::bold_sized(ui, tr("CNC machines"), 15.0, theme::TEXT());
                });
                ui.label(RichText::new(tr("Each machine keeps its post processor, its size, its speeds and its acceleration. The one in use writes the files, checks the job and gives the machining time.")).size(12.0).color(theme::MUTED()));
                self.machine_list(ui);
                if let Some(i) = self.machine_editing() {
                    ui.separator();
                    self.machine_form(ui, i);
                }
                ui.separator();
                self.machine_checks(ui);
            });
        });
    }

    fn machine_list(&mut self, ui: &mut Ui) {
        crate::ui::card(ui, |ui| {
            if self.machines.list.is_empty() {
                ui.label(
                    RichText::new(tr("No machine yet. Add yours: its post processor and what it can do.")).size(12.0).color(theme::MUTED()),
                );
            }
            let mut pick = None;
            for (i, m) in self.machines.list.iter().enumerate() {
                let in_use = self.machines.chosen == Some(i);
                let editing = self.machines.edit == Some(i);
                ui.horizontal(|ui| {
                    let text = if in_use { RichText::new(&m.name).strong().color(theme::ACCENT) } else { RichText::new(&m.name) };
                    if ui.selectable_label(editing, text).clicked() {
                        pick = Some(i);
                    }
                    if in_use {
                        ui.label(RichText::new(tr("in use")).size(11.0).color(theme::ACCENT));
                    }
                });
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {} × {} × {} mm",
                        m.post,
                        crate::toolpath::trim(m.travel[0]),
                        crate::toolpath::trim(m.travel[1]),
                        crate::toolpath::trim(m.travel[2])
                    ))
                    .size(11.0)
                    .color(theme::MUTED()),
                );
            }
            if let Some(i) = pick {
                self.machines.edit = Some(i);
            }
            ui.horizontal_wrapped(|ui| {
                if crate::ui::worded_button(ui, true, Icon::Machine, tr("Find my machine..."))
                    .on_hover_text(tr(
                        "Picks yours among the common machines, with its size, its speeds and the files it reads. Burin's own extra.",
                    ))
                    .clicked()
                {
                    self.open_machine_setup();
                }
                if crate::ui::worded_button(ui, true, Icon::New, tr("Add a machine")).clicked() {
                    let post = self.post_name(self.posts.index);
                    let name = (1..100)
                        .map(|n| tf!("Machine {}", n))
                        .find(|n| !self.machines.list.iter().any(|m| m.name == *n))
                        .unwrap_or_else(|| tr("Machine").into());
                    self.machines.list.push(MachineProfile::new(&name, &post));
                    self.machines.edit = Some(self.machines.list.len() - 1);
                    self.remember_machines();
                }
                if let Some(i) = self.machine_editing() {
                    if crate::ui::worded_button(ui, true, Icon::Duplicate, tr("Duplicate")).clicked() {
                        let mut m = self.machines.list[i].clone();
                        m.name = self.unused_machine_name(&tf!("{} (copy)", m.name));
                        self.machines.list.push(m);
                        self.machines.edit = Some(self.machines.list.len() - 1);
                        self.remember_machines();
                    }
                    if crate::ui::worded_button(ui, true, Icon::Trash, tr("Delete")).clicked() {
                        self.machines.list.remove(i);
                        self.machines.chosen = match self.machines.chosen {
                            Some(c) if c == i => None,
                            Some(c) if c > i => Some(c - 1),
                            other => other,
                        };
                        self.machines.edit = None;
                        self.remember_machines();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if crate::ui::worded_button(ui, true, Icon::Import, tr("Import...")).clicked() {
                    if let Some(path) = crate::platform::FileDialog::new().add_filter(tr("Machines"), &["json"]).pick_file() {
                        match crate::platform::read_to_string(&path)
                            .map_err(|e| e.to_string())
                            .and_then(|t| serde_json::from_str::<Vec<MachineProfile>>(&t).map_err(|e| e.to_string()))
                        {
                            Ok(list) => {
                                let n = list.len();
                                // One of the same name is replaced; the one in use takes its new post processor.
                                for m in list {
                                    match self.machines.list.iter_mut().find(|x| x.name == m.name) {
                                        Some(x) => *x = m,
                                        None => self.machines.list.push(m),
                                    }
                                }
                                if let Some(c) = self.machines.chosen {
                                    self.use_machine(c);
                                }
                                self.remember_machines();
                                self.status = tf!("{} machines read.", n);
                            }
                            Err(e) => self.message = Some(tf!("Could not read {}: {e}", path.display())),
                        }
                    }
                }
                if crate::ui::worded_button(ui, !self.machines.list.is_empty(), Icon::Export, tr("Export...")).clicked() {
                    if let Some(path) =
                        crate::platform::FileDialog::new().add_filter(tr("Machines"), &["json"]).set_file_name("machines.json").save_file()
                    {
                        let text = serde_json::to_string_pretty(&self.machines.list).unwrap_or_default();
                        if let Err(e) = crate::platform::write(&path, text) {
                            self.message = Some(tf!("Could not write {}: {e}", path.display()));
                        }
                    }
                }
            });
        });
    }

    fn machine_form(&mut self, ui: &mut Ui, i: usize) {
        let posts: Vec<String> = self.post_order().into_iter().map(|k| self.post_name(k)).collect();
        let mut m = self.machines.list[i].clone();
        crate::ui::card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(180.0));
            });
            // Machines are found again by their name: each needs its own.
            if m.name.trim().is_empty() || self.machines.list.iter().enumerate().any(|(k, o)| k != i && o.name == m.name) {
                ui.label(
                    RichText::new(tr("Give this machine a name of its own: machines are found again by their name."))
                        .size(11.5)
                        .color(theme::WARNING),
                );
            }
            crate::ui::icon_caps(ui, Icon::SaveTp, tr("Post processor"));
            egui::ComboBox::from_id_salt("machine-post").selected_text(m.post.clone()).width(ui.available_width() - 8.0).show_ui(
                ui,
                |ui| {
                    for p in &posts {
                        ui.selectable_value(&mut m.post, p.clone(), p);
                    }
                },
            );
            if crate::ui::worded_button(ui, true, Icon::Open, tr("Add .pp files..."))
                .on_hover_text(tr("Post processor files for this machine; they join the list in Machine files too."))
                .clicked()
            {
                if let Some(files) = crate::platform::FileDialog::new().add_filter(tr("Post processor"), &["pp", "PP"]).pick_files() {
                    // The machine being edited takes the first one loaded; the one in use, if
                    // another, keeps writing with its own.
                    let (before, first_new) = (self.posts.index, crate::toolpath::POSTS.len() + self.posts.loaded.len());
                    self.report_loaded_posts(files);
                    if self.is_loaded_post(first_new) {
                        m.post = self.post_name(first_new);
                    }
                    if self.machine_in_use().is_some() {
                        self.posts.index = before;
                    }
                }
            }
            crate::ui::icon_caps(ui, Icon::Measure, tr("Travel"));
            ui.horizontal(|ui| {
                crate::ui::labelled(ui, "X", 12.0, &mut m.travel[0], 54.0, "");
                crate::ui::labelled(ui, "Y", 12.0, &mut m.travel[1], 54.0, "");
                crate::ui::labelled(ui, "Z", 12.0, &mut m.travel[2], 46.0, "mm");
            });
            crate::ui::icon_caps(ui, Icon::Clock, tr("Speeds"));
            crate::ui::labelled(ui, tr("Fast moves"), 120.0, &mut m.rapid, 60.0, "mm/min");
            crate::ui::labelled(ui, tr("Fastest cut"), 120.0, &mut m.max_feed, 60.0, "mm/min");
            crate::ui::labelled(ui, tr("Acceleration"), 120.0, &mut m.accel, 60.0, "mm/s²");
            crate::ui::icon_caps(ui, Icon::Tools, tr("Spindle and tools"));
            ui.horizontal(|ui| {
                crate::ui::labelled(ui, tr("From"), 30.0, &mut m.spindle[0], 56.0, "");
                crate::ui::labelled(ui, tr("to"), 16.0, &mut m.spindle[1], 56.0, tr("rpm"));
            });
            ui.checkbox(&mut m.tool_changer, tr("Changes tools by itself"));
            ui.label(tr("Notes"));
            ui.add(egui::TextEdit::multiline(&mut m.notes).desired_rows(2).desired_width(f32::INFINITY));
            ui.label(RichText::new(tr("0 where you don't know: it isn't checked then.")).size(11.0).color(theme::MUTED()));
            for said in profile_problems(&m) {
                ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
            }
            let in_use = self.machines.chosen == Some(i);
            ui.add_enabled_ui(!in_use, |ui| {
                if crate::ui::primary(ui, if in_use { tr("In use") } else { tr("Use this machine") }, 150.0).clicked() {
                    self.machines.list[i] = m.clone();
                    self.use_machine(i);
                }
            });
        });
        for v in m.travel.iter_mut().chain([&mut m.rapid, &mut m.max_feed, &mut m.accel]).chain(m.spindle.iter_mut()) {
            *v = v.max(0.0);
        }
        if m != self.machines.list[i] {
            let post_changed = m.post != self.machines.list[i].post;
            self.machines.list[i] = m;
            if post_changed && self.machines.chosen == Some(i) {
                self.use_machine(i);
            }
            self.remember_machines();
        }
    }

    /// What the machine in use says about the job: all fine, or what's past it.
    fn machine_checks(&mut self, ui: &mut Ui) {
        let Some(m) = self.machine_in_use().cloned() else {
            ui.label(
                RichText::new(tr(
                    "No machine in use: the files take the post processor chosen in Machine files, and the time is the usual estimate.",
                ))
                .size(12.0)
                .color(theme::MUTED()),
            );
            return;
        };
        if crate::ui::worded_button(ui, true, Icon::SaveTp, tr("Choose a post processor instead"))
            .on_hover_text(tr(
                "No machine in use: the files take the post processor chosen in Machine files, and the time is the usual estimate.",
            ))
            .clicked()
        {
            self.machines.chosen = None;
            self.machines.picking = false;
            self.remember_machines();
            return;
        }
        crate::ui::icon_caps(ui, Icon::Validate, &tf!("This job on {}", m.name));
        let problems = self.machine_problems(None);
        if problems.is_empty() {
            ui.label(
                RichText::new(tr("The job and its visible toolpaths fit this machine.")).size(12.0).color(Color32::from_rgb(120, 214, 140)),
            );
        }
        for p in problems {
            ui.label(RichText::new(format!("• {p}")).size(12.0).color(theme::WARNING));
        }
    }
}

use egui::Color32;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_finds_what_the_job_asks_too_much() {
        let mut m = MachineProfile::new("Small", "GRBL (mm) (*.gcode)");
        m.travel = [300.0, 200.0, 60.0];
        let mut job = Job { units: Units::Mm, ..Job::default() };
        (job.width, job.height, job.thickness) = (400.0, 150.0, 18.0);
        let said = job_fits(&m, &job, 0.0, &[]);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("400") && said[0].contains("X"));
        m.travel[0] = 0.0;
        assert!(job_fits(&m, &job, 0.0, &[]).is_empty(), "0 isn't checked");
        // The material fits in Z, but not with the clearance height above it.
        let said = job_fits(&m, &job, 50.0, &[]);
        assert!(said.len() == 1 && said[0].contains("68"), "{said:?}");
    }

    #[test]
    fn a_tool_and_a_machine_say_what_does_not_fit() {
        let mut m = MachineProfile::new("Small", "GRBL (mm) (*.gcode)");
        let mut tool = crate::toolpath::default_tools().remove(0);
        (tool.metric, tool.feed, tool.rpm) = (true, 2000.0, 18000.0);
        assert!(tool_fits(&m, &tool).is_empty());
        m.max_feed = 1000.0;
        m.spindle = [8000.0, 12000.0];
        let said = tool_fits(&m, &tool);
        assert_eq!(said.len(), 2, "{said:?}");
        // A tool in inches is compared in millimetres: 50 in/min is 1270 mm/min.
        (tool.metric, tool.feed, tool.rpm) = (false, 50.0, 10000.0);
        assert!(tool_fits(&m, &tool)[0].contains("1270"));
        assert!(profile_problems(&m).is_empty());
        (m.spindle, m.max_feed) = ([20000.0, 10000.0], 9000.0);
        assert_eq!(profile_problems(&m).len(), 2);
    }
}
