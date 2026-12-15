//! Setting up a machine: the person picks theirs among the common ones (crate::cam::machine_models), or
//! what drives it when it isn't there, checks its size, and it becomes the machine in use.

use crate::cam::machine_models::{MachineModel, MODELS};
use crate::i18n::tr;
use crate::project::MachineProfile;
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::icons::Icon;
use crate::ui::toolpaths::machines::MachinesState;
use crate::ui::{dialog, theme};
use egui::RichText;

/// The room kept at the right of the list of machines for its scroll bar, in points.
const SCROLL_BAR_ROOM: i8 = 14;

/// The window, while open.
#[derive(Default)]
pub(crate) struct MachineSetup {
    /// Words typed to find a machine.
    pub typed: String,
    /// The machine as it will be added, once one is picked.
    pub machine: Option<MachineProfile>,
}

impl MachinesState {
    pub(crate) fn open_machine_setup(&mut self) {
        self.setup = Some(MachineSetup::default());
    }
}

impl MachineFiles {
    /// Adds a machine and puts it in use.
    fn add_machine(&mut self, notices: &mut Notices, mut m: MachineProfile) {
        m.name = self.machines.unused_name(m.name.trim());
        self.machines.list.push(m);
        let i = self.machines.list.len() - 1;
        self.machines.edit = Some(i);
        self.use_machine(notices, i);
    }

    pub(crate) fn machine_setup_window(&mut self, notices: &mut Notices, ctx: &egui::Context) {
        let Some(mut f) = self.machines.setup.take() else { return };
        let (mut open, mut add) = (true, false);
        dialog::tool_window(ctx, tr("Set up your machine"), "machine-setup", &mut open).default_width(430.0).show_fitting(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            match &mut f.machine {
                None => f.machine = self.machine_choice(ui, &mut f.typed),
                Some(m) => {
                    if self.machine_check(ui, m, &mut add) {
                        f.machine = None;
                    }
                }
            }
        });
        if add {
            if let Some(m) = f.machine {
                self.add_machine(notices, m);
            }
        } else if open {
            self.machines.setup = Some(f);
        }
    }

    /// First the list: the common machines, then the kinds of controller. What was picked, if one was.
    fn machine_choice(&self, ui: &mut egui::Ui, typed: &mut String) -> Option<MachineProfile> {
        let mut picked = None;
        crate::ui::explain(
            ui,
            crate::ui::Pic::Icon(Icon::Machine),
            tr("Find your machine: Burin then knows its size, its speeds and which files it reads. Not there? Pick what drives it, at the end of the list."),
        );
        ui.horizontal(|ui| {
            ui.label(tr("Find"));
            ui.add(egui::TextEdit::singleline(typed).desired_width(ui.available_width() - 8.0).hint_text(tr("a name, a size...")));
        });
        egui::ScrollArea::vertical().max_height(360.0).auto_shrink([false, false]).show(ui, |ui| {
            // Room at the right for the scroll bar, so it never runs over the sizes.
            egui::Frame::new().inner_margin(egui::Margin { right: SCROLL_BAR_ROOM, ..egui::Margin::ZERO }).show(ui, |ui| {
                let mut maker = "\u{0}";
                for m in MODELS.iter().filter(|m| m.matches(typed)) {
                    if m.maker != maker {
                        maker = m.maker;
                        crate::ui::icon_caps(ui, Icon::Machine, if maker.is_empty() { tr("Sold under many names") } else { maker });
                    }
                    let trim = crate::cam::toolpath::trim;
                    let name = if m.maker.is_empty() { m.name() } else { m.model.to_string() };
                    ui.horizontal(|ui| {
                        if ui.selectable_label(false, name).clicked() {
                            picked = Some(profile_of(m));
                        }
                        ui.label(
                            RichText::new(format!("{} × {} × {} mm", trim(m.travel[0]), trim(m.travel[1]), trim(m.travel[2])))
                                .size(11.0)
                                .color(theme::MUTED()),
                        );
                    });
                }
                let words: Vec<String> = typed.to_lowercase().split_whitespace().map(str::to_string).collect();
                let posts: Vec<String> = self
                    .posts
                    .order()
                    .into_iter()
                    .map(|k| self.posts.name(k))
                    .filter(|p| words.iter().all(|w| p.to_lowercase().contains(w)))
                    .collect();
                if !posts.is_empty() {
                    crate::ui::icon_caps(ui, Icon::SaveTp, tr("Another machine, by what drives it"));
                }
                for post in posts {
                    if ui.selectable_label(false, &post).clicked() {
                        // Named after what drives it: "GRBL (mm)" without the kind of file.
                        let name = post.split(" (*").next().unwrap_or(&post).to_string();
                        picked = Some(MachineProfile::new(&name, &post));
                    }
                }
            });
        });
        picked
    }

    /// Then its size, speeds and files, to check. True to go back to the list.
    fn machine_check(&self, ui: &mut egui::Ui, m: &mut MachineProfile, add: &mut bool) -> bool {
        crate::ui::explain(
            ui,
            crate::ui::Pic::Icon(Icon::Measure),
            tr("Check these against your own machine: they are the usual ones for it. Put 0 where you don't know."),
        );
        ui.horizontal(|ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut m.name).desired_width(260.0));
        });
        crate::ui::icon_caps(ui, Icon::SaveTp, tr("Post processor"));
        egui::ComboBox::from_id_salt("setup-post").selected_text(m.post.clone()).width(330.0).show_ui(ui, |ui| {
            for p in self.posts.order().into_iter().map(|k| self.posts.name(k)) {
                ui.selectable_value(&mut m.post, p.clone(), p);
            }
        });
        crate::ui::icon_caps(ui, Icon::Measure, tr("Travel"));
        ui.horizontal(|ui| {
            crate::ui::labelled(ui, "X", 12.0, &mut m.travel[0], 60.0, "");
            crate::ui::labelled(ui, "Y", 12.0, &mut m.travel[1], 60.0, "");
            crate::ui::labelled(ui, "Z", 12.0, &mut m.travel[2], 60.0, "mm");
        });
        crate::ui::icon_caps(ui, Icon::Clock, tr("Speeds"));
        crate::ui::labelled(ui, tr("Fast moves"), 120.0, &mut m.rapid, 60.0, "mm/min");
        crate::ui::labelled(ui, tr("Fastest cut"), 120.0, &mut m.max_feed, 60.0, "mm/min");
        crate::ui::icon_caps(ui, Icon::Tools, tr("Spindle and tools"));
        ui.horizontal(|ui| {
            crate::ui::labelled(ui, tr("From"), 30.0, &mut m.spindle[0], 56.0, "");
            crate::ui::labelled(ui, tr("to"), 16.0, &mut m.spindle[1], 56.0, tr("rpm"));
        });
        ui.checkbox(&mut m.tool_changer, tr("Changes tools by itself"));
        for said in crate::project::profile_problems(m) {
            ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
        }
        let mut back = false;
        ui.horizontal(|ui| {
            if crate::ui::worded_button(ui, true, Icon::Undo, tr("Back to the list")).clicked() {
                back = true;
            }
            *add = crate::ui::primary(ui, tr("Use this machine"), 170.0).clicked();
        });
        for v in m.travel.iter_mut().chain([&mut m.rapid, &mut m.max_feed]).chain(m.spindle.iter_mut()) {
            *v = v.max(0.0);
        }
        back
    }
}

