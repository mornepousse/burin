//! The parts the toolpaths cut out, as solids: worked out from the drawing, named, and written as files.

use crate::cam::toolpath::{Op, OpKind, Side};
use crate::geom::regions::{band, loops_of, overlay};
use crate::geom::{self, Path};
use crate::i18n::tr;
use crate::model3d::solid::Removal;
use crate::ui::app::*;
use i_overlay::core::overlay_rule::OverlayRule;
use std::path::Path as FilePath;

impl App {
    /// The parts the toolpaths cut out, each with what is cut into it, from the drawing's own
    /// lines: a part is a shape cut right through on its outside (or along it); what is cut
    /// through on the inside, pocketed or drilled through is a hole in it; a pocket is cut flat to
    /// its depth, a drilling is a round hole of the drill's size, a shallower profile a groove of
    /// the tool's width. V-carves, 3D and textures aren't shapes a CAD program models this way and
    /// are left out.
    fn machined_parts(&self) -> Vec<(crate::geom::regions::Shapes, Vec<crate::model3d::solid::Removal>)> {
        let (parts, removals) = self.parts_and_cuts();
        parts_with_their_cuts(&parts, &removals)
    }

    /// What the toolpaths cut right through on its outside (the parts), and everything else they
    /// take away, each with its depth.
    fn parts_and_cuts(&self) -> (crate::geom::regions::Shapes, Vec<Removal>) {
        let thickness = self.work.doc.job.thickness;
        let through = |d: f64| d >= thickness - geom::NEAR;
        let closed = |paths: &[Path]| -> Vec<Vec<[f64; 2]>> {
            paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts.clone()).collect()
        };
        let mut parts: crate::geom::regions::Shapes = Vec::new();
        let mut removals: Vec<Removal> = Vec::new();
        for tp in &self.work.doc.toolpaths {
            let op = &tp.op;
            let depth = op.cut_depth;
            let area = loops_of(&overlay(&closed(&op.paths), &[], OverlayRule::Subject));
            match op.kind {
                OpKind::Profile if through(depth) && op.side != Side::Inside => parts.extend(overlay(&area, &[], OverlayRule::Subject)),
                OpKind::Profile if through(depth) => removals.push(Removal { region: area, depth }),
                OpKind::Profile | OpKind::Engrave => removals.push(Removal { region: groove(op, &area), depth }),
                OpKind::Pocket => removals.push(Removal { region: area, depth }),
                OpKind::Drill => removals.push(Removal { region: drilled_holes(op), depth }),
                _ => {}
            }
        }
        (parts, removals)
    }

    /// Each machined part as a solid in millimetres, named after the drawing's piece it lies in
    /// (`stem-name`), or numbered: (file stem, bytes), as STEP (`step`) or STL.
    pub(in crate::ui) fn carved_piece_files_as(&self, stem: &str, step: bool) -> Vec<(String, Vec<u8>)> {
        self.carved_part_solids(stem)
            .into_iter()
            .map(|(file, solid)| {
                let bytes = if step {
                    crate::model3d::solid::step_text(&solid, &file).into_bytes()
                } else {
                    crate::model3d::solid::stl_bytes(&solid)
                };
                (file, bytes)
            })
            .collect()
    }

    /// Every machined part in one STEP assembly, each a component where it lies on the sheet, to
    /// open at once in a CAD program and put together. Burin's own.
    pub(in crate::ui) fn carved_assembly_step(&self, stem: &str) -> Option<Vec<u8>> {
        let parts = self.carved_part_solids(stem);
        (!parts.is_empty()).then(|| crate::model3d::solid::step_assembly(&parts, stem).into_bytes())
    }

    /// Each machined part as a solid in millimetres, with its file stem.
    fn carved_part_solids(&self, stem: &str) -> Vec<(String, crate::model3d::solid::Solid)> {
        let scale = if self.work.doc.job.units == crate::project::Units::Mm { 1.0 } else { 25.4 };
        self.named_parts(stem)
            .into_iter()
            .filter_map(|(file, _, outline, removals)| {
                crate::model3d::solid::part_solid(&outline, &removals, self.work.doc.job.thickness, scale).map(|solid| (file, solid))
            })
            .collect()
    }

    /// Each machined part, biggest first, with its file stem (`stem-name`, or numbered) and its
    /// name: the drawing's piece it lies in, or "Part n".
    pub(super) fn named_parts(
        &self,
        stem: &str,
    ) -> Vec<(String, String, crate::geom::regions::Shapes, Vec<crate::model3d::solid::Removal>)> {
        let shapes = self.work.doc.vectors.current_paths();
        let named: Vec<(String, Vec<Path>)> = self
            .work
            .doc
            .pieces()
            .rows()
            .into_iter()
            .map(|row| (row.name, row.shapes.iter().filter_map(|id| shapes.get(id)).flatten().filter(|p| p.closed).cloned().collect()))
            .collect();
        let mut parts = self.machined_parts();
        // Biggest first, as a person lists them.
        parts.sort_by(|a, b| geom::signed_area(&b.0[0][0]).total_cmp(&geom::signed_area(&a.0[0][0])));
        let count = parts.len();
        let mut out: Vec<(String, String, crate::geom::regions::Shapes, Vec<crate::model3d::solid::Removal>)> = Vec::new();
        for (k, (outline, removals)) in parts.into_iter().enumerate() {
            let ring = &outline[0][0];
            let (a, b) = (ring[0], ring[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy).max(geom::NIL);
            let at = [(a[0] + b[0]) / 2.0 - dy / len * 1e-3, (a[1] + b[1]) / 2.0 + dx / len * 1e-3];
            let piece = named.iter().find(|(_, paths)| geom::inside_even_odd(paths.iter(), at)).map(|(name, _)| name.clone());
            let mut file = match (&piece, count) {
                (Some(n), _) => format!("{stem}-{}", crate::ui::pieces::file_stem_of(n)),
                (None, 1) => stem.to_string(),
                (None, _) => format!("{stem}-{}", k + 1),
            };
            if out.iter().any(|(f, ..)| *f == file) {
                file = format!("{file}-{}", k + 1);
            }
            let mut name = piece.unwrap_or_else(|| tf!("Part {}", k + 1));
            if out.iter().any(|(_, n, ..)| *n == name) {
                name = format!("{name} {}", k + 1);
            }
            out.push((file, name, outline, removals));
        }
        out
    }

    /// Asks where, then writes `carved_piece_files` there, one file per piece.
    /// Asks for a name, then makes a new folder of that name beside it holding every part, each as
    /// a STEP solid and an STL. A name already taken gets a number (-2, -3...): nothing is written
    /// over. In a browser, where there are no folders, the files are downloaded one by one.
    pub(in crate::ui) fn export_carved_pieces(&mut self) {
        let Some(path) = crate::platform::FileDialog::new()
            .add_filter(tr("STEP solid"), &["step", "stp"])
            .add_filter(tr("3D model"), &["stl"])
            .set_file_name("pieces")
            .save_file()
        else {
            return;
        };
        let stem = path.file_stem().map_or("pieces".to_string(), |s| s.to_string_lossy().to_string());
        let parent = path.parent().map(FilePath::to_path_buf).unwrap_or_default();
        let steps = self.carved_piece_files_as(&stem, true);
        if steps.is_empty() {
            self.work.notices.message = Some(tr("No part to export: a part is a shape cut right through by a profile.").into());
            return;
        }
        let meshes = self.carved_piece_files_as(&stem, false);
        // A web page has no folders: there the files are downloaded one by one.
        let folder = if crate::platform::WEB { parent } else { crate::ui::pieces::unused_path(parent.join(&stem)) };
        if let Err(e) = crate::platform::create_folder(&folder) {
            self.work.notices.message = Some(tf!("Could not write {}: {e}", folder.display()));
            return;
        }
        for (files, extension) in [(&steps, "step"), (&meshes, "stl")] {
            for (file, bytes) in files {
                let target = crate::ui::pieces::unused_path(folder.join(format!("{file}.{extension}")));
                if let Err(e) = crate::platform::write(&target, bytes) {
                    self.work.notices.message = Some(tf!("Could not write {}: {e}", target.display()));
                    return;
                }
            }
        }
        // And all of them in one assembly, to open at once in a CAD program.
        if let Some(bytes) = self.carved_assembly_step(&stem) {
            let target = crate::ui::pieces::unused_path(folder.join(format!("{stem}-{}.step", tr("assembly"))));
            if let Err(e) = crate::platform::write(&target, &bytes) {
                self.work.notices.message = Some(tf!("Could not write {}: {e}", target.display()));
                return;
            }
        }
        self.work.notices.status = tn!(
            steps.len(),
            "Exported {} part as STEP and STL, in millimetres, into {}, and as an assembly",
            "Exported {} parts as STEP and STL, in millimetres, into {}, and all of them as one assembly",
            steps.len(),
            folder.display()
        );
    }
}

