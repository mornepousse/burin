//! The wave texture form: the area it fills, its preview and the lines it makes.

use crate::geom::Path;
use crate::project::Prim;
use crate::ui::app::*;

impl DrawingBoard {
    /// The lines the form would make now, worked out again only when something changed.
    pub(in crate::ui) fn wave_preview_lines(&mut self, work: &Work) -> Vec<Path> {
        let LeftForm::Xform(f) = &self.left else { return Vec::new() };
        if f.kind != Xform::WaveTexture {
            return Vec::new();
        }
        let area = wave_area(work);
        let key = format!("{:?}|{:?}", wave_settings(f), area.iter().map(|p| (p.pts.len(), p.pts.first().copied())).collect::<Vec<_>>());
        if let Some((k, lines)) = &self.wave_preview {
            if *k == key {
                return lines.clone();
            }
        }
        let lines = crate::project::shapes::wave_texture::lines(&area, wave_settings(f));
        self.wave_preview = Some((key, lines.clone()));
        lines
    }
}

/// What a texture fills: the chosen closed shapes, or the material when none is chosen.
fn wave_area(work: &Work) -> Vec<Path> {
    let chosen: Vec<Path> = work.selected_paths().into_iter().filter(|p| p.closed).collect();
    if !chosen.is_empty() {
        return chosen;
    }
    let (w, h) = (work.doc.job.width, work.doc.job.height);
    vec![Path::closed(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])]
}

fn wave_settings(f: &XformForm) -> crate::project::shapes::wave_texture::WaveSettings {
    crate::project::shapes::wave_texture::WaveSettings {
        angle: f.angle,
        spacing: f.spacing,
        variation: f.wave_variation,
        amplitude: f.wave_amplitude,
        length: f.wave_length,
        noise: f.wave_noise,
    }
}

pub(super) fn make_wave_texture(work: &mut Work, f: &XformForm) {
    let lines = crate::project::shapes::wave_texture::lines(&wave_area(work), wave_settings(f));
    if lines.is_empty() {
        work.notices.status = crate::i18n::tr("No texture there: check the spacing and the wave length.").into();
        return;
    }
    work.checkpoint();
    let id = work.doc.add_vector(lines, Prim::Free);
    if f.wave_layer {
        let name =
            if f.wave_layer_name.trim().is_empty() { crate::i18n::tr("Texture").to_string() } else { f.wave_layer_name.trim().to_string() };
        let layer = match work.doc.layers.iter().position(|l| l.name == name) {
            Some(at) => at,
            None => {
                work.doc.layers.push(crate::project::Layer::named(&name));
                work.doc.layers.len() - 1
            }
        };
        if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == id) {
            v.layer = layer;
        }
    }
    work.selection.shapes = vec![id];
    work.notices.status = crate::i18n::tr("Texture made.").into();
}
