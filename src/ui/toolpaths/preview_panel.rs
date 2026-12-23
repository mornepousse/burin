//! The simulation panel: the player bar, carving controls, cut areas and notes.

use crate::i18n::tr;
use crate::project::Doc;
use crate::ui::app::{CarveState, Model3d, Selection, WindowLayout, Work};
use crate::ui::files::carved_parts;
use crate::ui::icons::{self, Icon};
use crate::ui::model::boardpicture;
use crate::ui::model::view3d::SurfaceState;
use crate::ui::theme::{self, ACCENT, LINE, MUTED, TEXT};
use crate::ui::toolpaths::toolpath_list::board_layers_card;
use crate::ui::*;
use egui::{pos2, vec2, Frame, Margin, Rect, RichText, Sense, Shape, Stroke, Ui};

impl Model3d {
    /// Start over, undo, save a picture, and the exports.
    fn preview_buttons(&mut self, work: &mut Work, files: &mut ProjectFiles, ui: &mut Ui) {
        let has_sim = self.view.carve.sim.is_some();
        ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if worded_button(ui, has_sim, Icon::JobSetup, tr("Start over")).on_hover_text(tr("Back to the uncut board")).clicked() {
                    self.view.reset_preview();
                }
                if worded_button(ui, has_sim, Icon::Undo, tr("Undo last")).clicked() {
                    self.view.undo_preview();
                }
                if worded_button(ui, true, Icon::Save, tr("Save picture...")).clicked() {
                    self.view.save_preview = crate::platform::FileDialog::new().add_filter(tr("Picture"), &["png"]).set_file_name("preview.png").save_file();
                }
                if worded_button(ui, !work.doc.toolpaths.is_empty(), Icon::Export, tr("Export pieces (STEP, STL)..."))
                    .on_hover_text(tr("Each part the toolpaths cut out, as a solid in millimetres, in a new folder of the name you give (STEP and STL), named after its piece in the drawing: its outline from the drawing, less its holes, pockets, drillings and grooves cut flat to their depth, as a CAD program models it. A name already taken gets a number, nothing is written over. V-carves and 3D are left out. Burin's own extra."))
                    .clicked()
                {
                    carved_parts::export_carved_pieces(work);
                }
                // A web page can't start a program.
                if !crate::platform::WEB && worded_button(ui, !work.doc.toolpaths.is_empty() && files.solidcraft_job.is_none(), Icon::Export, tr("Open in SolidCraft..."))
                    .on_hover_text(tr("The same parts as a SolidCraft design you can change: a thickness parameter and one per depth, each part a component with its outline sketched in lines, arcs and circles and extruded, its pockets, drillings and grooves sketched and cut down from the top. Change a parameter in SolidCraft and the parts follow. Opens in SolidCraft when it is on this computer. Burin's own extra."))
                    .clicked()
                {
                    files.open_in_solidcraft(work);
                }
            });
    }
}

impl CarveState {
    /// What the cut areas are coloured with: the board, one colour, or the toolpath's own.
    fn cut_areas(&mut self, work: &mut Work, ui: &mut Ui) {
        crate::ui::small_caps(ui, tr("Cut areas"));
        let chosen = match self.machined {
            Machined::Material => 0,
            Machined::Global => 1,
            Machined::Toolpath => 2,
        };
        if let Some(k) = pictured_pills(
            ui,
            &[
                (Some(Pic::CutBoard), tr("as the board")),
                (Some(Pic::CutOneColour), tr("one colour")),
                (Some(Pic::CutByToolpath), tr("by toolpath")),
            ],
            chosen,
        ) {
            self.machined = [Machined::Material, Machined::Global, Machined::Toolpath][k];
        }
        match self.machined {
            Machined::Global => {
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut self.fill);
                    if ui.small_button(tr("Give it to every toolpath")).clicked() {
                        for t in &mut work.doc.toolpaths {
                            t.color = self.fill;
                        }
                    }
                });
            }
            Machined::Toolpath => {
                ui.horizontal(|ui| {
                    let mut chosen = work.selection.toolpath.and_then(|i| work.doc.toolpaths.get(i)).map(|t| t.color).unwrap_or(self.fill);
                    if ui.color_edit_button_srgb(&mut chosen).changed() {
                        if let Some(tp) = work.selection.toolpath.and_then(|i| work.doc.toolpaths.get_mut(i)) {
                            tp.color = chosen;
                        }
                    }
                    ui.label(RichText::new(tr("the selected toolpath's colour")).size(11.0).color(MUTED()));
                });
            }
            Machined::Material => {}
        }
    }
}

