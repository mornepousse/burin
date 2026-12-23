//! The Trace Bitmap form: its values, the loops they give, and the form itself.

use super::{PicturesState, DEFAULT_FADE};
use crate::geom::Path;
use crate::project::pictures::{sort_black_white, sort_colors, trace_color, Sorted, TraceFit};
use crate::project::{Doc, Prim};
use crate::ui::app::*;
use crate::ui::files::importing::PICTURES;
use crate::ui::icons::Icon;
use crate::ui::{bold, card, labelled, labelled_from, theme, title_card, wide};
use egui::{vec2, Color32, RichText, Sense, Ui};
use std::sync::Arc;

/// How closely a trace follows the picture's corners to begin with, from 0 (loose) to 1 (tight).
const DEFAULT_CORNER: f32 = 0.82;

/// The patches a trace ignores to begin with: those smaller than this many pixels across.
const DEFAULT_NOISE: f32 = 2.0;

/// The values of the open Trace Bitmap form.
#[derive(Clone, Debug)]
pub(crate) struct TraceForm {
    pub color: bool,
    pub colors: usize,
    pub threshold: f32,
    pub corner: f32,
    pub noise: f32,
    pub group: bool,
    pub sorted: Option<Sorted>,
    pub sorted_for: (usize, bool, usize, u32),
    pub ticked: Vec<bool>,
    pub preview: Arc<Vec<Path>>,
}

impl TraceForm {
    pub(crate) fn new() -> Self {
        TraceForm {
            color: false,
            colors: 4,
            threshold: 0.5,
            corner: DEFAULT_CORNER,
            noise: DEFAULT_NOISE,
            group: false,
            sorted: None,
            sorted_for: (usize::MAX, false, 0, 0),
            ticked: Vec::new(),
            preview: Arc::new(Vec::new()),
        }
    }
}

impl ToolInHand {
    pub(in crate::ui) fn start_trace(&mut self, layout: &mut WindowLayout) {
        self.tool = Tool2::Select;
        layout.left_tab = LeftTab::Drawing;
        self.form = LeftForm::Trace(Box::new(TraceForm::new()));
        layout.view3d = false;
    }
}

impl PicturesState {
    /// Sorts the picture's colours again if the settings that decide them changed.
    pub(in crate::ui) fn refresh_sorting(&mut self, work: &mut Work, f: &mut TraceForm) {
        let key = (self.active, f.color, f.colors, f.threshold.to_bits());
        if f.sorted_for == key && f.sorted.is_some() {
            return;
        }
        let Some(img) = self.bitmap_image(work, self.active) else {
            f.sorted = None;
            return;
        };
        let sorted = if f.color { sort_colors(&img, f.colors) } else { sort_black_white(&img, f.threshold) };
        // Everything but the lightest colour: that one is usually the background.
        let lightest = (0..sorted.palette.len()).max_by_key(|k| sorted.palette[*k].iter().map(|v| *v as u32).sum::<u32>()).unwrap_or(0);
        f.ticked = (0..sorted.palette.len()).map(|k| k != lightest).collect();
        f.sorted = Some(sorted);
        f.sorted_for = key;
        f.preview = Arc::new(Vec::new());
    }

    /// The loops the current settings give, one list per ticked colour.
    fn traced_loops(&self, doc: &Doc, f: &TraceForm) -> Vec<Vec<Path>> {
        let (Some(sorted), Some(b)) = (&f.sorted, doc.bitmaps.get(self.active)) else { return Vec::new() };
        let fit = TraceFit { at: b.at, width: b.width, corner: f.corner as f64, noise: f.noise as f64 };
        (0..sorted.palette.len())
            .filter(|k| f.ticked.get(*k).copied().unwrap_or(false))
            .map(|k| {
                let mut loops = trace_color(sorted, k as u8, fit);
                if let Some(tall) = self.picture_tall(doc, self.active).filter(|_| b.angle != 0.0) {
                    let middle = [b.at[0] + b.width / 2.0, b.at[1] + tall / 2.0];
                    for q in loops.iter_mut().flat_map(|l| l.pts.iter_mut()) {
                        *q = crate::cam::photo::turned(*q, middle, b.angle);
                    }
                }
                loops
            })
            .collect()
    }

