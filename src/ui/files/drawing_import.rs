//! Bringing the shapes of a drawing file into the job.

use crate::geom::{self, Path};
use crate::import::{dxfin, pcbin, pdfin, svg, LeftOut, LeftOuts, SizeDoubt};
use crate::ui::files::importing::ending;
use crate::ui::*;

/// What a drawing file gave: its shapes, and what there is to say about how they came in.
#[derive(Default)]
struct DrawingRead {
    /// The shapes, object by object.
    objects: Vec<Vec<Path>>,
    /// The layer each object goes on, when the file names layers.
    layers: Vec<String>,
    /// The pictures an SVG holds.
    pictures: Vec<svg::SvgPicture>,
    left_out: LeftOuts,
    /// What else the reader had to say about the file.
    said: Vec<String>,
    /// When the file doesn't say its real size, or says one in another unit.
    size_doubt: Option<SizeDoubt>,
}

impl App {
    /// Adds the shapes of a drawing (DXF, SVG, PDF, AI, EPS) or a circuit board's drill or Gerber
    /// file to the job, selected.
    pub(crate) fn import_drawing(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let DrawingRead { objects, layers, pictures, mut left_out, mut said, size_doubt } = read_drawing(path, &bytes, self.doc.job.units)?;
        let (objects, layers, impossible) = sane_objects(objects, layers);
        if objects.is_empty() && pictures.is_empty() {
            said.insert(0, tf!("{} has no lines, curves or shapes this program can read.", path.display()));
            said.extend(left_out.sentence());
            return Err(said.join(" "));
        }
        if impossible > 0 {
            said.push(tf!("{} shapes with impossible coordinates were left out (the file may be damaged).", impossible));
        }
        self.checkpoint();
        self.add_imported(objects, &layers);
        let first_picture = self.doc.bitmaps.len();
        left_out.add_some(LeftOut::Picture, self.add_svg_pictures(&pictures, path));
        self.view3d = false;
        said.extend(left_out.sentence());
        let pictures = self.doc.bitmaps[first_picture..].iter().map(|b| b.file.clone()).collect();
        self.say_imported(path, said, size_doubt, pictures);
        Ok(())
    }

    /// Puts the shapes in the project, each on its layer, and selects them.
    fn add_imported(&mut self, objects: Vec<Vec<Path>>, dxf_layers: &[String]) {
        self.selected.clear();
        for (k, paths) in objects.into_iter().enumerate() {
            let id = self.doc.add_vector(paths, Prim::Free);
            if let Some(name) = dxf_layers.get(k) {
                let layer = match self.doc.layers.iter().position(|l| &l.name == name) {
                    Some(at) => at,
                    None => {
                        self.doc.layers.push(crate::ui::app::Layer::named(name));
                        self.doc.layers.len() - 1
                    }
                };
                if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                    v.layer = layer;
                }
            }
            self.selected.push(id);
        }
    }

    /// The status line after an import: what came in and what was left out. When there is
    /// something to say or to choose, a window shows it too.
    fn say_imported(&mut self, path: &std::path::Path, said: Vec<String>, doubt: Option<SizeDoubt>, pictures: Vec<String>) {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
        let mut note = tf!("Imported {name}.");
        for sentence in said.iter().chain(doubt.as_ref().map(|d| &d.said)) {
            note += " ";
            note += sentence;
        }
        let (w, h) = (self.doc.job.width, self.doc.job.height);
        let picked = self.chosen_vectors();
        if geom::bbox(picked.flat_map(|v| v.paths.iter()))
            .is_some_and(|(lo, hi)| lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > w + geom::NEAR || hi[1] > h + geom::NEAR)
        {
            note += crate::i18n::tr(" Part of it lies outside the job.");
        }
        self.status = note;
        let shapes = self.selected.clone();
        self.import_notice.add(name, said, doubt, shapes, pictures);
    }
}

/// Reads the file by its kind: a circuit board, a printed page, an SVG, or else a DXF.
fn read_drawing(path: &std::path::Path, bytes: &[u8], units: Units) -> Result<DrawingRead, String> {
    let metric = units == Units::Mm;
    let per_inch = if metric { 25.4 } else { 1.0 };
    let name = path.to_string_lossy();
    let as_board = || String::from_utf8_lossy(bytes);
    if pcbin::is_board_file(&name) || pcbin::is_drill_text(&as_board()) {
        return Ok(read_board(pcbin::read(&name, &as_board(), per_inch / 25.4)));
    }
    match ending(path).as_str() {
        "pdf" | "ai" | "eps" => {
            let d = pdfin::read(bytes, per_inch)?;
            Ok(DrawingRead { objects: d.objects, left_out: d.left_out, said: d.said, ..Default::default() })
        }
        "svg" | "svgz" => {
            let d = svg::read_file(bytes, per_inch)?;
            let masked = d.masked;
            let mut read = DrawingRead {
                objects: d.objects,
                pictures: d.pictures,
                left_out: d.left_out,
                size_doubt: d.size_doubt,
                ..Default::default()
            };
            if masked > 0 {
                read.said.push(tf!("{masked} objects are hidden in part by a mask in the file: they come in whole."));
            }
            Ok(read)
        }
        _ => Ok(read_dxf(dxfin::read(bytes, metric)?)),
    }
}

/// A board's files each go on layers of their own (by drill size for holes), so they can be cut
/// with different tools and stay lined up with each other.
fn read_board(board: pcbin::Board) -> DrawingRead {
    let (layers, objects) = board.objects.into_iter().unzip();
    DrawingRead { objects, layers, said: board.notes, ..Default::default() }
}

/// A DXF's layers come in as layers of their own (one of the same name is used); a drawing on one
/// layer only goes on the active one.
fn read_dxf(d: dxfin::Drawing) -> DrawingRead {
    let one_layer = d.shapes.windows(2).all(|w| w[0].layer == w[1].layer);
    let layers = if one_layer { Vec::new() } else { d.shapes.iter().map(|s| s.layer.clone()).collect() };
    let objects = d.shapes.into_iter().map(|s| vec![s.path]).collect();
    DrawingRead { objects, layers, left_out: d.left_out, size_doubt: d.size_doubt, ..Default::default() }
}

/// Leaves out the objects with impossible numbers, keeping each one's layer beside it. Says how
/// many were left out.
fn sane_objects(objects: Vec<Vec<Path>>, dxf_layers: Vec<String>) -> (Vec<Vec<Path>>, Vec<String>, usize) {
    // Shapes with impossible numbers (a damaged file) are left out, and said so.
    let mut impossible = 0;
    let (objects, layers): (Vec<Vec<Path>>, Vec<Option<String>>) = objects
        .into_iter()
        .enumerate()
        .filter_map(|(k, paths)| {
            if paths.iter().all(|p| geom::sane(&p.pts)) {
                Some((paths, dxf_layers.get(k).cloned()))
            } else {
                impossible += 1;
                None
            }
        })
        .unzip();
    let dxf_layers: Vec<String> =
        if dxf_layers.is_empty() { Vec::new() } else { layers.into_iter().map(Option::unwrap_or_default).collect() };
    (objects, dxf_layers, impossible)
}