/// The groove a shallow profile or an engraving leaves: a band of the tool's width along the
/// lines, kept to the inside or the outside of the shape for a profile on that side.
fn groove(op: &Op, area: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    let lines: Vec<Vec<[f64; 2]>> =
        op.paths.iter().filter(|p| p.pts.len() >= 2).flat_map(|p| band(&p.pts, p.closed, op.tool.dia)).collect();
    match (op.kind, op.side) {
        (OpKind::Profile, Side::Inside) => loops_of(&overlay(&lines, area, OverlayRule::Intersect)),
        (OpKind::Profile, Side::Outside) => loops_of(&overlay(&lines, area, OverlayRule::Difference)),
        _ => lines,
    }
}

/// The round holes a drilling makes: one of the drill's size at the middle of each shape.
fn drilled_holes(op: &Op) -> Vec<Vec<[f64; 2]>> {
    let r = op.tool.dia / 2.0;
    op.paths
        .iter()
        .filter_map(|p| geom::bbox([p]))
        .map(|(lo, hi)| geom::circle([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], r))
        .collect()
}

/// Each part with what is cut into it: a part lying inside another one is cut out of it, and
/// only what reaches into a part's box is cut into it.
fn parts_with_their_cuts(
    parts: &crate::geom::regions::Shapes,
    removals: &[Removal],
) -> Vec<(crate::geom::regions::Shapes, Vec<crate::model3d::solid::Removal>)> {
    // A part lying inside another one is cut out of it.
    let inside_point = |shape: &Vec<Vec<[f64; 2]>>| {
        let (a, b) = (shape[0][0], shape[0][1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy).max(geom::NIL);
        [(a[0] + b[0]) / 2.0 - dy / len * 1e-3, (a[1] + b[1]) / 2.0 + dx / len * 1e-3]
    };
    let contains = |shape: &Vec<Vec<[f64; 2]>>, q: [f64; 2]| {
        geom::inside_even_odd(shape.iter().map(|l| Path::closed(l.clone())).collect::<Vec<_>>().iter(), q)
    };
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let inner: Vec<Vec<[f64; 2]>> = parts
            .iter()
            .enumerate()
            .filter(|(k, other)| {
                *k != i && contains(part, inside_point(other)) && geom::signed_area(&other[0]) < geom::signed_area(&part[0])
            })
            .flat_map(|(_, o)| o.clone())
            .collect();
        let shape = if inner.is_empty() { vec![part.clone()] } else { overlay(&part.clone(), &inner, OverlayRule::Difference) };
        let Some((lo, hi)) = geom::bbox(part.iter().map(|l| Path::closed(l.clone())).collect::<Vec<_>>().iter()) else {
            continue;
        };
        for s in shape {
            // Only what reaches into this part's box is cut into it.
            let mine: Vec<Removal> = removals
                .iter()
                .filter(|r| {
                    r.region
                        .iter()
                        .flatten()
                        .any(|q| q[0] >= lo[0] - 1.0 && q[0] <= hi[0] + 1.0 && q[1] >= lo[1] - 1.0 && q[1] <= hi[1] + 1.0)
                })
                .map(|r| Removal { region: loops_of(&overlay(&r.region, &s, OverlayRule::Intersect)), depth: r.depth })
                .filter(|r| !r.region.is_empty())
                .collect();
            out.push((vec![s], mine));
        }
    }
    out
}
