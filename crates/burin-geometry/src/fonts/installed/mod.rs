//! The fonts installed on the computer: their families and faces, found once, and their bytes read once.

use ab_glyph::{FontVec, VariableFont};
pub use face::{face_of_weight, pick_face, Face, Family, BOLD, NORMAL};
use face::{faces_in, read_faces};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

mod face;
mod woff;

/// The fonts this computer has, kept once they are found. A font added makes another list: those
/// given out before stay good.
static FAMILIES: Mutex<Option<&'static [Family]>> = Mutex::new(None);

/// Whether the fonts installed on this computer are looked for.
static LOOKS_ON_THIS_COMPUTER: AtomicBool = AtomicBool::new(false);

/// The folder where Burin keeps the fonts added to it.
static ADDED: OnceLock<PathBuf> = OnceLock::new();

/// The faces whose bytes are already read, by file, face number and weight.
static LOADED_FACES: OnceLock<Mutex<Loaded>> = OnceLock::new();

type Loaded = HashMap<(PathBuf, u32, Option<u16>), Arc<FontVec>>;

/// The fonts this computer has, by family, found once: those installed, when the
/// program asked for them, and those added to Burin.
pub fn families() -> &'static [Family] {
    let mut kept = FAMILIES.lock().unwrap_or_else(PoisonError::into_inner);
    kept.get_or_insert_with(|| {
        let mut folders = if LOOKS_ON_THIS_COMPUTER.load(Ordering::Relaxed) { font_folders() } else { Vec::new() };
        folders.extend(ADDED.get().cloned());
        Vec::leak(find_families(&folders))
    })
}

/// Takes the fonts installed on this computer too. The program says so as it starts, before any font
/// is asked for; tests never do, so that they find the same fonts on every computer.
pub fn look_on_this_computer() {
    LOOKS_ON_THIS_COMPUTER.store(true, Ordering::Relaxed);
}

/// Says where Burin keeps the fonts added to it, before any font is asked for.
pub fn keep_added_fonts_in(folder: PathBuf) {
    // Said again, the first stands.
    let _ = ADDED.set(folder);
}

/// Adds the font in `bytes`, a file called `name`, to those there are: kept in Burin's folder, so that
/// it is there the next time too. Gives its family's name, or says why it can't.
pub fn add_font(name: &str, bytes: Vec<u8>) -> Result<String, String> {
    let bytes = if bytes.starts_with(b"wOFF") { woff::unpacked(&bytes).unwrap_or_default() } else { bytes };
    if bytes.starts_with(b"wOF2") {
        return Err(tf!("{} is a font packed for web pages (WOFF2), which Burin can't read: take its TTF or OTF file.", name));
    }
    let broken = || tf!("{} isn't a font Burin can read.", name);
    let file = place_for(name, &bytes).ok_or_else(broken)?;
    let faces = faces_in(std::io::Cursor::new(&bytes), &file);
    let usable = faces.iter().all(|(_, face)| FontVec::try_from_vec_and_index(bytes.clone(), face.index).is_ok());
    let Some((family, _)) = faces.first().filter(|_| usable) else { return Err(broken()) };
    let family = family.clone();
    let made = file.parent().map_or(Ok(()), burin_base::platform::create_folder);
    made.and_then(|()| burin_base::platform::write(&file, &bytes)).map_err(|e| tf!("The font {} could not be kept: {}", name, e))?;
    let mut all = families().to_vec();
    for (name, face) in faces {
        match all.iter_mut().find(|f| f.name == name) {
            Some(family) => family.add(face),
            None => {
                let mut family = Family { name, faces: Vec::new(), all: Vec::new() };
                family.add(face);
                all.push(family);
            }
        }
    }
    all.sort_by_key(|f| f.name.to_lowercase());
    *FAMILIES.lock().unwrap_or_else(PoisonError::into_inner) = Some(Vec::leak(all));
    Ok(family)
}

