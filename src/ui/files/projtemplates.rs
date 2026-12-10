//! Project templates (a project kept to start others from) and the common sheet sizes of the
//! material's form.

use crate::i18n::tr;
use crate::ui::app::{App, Doc, Job, Screen, Units};
use crate::ui::form_types::Leave;
use crate::ui::icons::Icon;
use crate::ui::{icon_button, wide};
use egui::{vec2, Align2, Sense, Stroke, TextEdit, Ui};
use std::path::{Path, PathBuf};

/// The file the sheet sizes the person keeps are in.
const SHEET_SIZES_FILE: &str = "sheet-sizes.json";

/// A sheet size the person keeps.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct SheetSize {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
    pub units: Units,
}

impl SheetSize {
    fn of(job: &Job) -> SheetSize {
        SheetSize { width: job.width, height: job.height, thickness: job.thickness, units: job.units }
    }
}

#[derive(Default)]
pub(crate) struct TemplateState {
    /// The name being typed for a template to keep.
    naming: Option<String>,
    /// The template to start from, once unsaved work has been asked about.
    wanted: Option<PathBuf>,
    /// The sheet sizes kept, once read.
    sizes: Option<Vec<SheetSize>>,
}

/// The templates kept, by name.
pub(crate) fn templates() -> Vec<PathBuf> {
    let Some(entries) = folder().and_then(|f| std::fs::read_dir(f).ok()) else { return Vec::new() };
    let mut found: Vec<PathBuf> =
        entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("burin"))).collect();
    found.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    found
}

impl App {
    /// The File menu's entries about templates.
    pub(crate) fn template_menu(&mut self, ui: &mut Ui, work: bool) {
        if crate::platform::WEB {
            return;
        }
        ui.menu_button(tr("New from Template"), |ui| {
            let found = templates();
            if found.is_empty() {
                ui.label(tr("None yet: keep a project as a template first."));
            }
            for path in found {
                if ui.button(title(&path)).clicked() {
                    ui.close();
                    self.start_from(path);
                }
            }
            ui.separator();
            if ui.button(tr("Show the templates folder")).on_hover_text(tr("To rename or delete them, or give them to someone.")).clicked()
            {
                ui.close();
                if let Some(folder) = folder() {
                    self.show_folder(&folder);
                }
            }
        });
        if ui.add_enabled(work, egui::Button::new(tr("Save as Template..."))).clicked() {
            ui.close();
            let name = self.path.as_deref().map(title).unwrap_or_default();
            self.project_templates.naming = Some(name);
        }
    }

    /// Starts a project from a template, asking first if unsaved work would be lost.
    pub(crate) fn start_from(&mut self, template: PathBuf) {
        self.project_templates.wanted = Some(template);
        self.leave_for(Leave::Template);
    }

    /// Opens the template asked for as a project of no name yet, so saving it never changes the template.
    pub(super) fn open_template_wanted(&mut self) {
        let Some(path) = self.project_templates.wanted.take() else { return };
        let read = crate::platform::read_to_string(&path).map_err(|e| tf!("Could not open {}: {e}", path.display()));
        match read.and_then(|text| Doc::from_text(&text).map_err(|why| why.say(&path))) {
            Ok(mut doc) => {
                doc.leave_out_impossible();
                self.notes_open = doc.notes.starts_with('.');
                self.doc = doc;
                self.reset_state();
                self.screen = Screen::Work;
                self.recalculate(false);
                self.dirty = false;
                self.status = tf!("A new project from the template {}", title(&path));
            }
            Err(e) => self.message = Some(e),
        }
    }

    /// Keeps the project as a template of this name: what went wrong otherwise.
    fn keep_template(&mut self, name: &str) -> Result<(), String> {
        let path = place(name).ok_or_else(|| tr("Give it a name.").to_string())?;
        self.doc.keep_active_job();
        let text = self.doc.to_text()?;
        let wrote = folder().map_or(Ok(()), crate::platform::create_folder).and_then(|()| crate::platform::write(&path, text));
        wrote.map_err(|e| tf!("Could not write {}: {e}", path.display()))?;
        self.thumbs.remove(&path);
        self.status = tf!("Kept as the template {}", title(&path));
        Ok(())
    }

