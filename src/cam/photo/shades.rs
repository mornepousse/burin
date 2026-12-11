//! How dark a picture is, pixel by pixel, read from its file.

/// How dark a picture is, from 0 (white) to 1 (black), rows from the top.
#[derive(Debug)]
pub struct Shades {
    pub(in crate::cam) w: usize,
    pub(in crate::cam) h: usize,
    pub(in crate::cam) dark: Vec<f32>,
    /// For the 3D model: the way its surface faces, toward the right and the top (outlines are
    /// looked for there rather than in its shadows). Empty for a picture.
    pub(in crate::cam) faces: Vec<Vec<f32>>,
}

impl Shades {
    /// From a picture's file content; a transparent pixel counts as white. Big pictures are
    /// reduced, as no groove can show more than about a thousand points across.
    pub fn decode(bytes: &[u8]) -> Result<Shades, String> {
        let picture = image::load_from_memory(bytes).map_err(|e| tf!("Could not read this picture: {e}"))?;
        let picture = if picture.width().max(picture.height()) > 1200 { picture.thumbnail(1200, 1200) } else { picture };
        let rgba = picture.to_rgba8();
        let (w, h) = (rgba.width() as usize, rgba.height() as usize);
        if w == 0 || h == 0 {
            return Err(crate::base::i18n::tr("This picture is empty.").into());
        }
        let dark = rgba
            .pixels()
            .map(|p| {
                let a = p[3] as f32 / 255.0;
                let grey = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) / 255.0;
                1.0 - (grey * a + (1.0 - a))
            })
            .collect();
        Ok(Shades { w, h, dark, faces: Vec::new() })
    }

    /// The darkness at (u, v), each from 0 to 1, from the picture's bottom left corner; smoothed
    /// between pixels.
    pub(in crate::cam) fn at(&self, u: f64, v: f64) -> f64 {
        let x = (u.clamp(0.0, 1.0) * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);
        let y = ((1.0 - v.clamp(0.0, 1.0)) * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
        let px = |x: usize, y: usize| self.dark[y * self.w + x];
        let top = px(x0, y0) * (1.0 - fx) + px(x1, y0) * fx;
        let bottom = px(x0, y1) * (1.0 - fx) + px(x1, y1) * fx;
        (top * (1.0 - fy) + bottom * fy) as f64
    }
}