    /// Makes vectors from the picture. Returns how many outlines were added.
    pub(in crate::ui) fn apply_trace(&self, work: &mut Work, f: &TraceForm) -> usize {
        let colors = self.traced_loops(&work.doc, f);
        let total: usize = colors.iter().map(Vec::len).sum();
        if total == 0 {
            work.notices.status = crate::i18n::tr("Nothing to trace with these settings. Tick a colour, or lower the noise filter.").into();
            return 0;
        }
        work.checkpoint();
        work.selection.shapes.clear();
        for loops in colors.into_iter().filter(|l| !l.is_empty()) {
            if f.group {
                let id = work.doc.add_vector(loops, Prim::Free);
                work.selection.shapes.push(id);
            } else {
                for l in loops {
                    let id = work.doc.add_vector(vec![l], Prim::Free);
                    work.selection.shapes.push(id);
                }
            }
        }
        work.notices.status = tn!(total, "Traced {total} outline.", "Traced {total} outlines.");
        total
    }

    /// The first card of the trace form: which picture, bringing one in or taking it away, and where it lies.
    fn trace_bitmap_card(
        &mut self,
        work: &mut Work,
        layout: &mut WindowLayout,
        ui: &mut Ui,
        f: &mut TraceForm,
        has_bitmap: bool,
        unit: &str,
    ) {
        ui.spacing_mut().item_spacing.y = 3.0;
        crate::ui::small_caps(ui, crate::i18n::tr("Bitmap"));
        self.traced_bitmap_choice(&work.doc, ui);
        self.import_or_remove_bitmap(work, layout, ui, f, has_bitmap);
        let i = self.active;
        let zero = work.doc.job.origin();
        if let Some(b) = work.doc.bitmaps.get_mut(i) {
            let was = (b.at, b.width, b.angle);
            ui.horizontal(|ui| {
                labelled_from(ui, "X", 10.0, &mut b.at[0], zero[0], 52.0, "");
                labelled_from(ui, "Y", 10.0, &mut b.at[1], zero[1], 52.0, "");
            });
            labelled(ui, crate::i18n::tr("Width"), 34.0, &mut b.width, 60.0, unit);
            b.width = b.width.max(1e-3);
            labelled(ui, crate::i18n::tr("Turned by"), 34.0, &mut b.angle, 48.0, "°");
            if was != (b.at, b.width, b.angle) {
                f.preview = Arc::new(Vec::new());
            }
        }
    }

    /// Which of the job's pictures is traced: a list when there are several, else its name.
    fn traced_bitmap_choice(&mut self, doc: &Doc, ui: &mut Ui) {
        if doc.bitmaps.len() > 1 {
            let names: Vec<String> = doc.bitmaps.iter().map(|b| b.name.clone()).collect();
            let shown = names.get(self.active).cloned().unwrap_or_default();
            egui::ComboBox::from_id_salt("bitmap_choice").selected_text(shown).width(ui.available_width() - 8.0).truncate().show_ui(
                ui,
                |ui| {
                    for (i, n) in names.iter().enumerate() {
                        ui.selectable_value(&mut self.active, i, n.as_str());
                    }
                },
            );
        } else if let Some(b) = doc.bitmaps.first() {
            ui.add(egui::Label::new(b.name.as_str()).truncate());
        }
    }

