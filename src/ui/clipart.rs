//! The clipart tab: the folder browser and the tiles that put a picture on the job.

use crate::geom;
use crate::model3d::relief::Component;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::model::modeltools::CLIP3D_EXTENSION;
use crate::ui::panels::note;
use crate::ui::{icon_button, label_widget, theme, wide};
use egui::{vec2, Sense, Stroke, StrokeKind, Ui};
use std::path::PathBuf;

/// The clipart tab: its folders, and what is in the one chosen.
pub(in crate::ui) struct ClipartState {
    pub tab: usize,
    pub folders: Vec<PathBuf>,
    pub folder: usize,
    files: Vec<(String, Vec<geom::Path>)>,
    /// The 3D clipart in the chosen library folder, by name.
    models: Vec<(String, Vec<Component>)>,
    loaded: Option<PathBuf>,
}

impl Default for ClipartState {
    fn default() -> Self {
        ClipartState { tab: 0, folders: load_clip_folders(), folder: 0, files: Vec::new(), models: Vec::new(), loaded: None }
    }
}

impl ClipartState {
    fn reload_clip_folder(&mut self) {
        // Folder 0 is the built-in set.
        let folder = self.folder.checked_sub(1).and_then(|i| self.folders.get(i)).cloned();
        if folder == self.loaded {
            return;
        }
        self.files.clear();
        self.models.clear();
        if let Some(dir) = &folder {
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut files: Vec<_> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(CLIP3D_EXTENSION)))
                    .collect();
                files.sort();
                for f in files {
                    if let Some(c) = crate::platform::read(&f)
                        .ok()
                        .and_then(|b| crate::ui::model::modeltools::read_clip3d(&String::from_utf8_lossy(&b)).ok())
                    {
                        self.models.push((f.file_stem().unwrap_or_default().to_string_lossy().to_string(), c));
                    }
                }
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut files: Vec<_> =
                    entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dxf"))).collect();
                files.sort();
                for f in files {
                    let paths = drawn_in(&f);
                    if !paths.is_empty() {
                        self.files.push((f.file_stem().unwrap_or_default().to_string_lossy().to_string(), paths));
                    }
                }
            }
        }
        self.loaded = folder;
    }

    /// The folders' heading, with the arrows that move the chosen folder up and down the list.
    fn clip_folder_order(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            crate::ui::small_caps(ui, crate::i18n::tr("Library Folders"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_down = self.folder >= 1 && self.folder < self.folders.len();
                if icon_button(ui, Icon::Down, crate::i18n::tr("Move folder down"), can_down, false).clicked() {
                    self.folders.swap(self.folder - 1, self.folder);
                    self.folder += 1;
                    save_clip_folders(&self.folders);
                }
                let can_up = self.folder >= 2;
                if icon_button(ui, Icon::Up, crate::i18n::tr("Move folder up"), can_up, false).clicked() {
                    self.folders.swap(self.folder - 1, self.folder - 2);
                    self.folder -= 1;
                    save_clip_folders(&self.folders);
                }
            });
        });
    }

    /// The sample shapes and the folders, to choose one.
    fn clip_folder_list(&mut self, ui: &mut Ui) {
        if ui.selectable_label(self.folder == 0, crate::i18n::tr("Sample Shapes")).clicked() {
            self.folder = 0;
        }
        let names: Vec<String> = self
            .folders
            .iter()
            .map(|p| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().to_string()))
            .collect();
        for (i, n) in names.iter().enumerate() {
            if ui.selectable_label(self.folder == i + 1, n).clicked() {
                self.folder = i + 1;
            }
        }
    }

    /// Removing the chosen folder and adding one.
    fn clip_folder_buttons(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.folder > 0, egui::Button::new(crate::i18n::tr("Remove Folder"))).clicked() {
                self.folders.remove(self.folder - 1);
                self.folder = 0;
                save_clip_folders(&self.folders);
            }
            if ui.button(crate::i18n::tr("Add Folder ...")).clicked() {
                if let Some(dir) = crate::platform::FileDialog::new().pick_folder() {
                    self.folders.push(dir);
                    self.folder = self.folders.len();
                    save_clip_folders(&self.folders);
                }
            }
        });
    }
}

