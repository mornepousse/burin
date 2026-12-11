//! The command search: Ctrl+K, a few letters of what's wanted, Enter. It finds the actions that
//! have keys, the kinds of toolpath and the two workspaces by name, in the language shown, and does
//! them as their key or button would. Burin's own.

use crate::cam::toolpath::OpKind;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::keys::Action;
use crate::ui::keys::Keys;
use crate::ui::theme;
use egui::{Align2, Key, RichText};

/// The kinds of toolpath the palette can start.
const TOOLPATH_KINDS: [OpKind; 14] = [
    OpKind::Profile,
    OpKind::Pocket,
    OpKind::Drill,
    OpKind::Engrave,
    OpKind::VCarve,
    OpKind::Rough3D,
    OpKind::Finish3D,
    OpKind::Prism,
    OpKind::Texture,
    OpKind::Moulding,
    OpKind::Flute,
    OpKind::Chamfer,
    OpKind::Thread,
    OpKind::Photo,
];

/// The most lines shown at once.
const MOST_LINES_SHOWN: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Act(Action),
    Toolpath(OpKind),
    Workspace(Persona),
    Preview,
    SaveToolpaths,
    RecalculateAll,
    AboutImport,
}

/// The command search (Ctrl+K).
#[derive(Default)]
pub(super) struct PaletteState {
    /// The command search (Ctrl+K): open, what's typed, which line is chosen.
    pub open: bool,
    pub query: String,
    pick: usize,
    /// An action asked for by the command search, done as its key would do it.
    pub action: Option<crate::ui::keys::Action>,
}

impl PaletteState {
    /// The keys of the command search: Up and Down move the chosen line among the `found` shown.
    /// Returns whether Enter and Escape were pressed.
    fn palette_keys(&mut self, ctx: &egui::Context, found: usize) -> (bool, bool) {
        let (up, down, enter, escape) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, Key::Enter),
                i.consume_key(egui::Modifiers::NONE, Key::Escape),
            )
        });
        let last = found.min(MOST_LINES_SHOWN).saturating_sub(1);
        if down {
            self.pick = (self.pick + 1).min(last);
        }
        if up {
            self.pick = self.pick.saturating_sub(1);
        }
        self.pick = self.pick.min(last);
        (enter, escape)
    }
}

impl App {
    fn run_command(&mut self, command: Command) {
        match command {
            Command::Act(action) => self.help.palette.action = Some(action),
            Command::Toolpath(kind) => {
                self.layout.set_persona(&mut self.drawing, &mut self.machining, Persona::Machining);
                self.machining.start_op(&mut self.work, &mut self.drawing.pictures, kind);
            }
            Command::Workspace(p) => self.layout.set_persona(&mut self.drawing, &mut self.machining, p),
            Command::Preview => {
                self.machining.right = RightMode::Preview;
                self.machining.right_open = true;
                self.layout.view3d = true;
            }
            Command::SaveToolpaths => {
                self.machining.right = RightMode::Save;
                self.machining.right_open = true;
            }
            Command::RecalculateAll => self.machining.recalculate_all(&mut self.work, &mut self.model3d),
            Command::AboutImport if self.files.import_notice.any() => self.files.import_notice.show(),
            Command::AboutImport => self.work.notices.status = tr("There is nothing to say of the last import.").into(),
        }
    }

    pub(super) fn palette_window(&mut self, ctx: &egui::Context) {
        if self.layout.screen == Screen::Work
            && !self.help.palette.open
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K))
        {
            self.help.palette.open = true;
            self.help.palette.query.clear();
            self.help.palette.pick = 0;
        }
        if !self.help.palette.open {
            return;
        }
        let found = matching(&self.help.palette.query);
        let (enter, escape) = self.help.palette.palette_keys(ctx, found.len());
        let mut chosen = if enter { found.get(self.help.palette.pick).map(|f| f.0) } else { None };
        let top = ctx.content_rect().top() + 70.0;
        egui::Window::new(tr("Find a command"))
            .id(egui::Id::unique("command-search"))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .fixed_size([460.0, 0.0])
            .anchor(Align2::CENTER_TOP, [0.0, top])
            .show(ctx, |ui| {
                if let Some(clicked) = palette_lines(&mut self.help, ui, &found) {
                    chosen = Some(clicked);
                }
            });
        if escape {
            self.help.palette.open = false;
        }
        if let Some(command) = chosen {
            self.help.palette.open = false;
            self.run_command(command);
        }
    }
}