/// The file an added font is kept in: another than one already there with the same name.
fn place_for(name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let folder = ADDED.get()?;
    let name = Path::new(name).file_stem()?.to_string_lossy().to_string();
    let end = if bytes.starts_with(b"OTTO") {
        "otf"
    } else if bytes.starts_with(b"ttcf") {
        "ttc"
    } else {
        "ttf"
    };
    let numbered = |n: usize| folder.join(if n == 1 { format!("{name}.{end}") } else { format!("{name} {n}.{end}") });
    (1..100).map(numbered).find(|file| burin_base::platform::read(file).map_or(true, |there| there == bytes))
}

impl Family {
    fn add(&mut self, face: Face) {
        if !self.faces.iter().any(|f| f.bold == face.bold && f.italic == face.italic) {
            self.faces.push(face.clone());
        }
        self.all.push(face);
    }
}

/// Where systems keep fonts.
fn font_folders() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut dirs = Vec::new();
    if cfg!(windows) {
        dirs.extend(env("WINDIR").map(|w| w.join("Fonts")));
        dirs.extend(env("LOCALAPPDATA").map(|l| l.join("Microsoft").join("Windows").join("Fonts")));
    } else if cfg!(target_os = "macos") {
        dirs.extend(["/Library/Fonts", "/System/Library/Fonts"].map(PathBuf::from));
        dirs.extend(env("HOME").map(|h| h.join("Library").join("Fonts")));
    } else {
        dirs.extend(env("HOME").map(|h| h.join(".local/share/fonts")));
        dirs.extend(env("HOME").map(|h| h.join(".fonts")));
        let data = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        dirs.extend(data.split(':').filter(|d| !d.is_empty()).map(|d| PathBuf::from(d).join("fonts")));
        dirs.extend(["/usr/share/fonts", "/usr/local/share/fonts", "/run/current-system/sw/share/X11/fonts"].map(PathBuf::from));
    }
    dirs
}

pub(super) fn find_families(folders: &[PathBuf]) -> Vec<Family> {
    let mut files = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for dir in folders {
        collect_fonts(dir, 0, &mut files, &mut seen);
    }
    let mut by_name: HashMap<String, Family> = HashMap::new();
    for file in files {
        for (name, face) in read_faces(&file) {
            let empty = || Family { name: name.clone(), faces: Vec::new(), all: Vec::new() };
            by_name.entry(name.clone()).or_insert_with(empty).add(face);
        }
    }
    let mut families: Vec<Family> = by_name.into_values().filter(|f| !f.name.starts_with('.')).collect();
    families.sort_by_key(|f| f.name.to_lowercase());
    families
}

fn collect_fonts(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>, seen: &mut std::collections::HashSet<PathBuf>) {
    let Ok(real) = std::fs::canonicalize(dir) else { return };
    if depth > 6 || !seen.insert(real) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_fonts(&path, depth + 1, out, seen);
        } else if path.extension().is_some_and(|e| ["ttf", "otf", "ttc", "otc"].iter().any(|k| e.eq_ignore_ascii_case(k))) {
            out.push(path);
        }
    }
}

/// A face's bytes, read once, drawn in a weight for a font that can be drawn in several.
pub(super) fn loaded(face: &Face, weight: Option<u16>) -> Option<Arc<FontVec>> {
    let cache = LOADED_FACES.get_or_init(Default::default);
    let key = (face.path.clone(), face.index, weight);
    if let Some(f) = cache.lock().ok()?.get(&key) {
        return Some(f.clone());
    }
    let bytes = burin_base::platform::read(&face.path).ok()?;
    let mut font = FontVec::try_from_vec_and_index(bytes, face.index).ok()?;
    if let Some(weight) = weight {
        font.set_variation(b"wght", f32::from(weight));
    }
    let font = Arc::new(font);
    cache.lock().ok()?.insert(key, font.clone());
    Some(font)
}