impl View3d {
    fn carve_options(&mut self, layout: &mut WindowLayout, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.carve.animate, tr("Animate"));
            ui.checkbox(&mut layout.shown.tool, tr("Show the tool"));
        });
        ui.horizontal(|ui| {
            ui.label(tr("3D quality"));
            egui::ComboBox::from_id_salt("quality3d")
                .selected_text(tr(self.surface.quality.name()))
                .width(100.0)
                .show_ui(ui, |ui| self.quality_list(ui));
        });
    }
}

impl App {
    pub(super) fn preview_panel(&mut self, ui: &mut Ui) {
        // Burin's own layout: say what to carve, carve it, then a player bar; the looks of the
        // carving come last.
        let width = ui.available_width();
        Frame::new().inner_margin(Margin { left: 12, right: 12, top: 8, bottom: 6 }).show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let closing = preview_head(ui);
            self.carve_controls(ui);
            player_bar(&mut self.model3d, &self.work.doc, ui);
            self.model3d.preview_buttons(&mut self.work, &mut self.files, ui);
            preview_notes(ui, &self.model3d.view.surface);
            // How the carving looks.
            ui.add_space(4.0);
            icon_caps(ui, Icon::Eye, tr("Look"));
            ui.horizontal(|ui| {
                boardpicture::look_choice(&mut self.work, ui, true);
            });
            boardpicture::look_width(&mut self.work, ui, true);
            board_layers_card(&mut self.work.doc, ui);
            self.model3d.view.carve.cut_areas(&mut self.work, ui);
            self.model3d.view.carve_options(&mut self.layout, ui);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 80.0).max(0.0));
                if wide(ui, tr("Close"), 74.0).clicked() || closing {
                    self.machining.right = RightMode::List;
                }
            });
        });
    }

    /// What to carve (the selected toolpath, the visible ones, all, or both faces) and the button that carves it.
    fn carve_controls(&mut self, ui: &mut Ui) {
        // In a two-sided job these are the active side's toolpaths, as the list shows.
        let all: Vec<usize> =
            (0..self.work.doc.toolpaths.len()).filter(|i| self.work.doc.side().has_toolpath(&self.work.doc.toolpaths[*i])).collect();
        let visible: Vec<usize> = all.iter().copied().filter(|i| self.work.doc.toolpaths[*i].visible).collect();
        let two = self.work.doc.job.two_sided && !self.work.doc.toolpaths.is_empty();
        let scope = carve_scope(&self.work.selection, ui, two);
        let can = match scope {
            0 => self.work.selection.toolpath.is_some(),
            1 => !visible.is_empty(),
            2 => !all.is_empty(),
            _ => two,
        };
        if carve_button(ui, can).clicked() {
            if scope < 3 {
                // One side at a time again: a carve that joined both is started afresh.
                if scope > 0 && self.model3d.view.carve.floor.take().is_some() {
                    self.model3d.view.carve.sim = None;
                }
            }
            match scope {
                0 => {
                    if let Some(i) = self.work.selection.toolpath {
                        self.preview(vec![i]);
                    }
                }
                1 => self.preview(visible.clone()),
                2 => self.preview(all.clone()),
                _ => self.preview_all_sides(),
            }
        }
    }
}

/// The pills that choose what to carve: 0 the selected toolpath, 1 the visible ones, 2 all, 3 both faces.
fn carve_scope(selection: &Selection, ui: &mut Ui, two: bool) -> usize {
    let scope_id = ui.make_persistent_id("carve-scope");
    let default_scope = if selection.toolpath.is_some() { 0 } else { 1 };
    let mut scope: usize = ui.data(|d| d.get_temp(scope_id)).unwrap_or(default_scope);
    if scope == 3 && !two {
        scope = 2;
    }
    icon_caps(ui, Icon::TpPocket, tr("Carve"));
    let mut options = vec![
        (Some(Pic::Icon(Icon::TpProfile)), tr("Selected")),
        (Some(Pic::Icon(Icon::Eye)), tr("Visible")),
        (Some(Pic::Icon(Icon::SelectAll)), tr("All")),
    ];
    if two {
        options.push((Some(Pic::TwoFaces), tr("Both faces")));
    }
    if let Some(k) = pictured_pills(ui, &options, scope) {
        scope = k;
    }
    ui.data_mut(|d| d.insert_temp(scope_id, scope));
    scope
}

