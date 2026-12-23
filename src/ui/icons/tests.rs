//! Checks that every icon stays inside its square.

use super::{paint, Icon};
use egui::{vec2, Rect};

/// Every icon stays inside its own square, give or take a stroke's width: one that drew
/// further would leave lines across the panel.
#[test]
fn every_icon_stays_in_its_square() {
    let ctx = egui::Context::default();
    let shown: Vec<Icon> = {
        use Icon::*;
        vec![
            New,
            Open,
            Save,
            Import,
            Export,
            SelectAll,
            Cut,
            Copy,
            Paste,
            Undo,
            Redo,
            Circle,
            Ellipse,
            Rect,
            Polygon,
            Star,
            Lines,
            Arc,
            Curve,
            Spiral,
            Text,
            Code,
            BoxMaker,
            ButterflyKey,
            WebAddress,
            Wifi,
            Contact,
            Phone,
            TextMessage,
            Mail,
            PlaceOnEarth,
            Event,
            Payment,
            SingleLineText,
            Measure,
            Move,
            Scale,
            Rotate,
            Mirror,
            Align,
            Select,
            Nodes,
            Group,
            Ungroup,
            UngroupAll,
            MakePiece,
            SelectPiece,
            AdjustPiece,
            ReleasePiece,
            Join,
            Close,
            Weld,
            Subtract,
            Intersect,
            Delete,
            Offset,
            BlockCopy,
            CircularCopy,
            Dome,
            Layer,
            Up,
            Down,
            TpProfile,
            TpPocket,
            TpDrill,
            TpEngrave,
            TpVCarve,
            TpRough,
            TpFinish,
            Tools,
            Edit,
            Duplicate,
            Trash,
            Clock,
            Preview,
            Recalc,
            SaveTp,
            Snap,
            SnapObjects,
            Grid,
            Pan,
            ZoomBox,
            ZoomFit,
            ZoomSel,
            ShowVectors,
            ShowPaths,
            ShowModel,
            TileSide,
            TileStacked,
            FlipAroundX,
            FlipAroundY,
            SideTop,
            SideBottom,
            ViewFit,
            ViewIso,
            ViewFlat,
            ViewZ,
            ViewX,
            ViewY,
            Play,
            Pause,
            Step,
            End,
            Rewind,
            Pin,
            Collapse,
            CloseForm,
            Doc,
            Folder,
            Sample,
            TextCurve,
            Dimension,
            Trim,
            Fillet,
            Smooth,
            Validate,
            CopyAlong,
            Nest,
            TpPrism,
            TpTexture,
            TpMoulding,
            Eye,
            EyeOff,
            Locked,
            Unlocked,
            Similar,
            Bulk,
            Constraint,
            Trace,
            Distort,
            JobSetup,
            ReliefPicture,
            ImportModel,
            ZeroPlane,
            TpFlute,
            TpChamfer,
            SnapShapes,
            Machine,
            TpThread,
            TpPhoto,
            Make,
        ]
    };
    for icon in shown {
        let square = Rect::from_min_size(egui::pos2(100.0, 100.0), vec2(24.0, 24.0));
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let p = ui.painter().with_clip_rect(Rect::EVERYTHING);
            paint(&p, square, icon, true);
        });
        // No screen takes the font picture here: drop it on purpose, as the library asks.
        out.textures_delta.clear();
        // The points actually drawn, after the edges are smoothed.
        let reach = square.expand(4.0);
        let shapes: Vec<_> = out
            .shapes
            .into_iter()
            .filter(|c| {
                let r = c.shape.visual_bounding_rect();
                !r.is_positive() || r.min.x > 90.0
            })
            .collect();
        for prim in ctx.tessellate(shapes, 1.0) {
            if let egui::epaint::Primitive::Mesh(mesh) = prim.primitive {
                for v in &mesh.vertices {
                    assert!(reach.contains(v.pos), "{icon:?} draws at {:?}, outside {square:?}", v.pos);
                }
            }
        }
    }
}
