//! The opening screen: the ornament, the two big choices and the recent projects.

use crate::ui::icons::{self, Icon};
use crate::ui::theme::{self, CARD, LINE, PANEL, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Frame, Rect, RichText, Sense, Stroke, StrokeKind, Ui};

impl App {
    fn ornament(&mut self, ctx: &egui::Context) -> egui::TextureId {
        self.model3d
            .surface
            .ornament
            .get_or_insert_with(|| {
                // A carved rosette, lit from the top left and blended with the panel grey.
                let (w, h) = (250usize, 340usize);
                let height = |x: f32, y: f32| -> f32 {
                    let (dx, dy) = (x - 125.0, y - 180.0);
                    let r = (dx * dx + dy * dy).sqrt();
                    let a = dy.atan2(dx);
                    let disc = ((118.0 - r) / 3.0).clamp(0.0, 1.0) * 5.0 - ((104.0 - r) / 3.0).clamp(0.0, 1.0) * 3.0;
                    let petals = (84.0 * (0.72 + 0.28 * (8.0 * a).cos()) - r).clamp(0.0, 16.0);
                    let centre = (16.0 - r).clamp(0.0, 8.0) * 1.2;
                    disc + petals * 0.7 + centre
                };
                let mut pixels = Vec::with_capacity(w * h);
                for y in 0..h {
                    for x in 0..w {
                        let (fx, fy) = (x as f32, y as f32);
                        let shade = (height(fx + 1.0, fy + 1.0) - height(fx - 1.0, fy - 1.0)) * 7.0;
                        let fade = (y as f32 / 90.0).min(1.0);
                        let v = (-shade * fade * 0.35).clamp(-16.0, 34.0) + 3.0 * fade;
                        pixels.push(Color32::from_rgb(
                            (PANEL().r() as f32 + v) as u8,
                            (PANEL().g() as f32 + v) as u8,
                            (PANEL().b() as f32 + v) as u8,
                        ));
                    }
                }
                ctx.load_texture("ornament", egui::ColorImage::new([w, h], pixels), egui::TextureOptions::LINEAR)
            })
            .id()
    }

