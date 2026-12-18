//! A picture's file turned into pixels, within limits. A file of a few bytes can say its picture is
//! 100 000 pixels square: what it says is checked before any memory is taken for the pixels.

use image::{DynamicImage, ImageReader, Limits};
use std::io::Cursor;

/// The widest or tallest picture read, in pixels: room for a long panorama.
const LARGEST_SIDE: u32 = 30_000;
/// The most pixels of a picture read: 120 million, more than the largest camera photos (about 100
/// million), and under 500 MB once each pixel takes its four bytes.
const LARGEST_PIXEL_COUNT: u64 = 120_000_000;
/// The most memory the reading itself may take, in bytes: 512 MB, the picture library's own
/// default, kept on purpose.
const LARGEST_READING_BYTES: u64 = 512 << 20;

/// The pixels of a picture's file, or why they can't be had.
pub fn decode_picture(bytes: &[u8]) -> Result<DynamicImage, String> {
    let reader = || ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| tf!("Could not read this picture: {e}"));
    let (w, h) = reader()?.into_dimensions().map_err(|e| tf!("Could not read this picture: {e}"))?;
    if w.max(h) > LARGEST_SIDE || u64::from(w) * u64::from(h) > LARGEST_PIXEL_COUNT {
        return Err(tf!("This picture is too large: {} by {} pixels.", w, h));
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(LARGEST_SIDE);
    limits.max_image_height = Some(LARGEST_SIDE);
    limits.max_alloc = Some(LARGEST_READING_BYTES);
    let mut reader = reader()?;
    reader.limits(limits);
    reader.decode().map_err(|e| tf!("Could not read this picture: {e}"))
}
