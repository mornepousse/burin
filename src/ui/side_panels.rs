//! `SidePanels`: how wide the two side panels are, and the edges dragged to change it.

use crate::ui::app::*;
use crate::ui::theme::{self, ACCENT};
use crate::ui::{label_widget, RAIL_W};
use egui::{pos2, vec2, Rect, Sense, Stroke, Ui};

/// Where the widths are kept between runs, among the settings.
const KEPT_AS: &str = "panel-widths.json";
/// The left panel's usual width, in points.
const LEFT_USUAL: f32 = 272.0;
/// The right panel's usual width, in points: the toolpaths', wherever it sits.
const RIGHT_USUAL: f32 = 306.0;
/// The narrowest the drawing tools go: two columns of icons, in points.
const TOOLS_NARROWEST: f32 = 76.0;
/// The narrowest a form or a list of the left panel stays usable, in points.
const LEFT_NARROWEST: f32 = 240.0;
/// The narrowest the toolpath panel stays usable, in points.
const RIGHT_NARROWEST: f32 = 272.0;
/// The widest either panel goes, in points.
const WIDEST: f32 = 520.0;
/// The room a panel dragged wide always leaves to the view, in points.
const VIEW_ROOM: f32 = 340.0;

/// One of the two panels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PanelSide {
    /// The drawing tools, the 3D model, the library and the layers.
    Left,
    /// The toolpaths: on the right, or on the left in Machining.
    Right,
}

impl PanelSide {
    /// What its edge is called.
    pub(super) fn edge_name(self) -> &'static str {
        match self {
            PanelSide::Left => crate::i18n::tr("Edge of the left panel"),
            PanelSide::Right => crate::i18n::tr("Edge of the toolpath panel"),
        }
    }
}

/// How wide each side panel was left, kept between runs.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Widths {
    left: f32,
    right: f32,
}

impl Default for Widths {
    fn default() -> Self {
        Widths { left: LEFT_USUAL, right: RIGHT_USUAL }
    }
}

impl Widths {
    fn of(&self, side: PanelSide) -> f32 {
        match side {
            PanelSide::Left => self.left,
            PanelSide::Right => self.right,
        }
    }
}

/// How wide the side panels are.
#[derive(Default)]
pub(super) struct SidePanels {
    widths: Widths,
    /// The panel whose edge is being dragged, and how wide it was at the start.
    dragging: Option<(PanelSide, f32)>,
}

impl SidePanels {
    /// The widths kept from last time, or the usual ones.
    pub(super) fn load() -> Self {
        crate::ui::settings::read(KEPT_AS).map(|text| SidePanels::from_text(&text)).unwrap_or_default()
    }

    /// The widths as they are kept; whatever can't be read is the usual width.
    pub(super) fn from_text(text: &str) -> Self {
        SidePanels { widths: serde_json::from_str(text).unwrap_or_default(), dragging: None }
    }

    /// The widths, as they are kept.
    pub(super) fn to_text(&self) -> String {
        serde_json::to_string_pretty(&self.widths).unwrap_or_default()
    }

    /// The width asked for, whatever what shows in the panel needs.
    pub(super) fn chosen(&self, side: PanelSide) -> f32 {
        self.widths.of(side)
    }

    /// Asks for a width.
    pub(super) fn choose(&mut self, side: PanelSide, width: f32) {
        match side {
            PanelSide::Left => self.widths.left = width,
            PanelSide::Right => self.widths.right = width,
        }
    }

    fn keep(&self) {
        crate::ui::settings::write(KEPT_AS, self.to_text());
    }
}

impl WindowLayout {
    /// How wide a side panel is now: as wide as it was left, or wider while what it shows needs more.
    pub(super) fn panel_width(&self, drawing: &DrawingBoard, machining: &Machining, side: PanelSide, window: f32) -> f32 {
        self.allowed_width(drawing, machining, side, window, self.side_panels.chosen(side))
    }

