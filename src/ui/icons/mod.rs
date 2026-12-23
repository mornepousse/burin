//! Small tool icons drawn with lines, so no picture files are needed.

use arrange::{arrange_icons, piece_icons};
use constraints::constraint_icons;
use contents::content_icons;
use ctx::Ctx;
use edit::edit_icons;
use egui::{Color32, Painter, Rect};
use file::file_icons;
use nodes::node_icons;
use shapes::{shape_icons, text_icons};
use toolpaths::{carving_icons, toolpath_icons};
use view::{playback_icons, view_icons};

pub(super) use icon::Icon;

mod arrange;
mod constraints;
mod contents;
mod ctx;
mod edit;
mod file;
mod icon;
mod nodes;
mod shapes;
#[cfg(test)]
mod tests;
mod toolpaths;
mod view;

/// The icons' pale blue: most of the shapes they show.
const BLUE: Color32 = Color32::from_rgb(158, 186, 245);
/// A stronger blue, for a line that must stand out from the pale one.
const SKY: Color32 = Color32::from_rgb(112, 160, 236);
/// The icons' yellow: what an icon points out.
const YELLOW: Color32 = Color32::from_rgb(226, 170, 74);
/// The icons' red: marks and what is taken away.
const RED: Color32 = Color32::from_rgb(244, 118, 100);
/// The icons' plain lines: near white on the dark look, turned to ink on the light one.
const BLACK: Color32 = Color32::from_rgb(233, 235, 238);
/// Dark lines drawn on a light part of an icon.
const INK: Color32 = Color32::from_rgb(40, 34, 28);
/// The grey of a sheet or a box inside an icon.
const PAPER: Color32 = Color32::from_rgb(92, 100, 114);
/// The top of a board in an icon.
const WOOD: Color32 = Color32::from_rgb(214, 160, 104);
/// The sides and outline of a board in an icon.
const WOOD_DARK: Color32 = Color32::from_rgb(142, 92, 52);
/// The icons' main colour, the logo's orange (the name stays from when it was teal).
const TEAL: Color32 = Color32::from_rgb(255, 138, 40);
/// The plate behind some icons, and the inside of a page.
const SLATE: Color32 = Color32::from_rgb(58, 66, 80);
/// The edge of that plate, and outlines of pages and boxes.
const SLATE_EDGE: Color32 = Color32::from_rgb(96, 108, 128);

thread_local! {
    /// What the icons' teal is drawn in for now: the colour of the section they're in.
    static TINT: std::cell::Cell<Option<Color32>> = const { std::cell::Cell::new(None) };
}

/// Icons drawn from here on take this colour where they'd be teal; None for teal again.
pub(super) fn set_tint(colour: Option<Color32>) {
    TINT.with(|t| t.set(colour));
}