/// The simulation's title.
/// The panel's title. Whether its cross was clicked.
fn preview_head(ui: &mut Ui) -> bool {
    head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Preview, true);
        bold_sized(ui, tr("Simulation"), 15.0, TEXT());
    })
}

/// The big button that starts carving, with a play mark before its words.
fn carve_button(ui: &mut Ui, can: bool) -> egui::Response {
    let carve = ui.add_enabled(
        can,
        egui::Button::new(RichText::new(format!("        {}", tr("Carve it"))).color(theme::ON_ACCENT).strong())
            .fill(ACCENT)
            .min_size(vec2(ui.available_width(), 28.0)),
    );
    label_widget(&carve, tr("Carve it"));
    // A play mark before the words, drawn as the font has none.
    let tip = pos2(carve.rect.left() + 20.0, carve.rect.center().y);
    let colour = if can { theme::ON_ACCENT } else { MUTED() };
    ui.painter().add(Shape::convex_polygon(
        vec![tip + vec2(-9.0, -6.0), tip + vec2(0.0, 0.0), tip + vec2(-9.0, 6.0)],
        colour,
        Stroke::NONE,
    ));
    carve
}

/// A hint about offcuts, and how long the last picture took.
fn preview_notes(ui: &mut Ui, surface: &SurfaceState) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::Select, true);
        ui.add(
            egui::Label::new(RichText::new(tr("Double-click a loose offcut in the 3D view to take it away.")).size(11.0).color(MUTED()))
                .wrap(),
        );
    });
    if let Some(picture) = surface.picture_seconds {
        let whole = surface.preview_seconds.map_or(String::new(), |s| tf!(", whole preview {s:.1} s"));
        ui.label(RichText::new(tf!("Last picture {picture:.1} s{whole}")).size(11.0).color(MUTED()));
    }
}

/// The player: one rounded bar, its speed beside it.
fn player_bar(model3d: &mut Model3d, doc: &Doc, ui: &mut Ui) {
    let running = !model3d.view.carve.anim.queue.is_empty();
    Frame::new().fill(theme::INPUT()).corner_radius(14).inner_margin(Margin::symmetric(6, 3)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, tip) in [
                (Icon::Rewind, tr("Back to start")),
                (Icon::Play, tr("Play")),
                (Icon::Pause, tr("Pause")),
                (Icon::Step, tr("Step")),
                (Icon::End, tr("Go to end")),
            ] {
                let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 22.0), if running { Sense::click() } else { Sense::hover() });
                if resp.hovered() && running {
                    ui.painter().circle_filled(rect.center(), 11.0, theme::BUTTON());
                }
                icons::paint(ui.painter(), Rect::from_center_size(rect.center(), vec2(15.0, 15.0)), icon, running);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, running, tip));
                if resp.on_hover_text(tip).clicked() {
                    player_action(model3d, doc, icon);
                }
            }
            ui.add_space(6.0);
            ui.spacing_mut().slider_width = (ui.available_width() - 8.0).max(30.0);
            ui.spacing_mut().slider_rail_height = 3.0;
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_fill = LINE();
            w.hovered.bg_fill = LINE();
            w.active.bg_fill = LINE();
            ui.add(egui::Slider::new(&mut model3d.view.carve.speed, 0.0..=1.0).show_value(false)).on_hover_text(tr("Speed"));
        });
    });
}

/// What a button of the player does.
fn player_action(model3d: &mut Model3d, doc: &Doc, icon: Icon) {
    match icon {
        Icon::Play => {
            if model3d.view.carve.anim.at >= model3d.view.carve.anim.queue.len() {
                model3d.view.rewind_preview(doc);
            }
            model3d.view.carve.anim.playing = true;
        }
        Icon::Pause => model3d.view.carve.anim.playing = false,
        Icon::Step => {
            model3d.view.carve.anim.playing = false;
            model3d.view.carve.advance_preview(doc, 1);
            model3d.view.bump_surface();
        }
        Icon::End => model3d.view.rush_preview(doc),
        _ => model3d.view.rewind_preview(doc),
    }
}
