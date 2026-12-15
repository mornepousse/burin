//! Bringing the shapes of a drawing file into the job.

use crate::geom::{self, Path};
use crate::import::{
    dxfin, embroidery, hpgl, lbrn, metafile, pcbin, pdfin, svg, ImportedText, Layered, LeftOut, LeftOuts, SizeDoubt, Weight,
};
use crate::project::{Prim, Units};
use crate::ui::files::import_notice::{FileNotice, ImportNotice};
use crate::ui::files::importing::ending;
use crate::ui::*;

/// A drawing under this part of the sheet's length is likely in another unit: a millimetre is a
/// 25th of an inch.
const SMALL_PART: f64 = 0.05;

/// What a drawing file gave: its shapes, and what there is to say about how they came in.
#[derive(Default)]
struct DrawingRead {
    /// The shapes, object by object.
    objects: Vec<Vec<Path>>,
    /// The layer each object goes on, when the file names layers.
    layers: Vec<String>,
    /// Texts, written again as text shapes.
    texts: Vec<ImportedText>,
    /// The pictures an SVG holds.
    pictures: Vec<svg::SvgPicture>,
    left_out: LeftOuts,
    /// What else the reader had to say about the file.
    said: Vec<String>,
    /// When the file doesn't say its real size, or says one in another unit.
    size_doubt: Option<SizeDoubt>,
    /// A drill file's text, read again when its numbers are counted another way.
    drill: Option<String>,
}

impl ImportNotice {
    /// The status line after an import: what came in, how big, and what was left out. When
    /// something was left out or the size is to be looked at, a window shows it too.
    fn say_imported(&mut self, work: &mut Work, mut notice: FileNotice) {
        let name = &notice.name;
        let mut note = tf!("Imported {name}.");
        for sentence in notice.said.iter().chain(notice.doubt.as_ref().map(|d| &d.said)) {
            note += " ";
            note += sentence;
        }
        let picked = work.chosen_vectors();
        let found = geom::bbox(picked.flat_map(|v| v.paths.iter()));
        let sheet = [work.doc.job.width(), work.doc.job.height()];
        let mut odd = false;
        if let Some((lo, hi)) = found {
            notice.corner = Some(lo);
            let size = [hi[0] - lo[0], hi[1] - lo[1]];
            odd = is_odd(size, sheet);
            if notice.doubt.is_some() {
                let trim = crate::cam::toolpath::trim;
                note += " ";
                note += &tf!("It is {} × {} {}.", trim(size[0]), trim(size[1]), work.doc.job.unit());
            }
            if lo[0] < -1e-6 || lo[1] < -1e-6 || hi[0] > sheet[0] + geom::NEAR || hi[1] > sheet[1] + geom::NEAR {
                note += crate::i18n::tr(" Part of it lies outside the job.");
            }
        }
        work.notices.status = note;
        let doubtful = notice.doubt.as_ref().is_some_and(|d| match d.weight {
            Weight::Slight => false,
            Weight::IfOdd => odd,
            Weight::Real => true,
        });
        let show = doubtful || !notice.said.is_empty();
        self.add(notice, show);
    }
}

impl App {
    /// Adds the shapes of a drawing (DXF, SVG, PDF, AI, EPS, WMF, EMF, a plotter's or an embroidery file) or a
    /// circuit board's drill or Gerber file to the job, selected.
    pub(crate) fn import_drawing(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = crate::platform::read(path).map_err(|e| tf!("Could not read {}: {e}", path.display()))?;
        let DrawingRead { objects, layers, mut texts, pictures, mut left_out, mut said, size_doubt, drill } =
            read_drawing(path, &bytes, self.work.doc.job.units)?;
        let (objects, layers, mut impossible) = sane_objects(objects, &layers);
        let written = texts.len();
        texts.retain(ImportedText::is_sane);
        impossible += written - texts.len();
        if objects.is_empty() && pictures.is_empty() && texts.is_empty() {
            said.insert(0, tf!("{} has no lines, curves or shapes this program can read.", path.display()));
            said.extend(left_out.sentence());
            return Err(said.join(" "));
        }
        if impossible > 0 {
            said.push(tn!(
                impossible,
                "{} shape with impossible coordinates was left out (the file may be damaged).",
                "{} shapes with impossible coordinates were left out (the file may be damaged).",
                impossible
            ));
        }
        self.work.checkpoint();
        add_imported(&mut self.work, objects, &layers);
        add_imported_texts(&mut self.work, texts);
        let first_picture = self.work.doc.bitmaps.len();
        left_out.add_some(LeftOut::Picture, self.drawing.pictures.add_svg_pictures(&mut self.work, &pictures, path));
        self.layout.view3d = false;
        said.extend(left_out.sentence());
        let pictures = self.work.doc.bitmaps[first_picture..].iter().map(|b| b.file.clone()).collect();
        let shapes = self.work.selection.shapes.clone();
        let notice = FileNotice { said, doubt: size_doubt, shapes, pictures, drill, ..FileNotice::of(path) };
        self.files.import_notice.say_imported(&mut self.work, notice);
        Ok(())
    }
}

/// Whether a drawing is far from the size of the sheet: larger than it whichever way it is
/// turned, or a small part of it.
fn is_odd(size: [f64; 2], sheet: [f64; 2]) -> bool {
    let (long, short) = (size[0].max(size[1]), size[0].min(size[1]));
    let (sheet_long, sheet_short) = (sheet[0].max(sheet[1]), sheet[0].min(sheet[1]));
    long > sheet_long + geom::NEAR || short > sheet_short + geom::NEAR || long < sheet_long * SMALL_PART
}