    /// The buttons that bring a picture in from a file and take the traced one away.
    fn import_or_remove_bitmap(&mut self, work: &mut Work, layout: &mut WindowLayout, ui: &mut Ui, f: &mut TraceForm, has_bitmap: bool) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("Import Bitmap...")).clicked() {
                if let Some(path) = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Picture"), &PICTURES).pick_file() {
                    if let Err(e) = self.import_bitmap(work, layout, &path) {
                        work.notices.message = Some(e);
                    }
                }
            }
            if ui.add_enabled(has_bitmap, egui::Button::new(crate::i18n::tr("Remove"))).clicked() {
                work.checkpoint();
                work.doc.bitmaps.remove(self.active);
                self.active = 0;
                f.sorted = None;
            }
        });
    }

    /// The last card of the trace form: how closely to follow corners, the noise ignored, the
    /// picture's fading, and whether the outlines are grouped.
    fn trace_fit_card(&self, work: &mut Work, ui: &mut Ui, f: &mut TraceForm, has_bitmap: bool) {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.spacing_mut().slider_width = 130.0;
        corner_fit_fields(ui, f);
        ui.separator();
        noise_filter_fields(ui, f);
        ui.separator();
        self.bitmap_fading_fields(work, ui, has_bitmap);
        ui.separator();
        ui.checkbox(&mut f.group, crate::i18n::tr("Group vectors"));
    }

    /// How faded the traced picture is shown, and the button that puts it back as it starts.
    fn bitmap_fading_fields(&self, work: &mut Work, ui: &mut Ui, has_bitmap: bool) {
        let i = self.active;
        ui.horizontal_wrapped(|ui| {
            crate::ui::small_caps(ui, crate::i18n::tr("Bitmap"));
            if ui.add_enabled(has_bitmap, egui::Button::new(crate::i18n::tr("Default Fading"))).clicked() {
                if let Some(b) = work.doc.bitmaps.get_mut(i) {
                    b.fade = DEFAULT_FADE;
                }
            }
        });
        slider_ends(ui, crate::i18n::tr("None"), crate::i18n::tr("Full"));
        let mut fade = work.doc.bitmaps.get(i).map_or(DEFAULT_FADE, |b| b.fade);
        if ui
            .add_enabled(
                has_bitmap,
                egui::Slider::new(&mut fade, 0.0..=1.0).custom_formatter(|v, _| tf!("{}%", format!("{:.0}", v * 100.0))),
            )
            .changed()
        {
            if let Some(b) = work.doc.bitmaps.get_mut(i) {
                b.fade = fade;
            }
        }
    }
}

pub(in crate::ui::drawing) fn trace_form(
    board: &mut DrawingBoard,
    work: &mut Work,
    layout: &mut WindowLayout,
    ui: &mut Ui,
    mut f: TraceForm,
) {
    board.pictures.refresh_sorting(work, &mut f);
    let has_bitmap = work.doc.bitmaps.get(board.pictures.active).is_some();
    let closing = crate::ui::head_with_close(ui, |ui| title_card(ui, Icon::Trace, crate::i18n::tr("Trace Bitmap")));
    let unit = work.doc.job.unit();
    card(ui, |ui| board.pictures.trace_bitmap_card(work, layout, ui, &mut f, has_bitmap, unit));
    card(ui, |ui| trace_colors_card(ui, &mut f));
    let before = (f.corner, f.noise, f.group);
    card(ui, |ui| board.pictures.trace_fit_card(work, ui, &mut f, has_bitmap));
    if before.0 != f.corner || before.1 != f.noise {
        f.preview = Arc::new(Vec::new());
    }
    let ready = has_bitmap && f.sorted.is_some();
    if ui.add_enabled(ready, egui::Button::new(crate::i18n::tr("Preview")).min_size(vec2(ui.available_width() - 4.0, 20.0))).clicked() {
        f.preview = Arc::new(board.pictures.traced_loops(&work.doc, &f).into_iter().flatten().collect());
        work.notices.status = tn!(f.preview.len(), "{} outline would be made.", "{} outlines would be made.", f.preview.len());
    }
    let (close, apply) = close_and_apply(ui, ready);
    let close = close || closing;
    if apply && board.pictures.apply_trace(work, &f) > 0 {
        f.preview = Arc::new(Vec::new());
    }
    board.pictures.trace_preview = f.preview.clone();
    if close {
        board.in_hand.form = LeftForm::None;
        board.pictures.trace_preview = Arc::new(Vec::new());
    } else if matches!(board.in_hand.form, LeftForm::Trace(_)) {
        board.in_hand.form = LeftForm::Trace(Box::new(f));
    }
}

