//! Files written for other programs: drawings (SVG, DXF, EPS, AI, PDF), the 3D model as a solid (STL)
//! and as a grey picture of its heights. No window here: the menus call these with what to write.

pub use dxf::dxf_text;
pub use height_picture::grey_picture;
pub use pdf::pdf_bytes;
pub use postscript::{ai_text, eps_text};
pub use stl::stl_bytes;
pub use svg::svg_text;

mod dxf;
mod height_picture;
mod pdf;
mod postscript;
pub mod printing;
pub mod solidcraft;
mod stl;
mod svg;
#[cfg(test)]
mod tests;

/// Points to the millimetre, as the EPS and AI files are scaled: 72 / 25.4.
pub const POINTS_PER_MM: f64 = 2.834645669291339;

/// Number text for drawing files, with no more digits than it needs.
fn num(v: f64) -> String {
    let text = format!("{v:.5}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}