    pub(crate) fn keep_template_window(&mut self, ctx: &egui::Context) {
        let Some(mut name) = self.project_templates.naming.take() else { return };
        let mut open = true;
        let (mut keep, mut drop_it) = (false, false);
        egui::Window::new(tr("Save as Template"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label(tr("The whole project is kept: material, shapes, layers and toolpaths. File > New from Template starts from it."));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(tr("Name"));
                    let typed = ui.add(TextEdit::singleline(&mut name).desired_width(220.0));
                    keep = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                let there = place(&name).is_some_and(|p| p.exists());
                if there {
                    ui.colored_label(crate::ui::theme::WARNING, tr("There is a template of this name already: it will be replaced."));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    drop_it = wide(ui, tr("Cancel"), 90.0).clicked();
                    let label = if there { tr("Replace") } else { tr("Save") };
                    ui.add_enabled_ui(place(&name).is_some(), |ui| keep |= crate::ui::primary(ui, label, 100.0).clicked());
                });
            });
        if keep && place(&name).is_some() {
            match self.keep_template(&name) {
                Ok(()) => return,
                Err(e) => self.message = Some(e),
            }
        }
        if open && !drop_it {
            self.project_templates.naming = Some(name);
        }
    }

    /// The templates, as cards on the start screen: the one clicked.
    pub(crate) fn template_cards(&mut self, ui: &mut Ui, width: f32) -> Option<PathBuf> {
        let found = templates();
        if found.is_empty() {
            return None;
        }
        let mut chosen = None;
        crate::ui::bold_sized(ui, tr("Your templates"), 12.5, crate::ui::theme::MUTED());
        let card = (width - 2.0 * 10.0) / 3.0;
        for row in found.chunks(3).take(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for path in row {
                    if self.recent_card(ui, path, card) {
                        chosen = Some(path.clone());
                    }
                }
            });
        }
        ui.add_space(10.0);
        chosen
    }

    /// The common sheet sizes, and those the person keeps, in a menu: whether one was chosen.
    pub(crate) fn sheet_sizes(&mut self, ui: &mut Ui) -> bool {
        let units = self.doc.job.units;
        let kept = self
            .project_templates
            .sizes
            .get_or_insert_with(|| crate::ui::settings::read_json(SHEET_SIZES_FILE).unwrap_or_default())
            .clone();
        let now = SheetSize::of(&self.doc.job);
        let mut chosen: Option<(f64, f64, Option<f64>)> = None;
        let mut keeping = kept.clone();
        ui.menu_button(tr("Common sizes"), |ui| {
            let scale = if units == Units::Mm { 1.0 } else { 25.4 };
            let here: Vec<(usize, &SheetSize)> = kept.iter().enumerate().filter(|(_, s)| s.units == units).collect();
            for (k, s) in &here {
                ui.horizontal(|ui| {
                    let says = [s.width, s.height, s.thickness].map(crate::cam::toolpath::trim).join(" × ");
                    if size_row(ui, s.width * scale, s.height * scale, &says) {
                        chosen = Some((s.width, s.height, Some(s.thickness)));
                    }
                    if icon_button(ui, Icon::Delete, &tf!("Forget {}", says), true, false).clicked() {
                        keeping.remove(*k);
                    }
                });
            }
            if !here.is_empty() {
                ui.separator();
            }
            for (w, h) in common_sizes(units) {
                let says = format!("{} × {}", crate::cam::toolpath::trim(*w), crate::cam::toolpath::trim(*h));
                if size_row(ui, w * scale, h * scale, &says) {
                    chosen = Some((*w, *h, None));
                }
            }
            ui.separator();
            let new = !kept.contains(&now);
            if ui.add_enabled(new, egui::Button::new(tr("Keep this size in the list"))).clicked() {
                keeping.push(now);
            }
        });
        if keeping != kept {
            crate::ui::settings::write_json(SHEET_SIZES_FILE, &keeping);
            self.project_templates.sizes = Some(keeping);
        }
        let Some((w, h, t)) = chosen else { return false };
        let job = &mut self.doc.job;
        (job.width, job.height) = (w, h);
        job.thickness = t.unwrap_or(job.thickness);
        true
    }
}