/// Every command with what it's called.
fn commands() -> Vec<(Command, String)> {
    let mut out: Vec<(Command, String)> =
        crate::ui::keys::all_actions().map(|a| (Command::Act(a), crate::ui::keys::action_name(a).to_string())).collect();
    out.extend(TOOLPATH_KINDS.iter().map(|k| (Command::Toolpath(*k), k.title().to_string())));
    out.push((Command::Workspace(Persona::Design), tr("Design").to_string()));
    out.push((Command::Workspace(Persona::Machining), tr("Machining").to_string()));
    out.push((Command::Preview, tr("Preview toolpaths").to_string()));
    out.push((Command::SaveToolpaths, tr("Save toolpaths").to_string()));
    out.push((Command::RecalculateAll, tr("Recalculate all toolpaths").to_string()));
    out.push((Command::AboutImport, tr("About the import").to_string()));
    out
}

/// The commands whose name, or other words for it, hold every word typed, those starting with the first word first.
fn matching(query: &str) -> Vec<(Command, String)> {
    let words: Vec<String> = plain(query).split_whitespace().map(String::from).collect();
    let mut found: Vec<(bool, Command, String)> = commands()
        .into_iter()
        .filter(|(command, name)| {
            let more = if let Command::Act(a) = command { crate::ui::keys::search_words(*a) } else { "" };
            let name = plain(&format!("{name} {more}"));
            words.iter().all(|w| name.contains(w.as_str()))
        })
        .map(|(c, name)| (words.first().is_some_and(|w| plain(&name).starts_with(w.as_str())), c, name))
        .collect();
    found.sort_by_key(|f| !f.0);
    found.into_iter().map(|(_, c, n)| (c, n)).collect()
}

/// Letters without their accents and in small case, so "decaler" finds "Décaler".
pub(super) fn plain(text: &str) -> String {
    text.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// One command found: its name, and its key at the right when it has one.
fn palette_line(keys: &Keys, ui: &mut egui::Ui, command: Command, name: &str, picked: bool) -> egui::Response {
    let keys = keys;
    let line = ui.horizontal(|ui| {
        ui.set_width(ui.available_width());
        let text = if picked { RichText::new(name).color(theme::TEXT()).strong() } else { RichText::new(name).color(theme::MUTED()) };
        let r = ui.selectable_label(picked, text);
        if let Command::Act(a) = command {
            let key = keys.text(a);
            if !key.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(key).size(11.5).color(theme::FAINT()))
                });
            }
        }
        r
    });
    line.inner
}

/// What the command search shows: the box typed in, then the commands found. Returns the
/// command clicked, if one was.
fn palette_lines(help: &mut HelpAndKeys, ui: &mut egui::Ui, found: &[(Command, String)]) -> Option<Command> {
    let mut clicked = None;
    let field =
        ui.add(egui::TextEdit::singleline(&mut help.palette.query).hint_text(tr("Find a command ...")).desired_width(f32::INFINITY));
    field.request_focus();
    if field.changed() {
        help.palette.pick = 0;
    }
    ui.add_space(4.0);
    if found.is_empty() {
        ui.label(RichText::new(tr("Nothing has that name.")).color(theme::MUTED()));
    }
    for (i, (command, name)) in found.iter().take(MOST_LINES_SHOWN).enumerate() {
        if palette_line(&help.keys, ui, *command, name, i == help.palette.pick).clicked() {
            clicked = Some(*command);
        }
    }
    ui.add_space(2.0);
    ui.label(RichText::new(tr("Enter to do it, Escape to close.")).size(11.0).color(theme::FAINT()));
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_find_commands_whatever_their_accents() {
        let names: Vec<String> = matching("pocket").into_iter().map(|f| f.1).collect();
        assert!(names.iter().any(|n| n == "Pocket"), "{names:?}");
        assert!(matching("draw circ").iter().any(|f| f.0 == Command::Act(Action::DrawCircle)));
        assert!(matching("zzqx").is_empty());
        assert_eq!(plain("Décaler Ç"), "decaler c");
        // Found by what it is for, too.
        assert!(matching("curve fit").iter().any(|f| f.0 == Command::Act(Action::SmoothShapes)));
        // What starts with the word comes first.
        assert_eq!(matching("save").first().map(|f| f.1.starts_with("Save")), Some(true));
    }
}