/// A machine's settings, from a model of the list.
pub(crate) fn profile_of(m: &MachineModel) -> MachineProfile {
    MachineProfile {
        name: m.name(),
        post: m.post.into(),
        travel: m.travel,
        rapid: m.rapid,
        max_feed: m.max_feed,
        accel: m.accel,
        spindle: m.spindle,
        tool_changer: m.tool_changer,
        notes: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_machine_picked_is_added_and_put_in_use() {
        let mut a = App::for_tests();
        a.machining.machine_files.posts.never_chosen = true;
        let shapeoko = MODELS.iter().find(|m| m.model == "Shapeoko 4 XXL").expect("in the list");
        a.machining.machine_files.add_machine(&mut a.work.notices, profile_of(shapeoko));
        a.machining.machine_files.add_machine(&mut a.work.notices, profile_of(shapeoko));
        assert_eq!(a.machining.machine_files.machines.list.len(), 2);
        assert_ne!(
            a.machining.machine_files.machines.list[0].name, a.machining.machine_files.machines.list[1].name,
            "each a name of its own"
        );
        assert_eq!(a.machining.machine_files.machines.chosen, Some(1));
        assert_eq!(a.machining.machine_files.posts.name(a.machining.machine_files.posts.index), shapeoko.post);
        assert!(!a.machining.machine_files.posts.never_chosen, "its files can be written now");
    }
}