/// Reads the file by its kind: a circuit board, a printed page, an SVG, a metafile, a plotter's, a
/// laser cutter's or an embroidery file, or else a DXF.
fn read_drawing(path: &std::path::Path, bytes: &[u8], units: Units) -> Result<DrawingRead, String> {
    let metric = units == Units::Mm;
    let per_inch = if metric { 25.4 } else { 1.0 };
    let name = path.to_string_lossy();
    let as_board = || pcbin::text_of(bytes);
    if pcbin::is_board_file(&name) || pcbin::is_drill_text(&as_board()) {
        let text = as_board();
        let board = pcbin::read(&name, &text, per_inch / 25.4);
        let drill = board.size_doubt.is_some().then_some(text);
        return Ok(DrawingRead { drill, ..read_board(board) });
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
                layers: d.layers,
                texts: d.texts,
                pictures: d.pictures,
                left_out: d.left_out,
                size_doubt: d.size_doubt,
                ..Default::default()
            };
            if masked > 0 {
                read.said.push(tn!(
                    masked,
                    "{masked} object is hidden in part by a mask in the file: it comes in whole.",
                    "{masked} objects are hidden in part by a mask in the file: they come in whole."
                ));
            }
            Ok(read)
        }
        "wmf" | "emf" => Ok(read_layered(metafile::read(bytes, per_inch)?)),
        "plt" | "hpgl" | "hgl" => Ok(read_layered(hpgl::read(bytes, per_inch)?)),
        "lbrn" | "lbrn2" => Ok(read_layered(lbrn::read(bytes, per_inch)?)),
        "dst" | "pes" | "pec" => Ok(read_layered(embroidery::read(bytes, per_inch)?)),
        _ => Ok(read_dxf(dxfin::read(bytes, metric)?)),
    }
}

/// A board's files each go on layers of their own (by drill size for holes), so they can be cut
/// with different tools and stay lined up with each other.
fn read_board(board: pcbin::Board) -> DrawingRead {
    let (layers, objects) = board.objects.into_iter().unzip();
    DrawingRead { objects, layers, said: board.notes, size_doubt: board.size_doubt, ..Default::default() }
}

/// A DXF's layers come in as layers of their own (one of the same name is used); a drawing on one
/// layer only goes on the active one.
fn read_dxf(d: dxfin::Drawing) -> DrawingRead {
    let mut names = d.shapes.iter().map(|s| &s.layer).chain(d.texts.iter().map(|t| &t.layer));
    let first = names.next();
    let one_layer = names.all(|name| Some(name) == first);
    let layers = if one_layer { Vec::new() } else { d.shapes.iter().map(|s| s.layer.clone()).collect() };
    let texts = d.texts.into_iter().map(|t| if one_layer { ImportedText { layer: String::new(), ..t } } else { t }).collect();
    let objects = d.shapes.into_iter().map(|s| vec![s.path]).collect();
    DrawingRead { objects, layers, texts, left_out: d.left_out, size_doubt: d.size_doubt, ..Default::default() }
}

/// A metafile's, a plotter's, a laser cutter's or an embroidery file's lines, each an object of its
/// own, on a layer by pen, cut or thread when there are several.
fn read_layered(d: Layered) -> DrawingRead {
    let objects = d.paths.into_iter().map(|p| vec![p]).collect();
    DrawingRead { objects, layers: d.layers, texts: d.texts, left_out: d.left_out, said: d.said, ..Default::default() }
}

/// Leaves out the objects with impossible numbers, keeping each one's layer beside it. Says how
/// many were left out.
fn sane_objects(objects: Vec<Vec<Path>>, dxf_layers: &[String]) -> (Vec<Vec<Path>>, Vec<String>, usize) {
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

/// Puts the shapes in the project, each on its layer, and selects them.
fn add_imported(work: &mut Work, objects: Vec<Vec<Path>>, dxf_layers: &[String]) {
    work.selection.shapes.clear();
    for (k, paths) in objects.into_iter().enumerate() {
        let id = work.doc.add_vector(paths, Prim::Free);
        put_on_layer(work, id, dxf_layers.get(k).map_or("", String::as_str));
        work.selection.shapes.push(id);
    }
}

/// Writes the texts as text shapes, each turned as it was and on its layer, and selects them.
fn add_imported_texts(work: &mut Work, texts: Vec<ImportedText>) {
    for t in texts {
        let style = crate::fonts::TextStyle { align: t.align, ..Default::default() };
        let upright = Prim::Text { at: t.at, height: t.height, text: t.words, style };
        let (s, c) = t.angle.to_radians().sin_cos();
        let at = t.at;
        let prim = upright.carried(&|p: geom::P| {
            let d = [p[0] - at[0], p[1] - at[1]];
            [at[0] + c * d[0] - s * d[1], at[1] + s * d[0] + c * d[1]]
        });
        let id = work.doc.add_vector(prim.paths(), prim);
        put_on_layer(work, id, &t.layer);
        work.selection.shapes.push(id);
    }
}

/// Puts a shape on the layer of this name, made when the project has none; one with no name stays
/// on the layer it was made on.
fn put_on_layer(work: &mut Work, id: u64, name: &str) {
    if name.is_empty() {
        return;
    }
    let layer = match work.doc.layers.iter().position(|l| l.name == name) {
        Some(at) => at,
        None => {
            work.doc.layers.push(crate::project::Layer::named(name));
            work.doc.layers.len() - 1
        }
    };
    if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == id) {
        v.layer = layer;
    }
}