pub(super) fn paint(p: &Painter, rect: Rect, icon: Icon, enabled: bool) {
    let g = Ctx { p, c: rect.center(), s: rect.width().min(rect.height()) / 24.0, tint: TINT.with(|t| t.get()), enabled };
    match icon {
        Icon::New
        | Icon::Doc
        | Icon::Open
        | Icon::Folder
        | Icon::Save
        | Icon::SaveTp
        | Icon::Import
        | Icon::Export
        | Icon::Machine
        | Icon::ReliefPicture
        | Icon::ImportModel
        | Icon::JobSetup
        | Icon::Sample => file_icons(&g, icon),
        Icon::SelectAll
        | Icon::Cut
        | Icon::Copy
        | Icon::Duplicate
        | Icon::Paste
        | Icon::Undo
        | Icon::Redo
        | Icon::Variables
        | Icon::Delete
        | Icon::Trash
        | Icon::Layer
        | Icon::Up
        | Icon::Down
        | Icon::Edit
        | Icon::Pin
        | Icon::Collapse
        | Icon::CloseForm
        | Icon::Validate
        | Icon::Eye
        | Icon::EyeOff
        | Icon::Locked
        | Icon::Unlocked
        | Icon::Similar
        | Icon::Bulk => edit_icons(&g, icon),
        Icon::Circle
        | Icon::Ellipse
        | Icon::Rect
        | Icon::Polygon
        | Icon::Star
        | Icon::Lines
        | Icon::Arc
        | Icon::Pencil
        | Icon::Curve
        | Icon::Spiral
        | Icon::Dome => shape_icons(&g, icon),
        Icon::WebAddress
        | Icon::Wifi
        | Icon::Contact
        | Icon::Phone
        | Icon::TextMessage
        | Icon::Mail
        | Icon::PlaceOnEarth
        | Icon::Event
        | Icon::Payment => content_icons(&g, icon),
        Icon::Text
        | Icon::Code
        | Icon::BoxMaker
        | Icon::ButterflyKey
        | Icon::Make
        | Icon::SingleLineText
        | Icon::Measure
        | Icon::TextCurve
        | Icon::Dimension
        | Icon::Trace => text_icons(&g, icon),
        Icon::NodeSharp
        | Icon::NodeSmooth
        | Icon::NodeSmart
        | Icon::Select
        | Icon::Nodes
        | Icon::Join
        | Icon::Close
        | Icon::Weld
        | Icon::Subtract
        | Icon::Intersect
        | Icon::Offset
        | Icon::Trim
        | Icon::Fillet
        | Icon::Smooth
        | Icon::Distort => node_icons(&g, icon),
        Icon::Move
        | Icon::Scale
        | Icon::Rotate
        | Icon::Mirror
        | Icon::Align
        | Icon::BlockCopy
        | Icon::CircularCopy
        | Icon::FlipAroundX
        | Icon::FlipAroundY
        | Icon::CopyAlong
        | Icon::Nest => arrange_icons(&g, icon),
        Icon::Group | Icon::Ungroup | Icon::UngroupAll | Icon::MakePiece | Icon::SelectPiece | Icon::AdjustPiece | Icon::ReleasePiece => {
            piece_icons(&g, icon)
        }
        Icon::TpGroup
        | Icon::TpProfile
        | Icon::TpPocket
        | Icon::TpDrill
        | Icon::TpEngrave
        | Icon::TpVCarve
        | Icon::TpRough
        | Icon::TpFinish
        | Icon::Tools
        | Icon::Clock
        | Icon::Preview
        | Icon::Recalc
        | Icon::ZeroPlane => toolpath_icons(&g, icon),
        Icon::TpPrism | Icon::TpTexture | Icon::TpMoulding | Icon::TpFlute | Icon::TpThread | Icon::TpPhoto | Icon::TpChamfer => {
            carving_icons(&g, icon)
        }
        Icon::Snap
        | Icon::SnapObjects
        | Icon::Grid
        | Icon::Pan
        | Icon::ZoomBox
        | Icon::ZoomFit
        | Icon::ZoomSel
        | Icon::ShowVectors
        | Icon::ShowPaths
        | Icon::ShowModel
        | Icon::SideTop
        | Icon::SideBottom
        | Icon::TileSide
        | Icon::TileStacked
        | Icon::ViewFit
        | Icon::ViewFlat
        | Icon::ViewIso
        | Icon::ViewZ
        | Icon::ViewX
        | Icon::ViewY
        | Icon::SnapShapes => view_icons(&g, icon),
        Icon::Play | Icon::Pause | Icon::Step | Icon::End | Icon::Rewind => playback_icons(&g, icon),
        Icon::RAngle
        | Icon::RDimension
        | Icon::RCoincident
        | Icon::RHorizontal
        | Icon::RVertical
        | Icon::RParallel
        | Icon::RPerpendicular
        | Icon::REqual
        | Icon::RCollinear
        | Icon::RTangent
        | Icon::RConcentric
        | Icon::RMidpoint
        | Icon::RPointOn
        | Icon::RSymmetric
        | Icon::RFixed
        | Icon::RConstruction
        | Icon::Constraint => constraint_icons(&g, icon),
    }
}