impl ToolInHand {
    fn insert_paths_centred(&mut self, work: &mut Work, layout: &mut WindowLayout, mut paths: Vec<geom::Path>, scale_to: Option<f64>) {
        let (w, h) = (work.doc.job.width(), work.doc.job.height());
        let Some((lo, hi)) = geom::bbox(&paths) else { return };
        let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let k = scale_to.map_or(1.0, |size| size / (hi[0] - lo[0]).max(hi[1] - lo[1]).max(geom::SAME));
        for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            *p = [w / 2.0 + (p[0] - middle[0]) * k, h / 2.0 + (p[1] - middle[1]) * k];
        }
        work.checkpoint();
        let id = work.doc.add_vector(paths, Prim::Free);
        work.selection.shapes = vec![id];
        self.tool = Tool2::Select;
        layout.view3d = false;
    }

    /// The shapes Burin comes with, three to a row.
    fn sample_clipart(&mut self, work: &mut Work, layout: &mut WindowLayout, ui: &mut Ui) {
        for row in CLIPART.chunks(3) {
            ui.horizontal(|ui| {
                for name in row {
                    let shape = clipart_shape(name);
                    if clip_tile(ui, crate::i18n::tr(name), &shape) {
                        let size = work.doc.job.width().min(work.doc.job.height()) * 0.3;
                        self.insert_paths_centred(work, layout, shape, Some(size));
                    }
                }
            });
        }
    }
}

impl App {
    pub(super) fn clipart_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.shape_windows.clipart.tab, 0, crate::i18n::tr("Library Browser"));
            ui.selectable_value(&mut self.shape_windows.clipart.tab, 1, crate::i18n::tr("Local Files"));
        });
        ui.separator();
        if self.shape_windows.clipart.tab == 1 {
            self.local_files(ui);
            return;
        }
        self.shape_windows.clipart.clip_folder_order(ui);
        self.shape_windows.clipart.clip_folder_list(ui);
        ui.add_space(theme::GAP_GROUP);
        self.shape_windows.clipart.clip_folder_buttons(ui);
        ui.separator();
        self.shape_windows.clipart.reload_clip_folder();
        if self.shape_windows.clipart.folder == 0 {
            self.drawing.in_hand.sample_clipart(&mut self.work, &mut self.layout, ui);
        } else if self.shape_windows.clipart.files.is_empty() && self.shape_windows.clipart.models.is_empty() {
            note(ui, crate::i18n::tr("No DXF or 3D clipart files in this folder."));
        } else {
            self.folder_clipart(ui);
        }
    }

    /// What the chosen folder holds, three to a row.
    fn folder_clipart(&mut self, ui: &mut Ui) {
        // 3D clipart first: each becomes a component in the middle of the job.
        let models = self.shape_windows.clipart.models.clone();
        for row in models.chunks(3) {
            ui.horizontal(|ui| {
                for (name, cs) in row {
                    let outline: Vec<geom::Path> = cs.iter().flat_map(|c| c.paths.iter().cloned()).collect();
                    if clip_tile(ui, name, &outline) {
                        self.model3d.insert_3d_clipart(&mut self.work, cs.clone());
                    }
                }
            });
        }
        let files = self.shape_windows.clipart.files.clone();
        for row in files.chunks(3) {
            ui.horizontal(|ui| {
                for (name, paths) in row {
                    if clip_tile(ui, name, paths) {
                        self.drawing.in_hand.insert_paths_centred(&mut self.work, &mut self.layout, paths.clone(), None);
                    }
                }
            });
        }
    }

    fn local_files(&mut self, ui: &mut Ui) {
        crate::ui::small_caps(ui, crate::i18n::tr("Files on this computer"));
        note(ui, crate::i18n::tr("Bring in a drawing from a DXF file. It lands in the middle of the job."));
        ui.add_space(theme::GAP_GROUP);
        if wide(ui, crate::i18n::tr("Import a File ..."), 130.0).clicked() {
            self.dialog_import();
        }
    }
}

/// The lines of a DXF file of the clipart folder; none when it can't be read.
fn drawn_in(file: &std::path::Path) -> Vec<geom::Path> {
    let Ok(bytes) = crate::platform::read(file) else { return Vec::new() };
    // Its size is chosen when it is put on the job.
    crate::import::dxfin::read(&bytes, true).map_or_else(|_| Vec::new(), |d| d.shapes.into_iter().map(|s| s.path).collect())
}

fn clip_tile(ui: &mut Ui, name: &str, paths: &[geom::Path]) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(66.0, 66.0), Sense::click());
    let line = if resp.hovered() { theme::ACCENT } else { theme::LINE() };
    ui.painter().rect(rect, 5.0, theme::INPUT(), Stroke::new(1.0, line), StrokeKind::Inside);
    if let Some((lo, hi)) = geom::bbox(paths) {
        let k = 50.0 / ((hi[0] - lo[0]).max(hi[1] - lo[1]).max(geom::SAME)) as f32;
        let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        for p in paths {
            let mut pts: Vec<egui::Pos2> =
                p.pts.iter().map(|q| rect.center() + vec2((q[0] - c[0]) as f32, -(q[1] - c[1]) as f32) * k).collect();
            if p.closed && !pts.is_empty() {
                pts.push(pts[0]);
            }
            ui.painter().add(egui::Shape::line(pts, Stroke::new(1.2, theme::TEXT())));
        }
    }
    label_widget(&resp, name);
    resp.on_hover_text(name).clicked()
}