    pub(super) fn paint_ornament(&mut self, ui: &Ui, rect: Rect, top_limit: f32) {
        let tex = self.ornament(ui.ctx());
        let area = Rect::from_min_size(rect.left_bottom() - vec2(0.0, 340.0), vec2(rect.width().min(250.0), 340.0));
        // In short windows the ornament is cut off rather than running behind the controls.
        let clip = Rect::from_min_max(pos2(rect.left(), rect.top().max(area.top()).max(top_limit)), rect.max);
        ui.painter_at(clip).image(tex, area, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    /// The opening screen: just what can be done first, in the middle of the window.
    pub(super) fn start_screen(&mut self, ui: &mut Ui) {
        egui::CentralPanel::default().frame(Frame::new().fill(theme::WORKSPACE())).show(ui, |ui| {
            let whole = ui.max_rect();
            let width = 460.0_f32.min(whole.width() - 32.0);
            let recent = self.files.recent.clone();
            let cards = |n: usize| if n == 0 { 0.0 } else { 34.0 + n.div_ceil(3) as f32 * 120.0 };
            let height = 340.0 + cards(recent.len()) + cards(crate::ui::files::projtemplates::templates().len().min(6));
            let top = (whole.center().y - height / 2.0).max(whole.top() + 16.0);
            let column =
                Rect::from_min_max(pos2(whole.center().x - width / 2.0, top), pos2(whole.center().x + width / 2.0, whole.bottom()));
            let mut body = ui.new_child(egui::UiBuilder::new().max_rect(column));
            let ui = &mut body;
            self.start_heading(ui, width);
            self.update_notice(ui, width);
            ui.add_space(22.0);
            self.start_tiles(ui, width);
            ui.add_space(24.0);
            ui.spacing_mut().item_spacing.y = 8.0;
            self.recent_cards(ui, &recent, width);
            if let Some(template) = self.template_cards(ui, width) {
                self.start_from(template);
            }
            self.starter_links(ui, width);
        });
    }

    /// The logo beside the name, the line under them and the version.
    fn start_heading(&mut self, ui: &mut Ui, width: f32) {
        let (logo, _) = ui.allocate_exact_size(vec2(width, 92.0), Sense::hover());
        let picture = self.start_logo_texture(ui.ctx());
        let p = ui.painter();
        let name = p.layout_no_wrap("Burin".to_string(), FontId::proportional(64.0), TEXT());
        let left = logo.center().x - (92.0 + 18.0 + name.size().x) / 2.0;
        let square = Rect::from_min_size(pos2(left, logo.top()), vec2(92.0, 92.0));
        p.image(picture, square, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        p.galley(pos2(square.right() + 18.0, logo.center().y - name.size().y / 2.0), name, TEXT());
        let (line, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        ui.painter().text(
            line.center(),
            Align2::CENTER_CENTER,
            crate::i18n::tr("Design it, then carve it"),
            FontId::proportional(14.0),
            theme::MUTED(),
        );
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(tf!("Version {}", env!("CARGO_PKG_VERSION"))).size(12.0).color(theme::MUTED()));
        });
    }

    /// The logo as a small picture, made again when the look changes.
    fn start_logo_texture(&mut self, ctx: &egui::Context) -> egui::TextureId {
        // The logo on a cream ground in the light look, on slate in the dark one.
        if self.files.start_logo.as_ref().is_some_and(|(light, _)| *light != theme::light()) {
            self.files.start_logo = None;
        }
        let (_, picture) = self.files.start_logo.get_or_insert_with(|| {
            // Made small here, as its fine lines would shimmer if the screen did it.
            let full = if theme::light() {
                image::load_from_memory(include_bytes!("../../release/burin-light.png"))
                    .expect("the light logo is part of the program")
                    .into_rgba8()
            } else {
                let icon = crate::icon();
                image::RgbaImage::from_raw(icon.width, icon.height, icon.rgba).expect("the icon has its full size")
            };
            let small = image::imageops::resize(&full, 184, 184, image::imageops::FilterType::Lanczos3);
            let colours = egui::ColorImage::from_rgba_unmultiplied([184, 184], small.as_raw());
            (theme::light(), ctx.load_texture("burin-logo", colours, egui::TextureOptions::LINEAR))
        });
        picture.id()
    }

    /// The two large tiles: a new project, or one to open.
    fn start_tiles(&mut self, ui: &mut Ui, width: f32) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let tile = (width - 12.0) / 2.0;
            if start_tile(ui, Icon::New, crate::i18n::tr("Start a new project"), tile) {
                self.leave_for(Leave::New);
            }
            if start_tile(ui, Icon::Folder, crate::i18n::tr("Open a project"), tile) {
                self.leave_for(Leave::Open);
            }
        });
    }

    /// The projects opened lately, each as a card to open it again.
    fn recent_cards(&mut self, ui: &mut Ui, recent: &[std::path::PathBuf], width: f32) {
        if !recent.is_empty() {
            bold_sized(ui, crate::i18n::tr("Recently opened files"), 12.5, theme::MUTED());
            // Each as a card with a small drawing of it, three to a row.
            let card_w = (width - 2.0 * 10.0) / 3.0;
            for row in recent.chunks(3) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for path in row {
                        if self.recent_card(ui, path, card_w) {
                            if let Err(e) = self.open_path(path.clone()) {
                                self.work.notices.message = Some(e);
                            }
                        }
                    }
                });
            }
            ui.add_space(10.0);
        }
    }

    /// The sample, or one of the models to start from, drawn and with their toolpaths, two to a line.
    fn starter_links(&mut self, ui: &mut Ui, width: f32) {
        bold_sized(ui, crate::i18n::tr("Start from a model"), 12.5, theme::MUTED());
        let half = (width - 8.0) / 2.0;
        let mut choice: Option<Option<crate::ui::starters::Starter>> = None;
        let models: Vec<(Option<crate::ui::starters::Starter>, Icon, &str)> =
            std::iter::once((None, Icon::Sample, crate::i18n::tr("Open the sample project")))
                .chain(
                    crate::ui::starters::Starter::ALL
                        .into_iter()
                        .zip([Icon::Text, Icon::Circle, Icon::Nest])
                        .map(|(s, i)| (Some(s), i, s.name())),
                )
                .collect();
        for pair in models.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (which, icon, name) in pair {
                    ui.allocate_ui(vec2(half, 22.0), |ui| {
                        if self.start_link(ui, *icon, name) {
                            choice = Some(*which);
                        }
                    });
                }
            });
        }
        match choice {
            Some(None) => self.load_sample(),
            Some(Some(which)) => self.load_starter(which),
            None => {}
        }
    }

    /// A recent project on the start screen: its drawing on a small sheet, and its name.
    pub(super) fn recent_card(&mut self, ui: &mut Ui, path: &std::path::Path, width: f32) -> bool {
        let thumb = self.files.thumbs.entry(path.to_path_buf()).or_insert_with(|| crate::ui::thumbs::read(path)).clone();
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 112.0), Sense::click());
        ui.painter().rect(
            rect,
            8.0,
            if resp.hovered() { theme::BUTTON() } else { CARD() },
            Stroke::new(1.0, if resp.hovered() { theme::HUE_ORANGE() } else { LINE() }),
            StrokeKind::Inside,
        );
        let room = Rect::from_min_max(rect.min + vec2(8.0, 8.0), pos2(rect.right() - 8.0, rect.bottom() - 26.0));
        // Shapes off the sheet are drawn too, but never past the card.
        let p = ui.painter().with_clip_rect(room);
        match &thumb {
            Some(t) => {
                // The sheet, as wide as the job, in the room left.
                let (sw, sh) = if t.aspect >= room.width() / room.height() {
                    (room.width(), room.width() / t.aspect)
                } else {
                    (room.height() * t.aspect, room.height())
                };
                let sheet = Rect::from_center_size(room.center(), vec2(sw, sh));
                p.rect_filled(sheet, 3.0, theme::SHEET);
                let side = sw.max(sh);
                let at = |q: &[f32; 2]| pos2(sheet.left() + q[0] * side, sheet.bottom() - q[1] * side);
                for line in &t.lines {
                    p.add(egui::Shape::line(line.iter().map(at).collect(), Stroke::new(1.0, theme::SHEET_INK)));
                }
            }
            None => icons::paint(&p, Rect::from_center_size(room.center(), vec2(30.0, 30.0)), Icon::Doc, true),
        }
        // One line, cut short with an ellipsis when the name is long.
        let fits = |t: &str| ui.painter().layout_no_wrap(t.to_string(), FontId::proportional(12.0), TEXT()).size().x <= width - 16.0;
        let mut shown = name.clone();
        if !fits(&shown) {
            let mut kept: Vec<char> = name.chars().collect();
            while kept.len() > 1 {
                kept.pop();
                shown = format!("{}…", kept.iter().collect::<String>().trim_end());
                if fits(&shown) {
                    break;
                }
            }
        }
        ui.painter().text(pos2(rect.left() + 8.0, rect.bottom() - 13.0), Align2::LEFT_CENTER, shown, FontId::proportional(12.0), TEXT());
        label_widget(&resp, &name);
        resp.on_hover_text(path.display().to_string()).clicked()
    }

    fn start_link(&mut self, ui: &mut Ui, icon: Icon, label: &str) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, 6.0, CARD());
        }
        icons::paint(ui.painter(), Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(20.0, 20.0)), icon, true);
        ui.painter().text(rect.left_center() + vec2(32.0, 0.0), Align2::LEFT_CENTER, label, FontId::proportional(13.0), TEXT());
        label_widget(&resp, label);
        resp.clicked()
    }
}

/// One of the two big choices on the opening screen.
fn start_tile(ui: &mut Ui, icon: Icon, label: &str, width: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 92.0), Sense::click());
    ui.painter().rect_filled(rect, 12.0, if resp.hovered() { theme::BUTTON() } else { CARD() });
    icons::paint(ui.painter(), Rect::from_center_size(rect.center() - vec2(0.0, 16.0), vec2(30.0, 30.0)), icon, true);
    ui.painter().text(rect.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, label, FontId::proportional(13.0), TEXT());
    label_widget(&resp, label);
    resp.clicked()
}