    /// `wanted` kept between the narrowest what shows can do with and the widest the window leaves.
    fn allowed_width(&self, drawing: &DrawingBoard, machining: &Machining, side: PanelSide, window: f32, wanted: f32) -> f32 {
        let narrowest = self.narrowest(drawing, side);
        let widest = (window - RAIL_W - self.other_panel(machining, side) - VIEW_ROOM).clamp(narrowest, WIDEST);
        // A width kept by hand in the settings may be no number at all.
        if wanted.is_finite() {
            wanted.clamp(narrowest, widest)
        } else {
            narrowest
        }
    }

    /// The room the panel on the other side takes, as it was left.
    fn other_panel(&self, machining: &Machining, side: PanelSide) -> f32 {
        match (side, self.persona) {
            (PanelSide::Left, Persona::Both) if machining.right_open => self.side_panels.chosen(PanelSide::Right),
            (PanelSide::Right, Persona::Both) if self.left_open => self.side_panels.chosen(PanelSide::Left),
            _ => 0.0,
        }
    }

    /// The narrowest a panel may be with what it shows now: the drawing tools take little room,
    /// a form takes more.
    fn narrowest(&self, drawing: &DrawingBoard, side: PanelSide) -> f32 {
        match side {
            PanelSide::Left if self.only_drawing_tools(drawing) => TOOLS_NARROWEST,
            PanelSide::Left => LEFT_NARROWEST,
            PanelSide::Right => RIGHT_NARROWEST,
        }
    }

    /// Whether the left panel shows the drawing tools alone: no form, and no tool with a panel of its own.
    fn only_drawing_tools(&self, drawing: &DrawingBoard) -> bool {
        let tool_panel = matches!(drawing.in_hand.tool, Tool2::Measure | Tool2::Pencil | Tool2::Nodes) && self.drawing_here();
        self.left_tab == LeftTab::Drawing && matches!(drawing.in_hand.form, LeftForm::None) && !tool_panel
    }

    /// The edge of a panel, dragged to change its width; a double click gives the usual one back.
    /// `panel` is where the panel is. Shown after the view, which would take the pointer otherwise.
    pub(super) fn panel_edge(&mut self, drawing: &DrawingBoard, machining: &Machining, ui: &mut Ui, side: PanelSide, panel: Rect) {
        let window = ui.max_rect().width();
        // Dragged to the right, a panel at the left gets wider and one at the right narrower.
        let at_left = side == PanelSide::Left || self.persona == Persona::Machining;
        let (x, way) = if at_left { (panel.right(), 1.0) } else { (panel.left(), -1.0) };
        let grip = Rect::from_min_max(pos2(x - 3.0, panel.top()), pos2(x + 4.0, panel.bottom()));
        let resp = ui.interact(grip, ui.make_persistent_id(("panel-edge", side.edge_name())), Sense::click_and_drag());
        label_widget(&resp, side.edge_name());
        if resp.drag_started() {
            self.side_panels.dragging = Some((side, panel.width()));
        }
        if let Some((_, from)) = self.side_panels.dragging.filter(|(s, _)| *s == side && resp.dragged()) {
            let moved = ui.input(|i| i.pointer.latest_pos().zip(i.pointer.press_origin()).map_or(0.0, |(at, start)| at.x - start.x));
            let width = self.allowed_width(drawing, machining, side, window, from + moved * way);
            self.side_panels.choose(side, width);
        }
        if resp.drag_stopped() && self.side_panels.dragging.take().is_some() {
            self.side_panels.keep();
        }
        if resp.double_clicked() {
            self.side_panels.choose(side, Widths::default().of(side));
            self.side_panels.keep();
        }
        paint_edge(ui, x, &resp, panel);
        resp.on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text(crate::i18n::tr("Drag to make the panel narrower or wider. Double-click for its usual width."));
    }
}

/// Three dots halfway down the edge, where it can be taken hold of; the whole edge lit under the pointer.
fn paint_edge(ui: &Ui, x: f32, resp: &egui::Response, panel: Rect) {
    let lit = resp.hovered() || resp.dragged();
    if lit {
        ui.painter().line_segment([pos2(x, panel.top()), pos2(x, panel.bottom())], Stroke::new(2.0, ACCENT));
    }
    for k in [-1.0, 0.0, 1.0] {
        let dot = pos2(x, panel.center().y) + vec2(0.0, k * 6.0);
        ui.painter().circle_filled(dot, 1.6, if lit { ACCENT } else { theme::MUTED() });
    }
}