/// The second card of the trace form: colour or black and white, and the colours to trace.
fn trace_colors_card(ui: &mut Ui, f: &mut TraceForm) {
    ui.spacing_mut().item_spacing.y = 3.0;
    crate::ui::small_caps(ui, crate::i18n::tr("Type of tracing to use"));
    ui.radio_value(&mut f.color, true, crate::i18n::tr("Color"));
    ui.radio_value(&mut f.color, false, crate::i18n::tr("Black / White"));
    if f.color {
        bold(ui, crate::i18n::tr("Number of Colors"));
        let mut n = f.colors as f32;
        ui.spacing_mut().slider_width = 150.0;
        slider_ends(ui, "Min", "Max");
        if ui.add(egui::Slider::new(&mut n, 2.0..=16.0).step_by(1.0).fixed_decimals(0)).changed() {
            f.colors = n as usize;
        }
    } else {
        bold(ui, crate::i18n::tr("Threshold"));
        ui.spacing_mut().slider_width = 150.0;
        slider_ends(ui, crate::i18n::tr("Dark"), crate::i18n::tr_in("not dark", "Light"));
        ui.add(egui::Slider::new(&mut f.threshold, 0.02..=0.98).custom_formatter(|v, _| tf!("{}%", format!("{:.0}", v * 100.0))));
    }
    crate::ui::small_caps(ui, crate::i18n::tr("Colors to fit vectors to..."));
    match &f.sorted {
        Some(s) => {
            let palette = s.palette.clone();
            traced_color_ticks(ui, f, &palette);
        }
        None => {
            bold(ui, crate::i18n::tr("No bitmap selected"));
            ui.label(RichText::new(crate::i18n::tr("Import a picture to fit vectors to.")).color(theme::MUTED()));
        }
    }
}

/// A tick box beside each colour the picture was sorted into: the ticked ones are traced.
fn traced_color_ticks(ui: &mut Ui, f: &mut TraceForm, palette: &[[u8; 3]]) {
    ui.horizontal_wrapped(|ui| {
        for (k, c) in palette.iter().enumerate() {
            let mut on = f.ticked.get(k).copied().unwrap_or(false);
            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
            ui.painter().rect_stroke(r, 2.0, egui::Stroke::new(1.0, theme::LINE()), egui::StrokeKind::Inside);
            if ui.checkbox(&mut on, "").changed() {
                if let Some(t) = f.ticked.get_mut(k) {
                    *t = on;
                }
                f.preview = Arc::new(Vec::new());
            }
        }
    });
}

/// How closely the trace follows the picture's corners, with the button that puts it back as it starts.
fn corner_fit_fields(ui: &mut Ui, f: &mut TraceForm) {
    ui.horizontal_wrapped(|ui| {
        bold(ui, crate::i18n::tr("Corner Fit"));
        if ui.button(crate::i18n::tr("Default Corner Fit")).clicked() {
            f.corner = DEFAULT_CORNER;
        }
    });
    slider_ends(ui, crate::i18n::tr("Loose"), crate::i18n::tr("Tight"));
    ui.add(egui::Slider::new(&mut f.corner, 0.0..=1.0).custom_formatter(|v, _| tf!("{}%", format!("{:.0}", v * 100.0))));
}

/// The size of the patches a trace ignores, with the button that puts it back as it starts.
fn noise_filter_fields(ui: &mut Ui, f: &mut TraceForm) {
    ui.horizontal_wrapped(|ui| {
        bold(ui, crate::i18n::tr("Noise Filter"));
        if ui.button(crate::i18n::tr("Default Noise")).clicked() {
            f.noise = DEFAULT_NOISE;
        }
    });
    slider_ends(ui, crate::i18n::tr("1 Pixel"), crate::i18n::tr("10 Pixels"));
    ui.add(egui::Slider::new(&mut f.noise, 1.0..=10.0).step_by(1.0).fixed_decimals(0));
}

/// The Apply and Close buttons at the foot of the trace form, Apply on the left as in every
/// form: which was clicked.
fn close_and_apply(ui: &mut Ui, ready: bool) -> (bool, bool) {
    let mut close = false;
    let mut apply = false;
    ui.horizontal(|ui| {
        apply = ui
            .add_enabled(
                ready,
                egui::Button::new(RichText::new(crate::i18n::tr("Apply")).color(theme::ON_ACCENT).strong())
                    .fill(theme::ACCENT)
                    .min_size(vec2(74.0, 22.0)),
            )
            .clicked();
        ui.add_space((ui.available_width() - 80.0).max(0.0));
        close = wide(ui, crate::i18n::tr("Close"), 74.0).clicked();
    });
    (close, apply)
}

/// The small words at each end of a slider.
fn slider_ends(ui: &mut Ui, low: &str, high: &str) {
    let width = ui.spacing().slider_width;
    ui.allocate_ui_with_layout(vec2(width, 12.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        ui.label(RichText::new(low).size(10.5).color(theme::MUTED()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(high).size(10.5).color(theme::MUTED()));
        });
    });
}