/// Sizes boards are often sold or cut in, across then up.
fn common_sizes(units: Units) -> &'static [(f64, f64)] {
    match units {
        Units::Mm => &[
            (300.0, 200.0),
            (400.0, 300.0),
            (600.0, 400.0),
            (610.0, 610.0),
            (800.0, 600.0),
            (1220.0, 610.0),
            (1220.0, 1220.0),
            (2440.0, 1220.0),
            (2500.0, 1250.0),
            (3000.0, 1500.0),
        ],
        Units::Inches => {
            &[(12.0, 8.0), (12.0, 12.0), (24.0, 12.0), (24.0, 24.0), (36.0, 24.0), (48.0, 24.0), (48.0, 48.0), (96.0, 48.0), (120.0, 60.0)]
        }
    }
}

/// Where the templates are kept: none in a browser, which has no folders.
fn folder() -> Option<PathBuf> {
    if crate::platform::WEB {
        return None;
    }
    crate::ui::settings::folder().map(|f| f.join("templates"))
}

/// The file a template of this name is kept in: letters no file name can hold are left out.
fn place(name: &str) -> Option<PathBuf> {
    let clean: String = name.chars().filter(|c| !c.is_control() && !r#"/\:*?"<>|"#.contains(*c)).collect();
    let clean = clean.trim().trim_matches('.').trim();
    (!clean.is_empty()).then(|| folder().map(|f| f.join(format!("{clean}.burin"))))?
}

fn title(path: &Path) -> String {
    path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// A size in the menu: a board drawn to scale (its sides in millimetres), then what it measures.
fn size_row(ui: &mut Ui, w: f64, h: f64, says: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(170.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 5.0, crate::ui::theme::BUTTON_HOVER());
    }
    // The largest fills its box; the small ones stay visible.
    let side = |v: f64| (4.0 + 22.0 * (v / 3000.0).clamp(0.0, 1.0).sqrt()) as f32;
    let k = (28.0 / side(w)).min(18.0 / side(h)).min(1.0);
    let board = egui::Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), vec2(side(w), side(h)) * k);
    ui.painter().rect(
        board,
        1.0,
        egui::Color32::from_rgb(214, 160, 104),
        Stroke::new(1.0, egui::Color32::from_rgb(142, 92, 52)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        r.left_center() + vec2(42.0, 0.0),
        Align2::LEFT_CENTER,
        says,
        egui::FontId::proportional(13.0),
        crate::ui::theme::TEXT(),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, says));
    if resp.clicked() {
        ui.close();
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_template_starts_a_project_of_its_own() {
        let mut a = crate::ui::ui_tests::new_job();
        a.doc.job.width = 321.0;
        a.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.0, 1.0, 0.0))], crate::ui::app::Prim::Free);
        assert!(a.keep_template("  ").is_err(), "a name is needed");
        a.keep_template("Door: 1/2").expect("kept");
        let path = templates().into_iter().find(|p| title(p) == "Door 12").expect("in the list");
        let mut b = crate::ui::ui_tests::new_job();
        b.start_from(path.clone());
        assert_eq!((b.doc.job.width, b.doc.vectors.len()), (321.0, 1), "{}", b.status);
        assert_eq!((b.path.clone(), b.dirty), (None, false));
        assert!(!b.recent.contains(&path));
        std::fs::remove_file(path).unwrap();
    }
}
