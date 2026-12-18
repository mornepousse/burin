//! A PDF document: its first page, what that page draws, and the forms and layers it draws with.

use super::layers::hidden_layers;
use super::objects::*;
use super::painter::{Document, Found, Painter};
use super::streams::{stream_data, UNPACKED_BYTES_BUDGET};
use super::{dedupe, find, Drawing};
use crate::import::budget_local::Budget;
use burin_base::i18n::tr;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How far up the tree of pages what a page doesn't say itself is looked for.
const HIGHEST: usize = 16;
/// The most pages looked at.
const MOST_PAGES: usize = 100_000;

/// A PDF's objects, the layers that are hidden in it, what its streams may still unpack to, and
/// the forms already unpacked (none for one that couldn't be).
struct Pdf<'a> {
    bytes: &'a [u8],
    objects: HashMap<u32, Object>,
    hidden: HashSet<u32>,
    budget: RefCell<Budget>,
    forms: RefCell<HashMap<u32, Option<Rc<[u8]>>>>,
    /// The resources of each form, looked up once.
    form_resources: RefCell<HashMap<u32, Option<Rc<[u8]>>>>,
}

pub(super) fn read_pdf(bytes: &[u8], scale: f64, sag: f64) -> Result<Drawing, String> {
    let mut objects = objects_of(bytes);
    let mut budget = Budget::new(UNPACKED_BYTES_BUDGET);
    unpack_object_streams(bytes, &mut objects, &mut budget);
    if is_locked(bytes, &objects) {
        return Err(tr("This PDF file is protected by a password or a lock: save it again without one.").into());
    }
    let root = root_of(bytes, &objects);
    let hidden = root.map_or_else(HashSet::new, |r| hidden_layers(&objects, &r.text));
    let pages = pages_of(&objects, root);
    let pdf = Pdf { bytes, hidden, objects, budget: RefCell::new(budget), forms: RefCell::default(), form_resources: RefCell::default() };
    let Some(&page) = pages.first() else {
        return Err(tr("No page was found in this PDF file.").into());
    };
    let Some(page_obj) = pdf.objects.get(&page) else {
        return Err(tr("No page was found in this PDF file.").into());
    };
    let mut said = Vec::new();
    if pages.len() > 1 {
        said.push(tr("Only the first page was read.").into());
    }
    let (content, all_read) = pdf.page_content(page_obj);
    if find(&content, b"without PDF Content", 0).is_some() {
        return Err(tr("This file was saved without its PDF part: save it again with PDF compatibility, or as SVG.").into());
    }
    if !all_read {
        said.push(tr("Part of this file couldn't be unpacked: check that nothing is missing.").into());
    }
    let mut painter = Painter::new(pdf.page_matrix(page, scale), sag);
    painter.resources = pdf
        .inherited(page, b"/Resources")
        .and_then(|o| resolve_dict(&pdf.objects, &o.text, b"/Resources"))
        .map_or_else(|| Rc::from([]), Rc::from);
    painter.run(&content, false, &pdf);
    Ok(Drawing { objects: dedupe(painter.objects), left_out: painter.left_out, said })
}

/// The document's root, as the last trailer names it.
fn root_of<'a>(bytes: &[u8], objects: &'a HashMap<u32, Object>) -> Option<&'a Object> {
    let named = bytes.windows(5).rposition(|w| w == b"/Root").and_then(|at| dict_ref(&bytes[at..], b"/Root"));
    let packed = || objects.values().find_map(|o| dict_ref(&o.text, b"/Root").filter(|_| has_name(&o.text, b"/Type", b"/XRef")));
    named
        .or_else(packed)
        .and_then(|r| objects.get(&r))
        .filter(|o| after_key(&o.text, b"/Pages").is_some())
        .or_else(|| objects.values().find(|o| has_name(&o.text, b"/Type", b"/Catalog")))
}

/// Whether the file's content is scrambled behind a password.
fn is_locked(bytes: &[u8], objects: &HashMap<u32, Object>) -> bool {
    let trailer = bytes.windows(7).rposition(|w| w == b"trailer").map_or(&bytes[..0], |at| &bytes[at..]);
    after_key(trailer, b"/Encrypt").is_some()
        || objects.values().any(|o| has_name(&o.text, b"/Type", b"/XRef") && after_key(&o.text, b"/Encrypt").is_some())
}

/// The numbers of the objects that are pages, in the document's order when its tree says it.
fn pages_of(objects: &HashMap<u32, Object>, root: Option<&Object>) -> Vec<u32> {
    let mut pages = Vec::new();
    let mut seen = HashSet::new();
    let mut waiting: Vec<u32> = root.and_then(|r| dict_ref(&r.text, b"/Pages")).into_iter().collect();
    while let Some(k) = waiting.pop() {
        let Some(o) = objects.get(&k).filter(|_| seen.insert(k) && seen.len() < MOST_PAGES) else { continue };
        if after_key(&o.text, b"/Kids").is_some() {
            let mut kids = dict_refs(&o.text, b"/Kids");
            // The list may be an object of its own.
            if let (None, [one]) = (after_key(&o.text, b"/Kids").filter(|r| r.trim_ascii_start().starts_with(b"[")), &kids[..]) {
                kids = objects.get(one).map_or_else(Vec::new, |list| refs_in(&list.text));
            }
            waiting.extend(kids.into_iter().rev());
        } else {
            pages.push(k);
        }
    }
    if pages.is_empty() {
        pages = objects.iter().filter(|(_, o)| has_name(&o.text, b"/Type", b"/Page")).map(|(k, _)| *k).collect();
        pages.sort_unstable();
    }
    pages
}

impl Pdf<'_> {
    /// The page itself or the nearest above it in the tree that says `key`.
    fn inherited(&self, page: u32, key: &[u8]) -> Option<&Object> {
        let mut at = Some(page);
        for _ in 0..HIGHEST {
            let o = self.objects.get(&at?)?;
            if after_key(&o.text, key).is_some() {
                return Some(o);
            }
            at = dict_ref(&o.text, b"/Parent");
        }
        None
    }

    /// Where the page's points land on the job: its bottom left corner at 0, turned as it is
    /// shown, in its own unit if it has one.
    fn page_matrix(&self, page: u32, scale: f64) -> [f64; 6] {
        let array = |key: &[u8]| self.inherited(page, key).and_then(|o| dict_array(&self.objects, &o.text, key)).filter(|b| b.len() == 4);
        let [a, b, c, d] = array(b"/MediaBox").and_then(|b| b.try_into().ok()).unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let (x, y, w, h) = (a.min(c), b.min(d), (c - a).abs(), (d - b).abs());
        let number = |key: &[u8]| self.inherited(page, key).and_then(|o| dict_number(&o.text, key));
        let k = scale * self.objects.get(&page).and_then(|o| dict_number(&o.text, b"/UserUnit")).filter(|u| *u > 0.0).unwrap_or(1.0);
        match number(b"/Rotate").unwrap_or(0.0).rem_euclid(360.0) {
            // Turned clockwise: what was up goes right.
            90.0 => [0.0, -k, k, 0.0, -y * k, (x + w) * k],
            180.0 => [-k, 0.0, 0.0, -k, (x + w) * k, (y + h) * k],
            270.0 => [0.0, k, -k, 0.0, (y + h) * k, -x * k],
            _ => [k, 0.0, 0.0, k, -x * k, -y * k],
        }
    }

    /// The page's contents, one stream or several in order, and whether all of it could be read.
    fn page_content(&self, page: &Object) -> (Vec<u8>, bool) {
        let mut content = Vec::new();
        let mut all_read = true;
        let mut streams = dict_refs(&page.text, b"/Contents");
        // An array of streams held by reference.
        if let Some(list) = streams.first().and_then(|r| self.objects.get(r)).filter(|o| o.stream.is_none()) {
            streams = refs_in(&list.text);
        }
        for o in streams.iter().filter_map(|r| self.objects.get(r)) {
            match stream_data(self.bytes, o, &mut self.budget.borrow_mut()) {
                Some(data) => {
                    content.extend_from_slice(&data);
                    content.push(b'\n');
                }
                // One with nothing in it hides nothing.
                None => all_read &= o.stream.is_some_and(|(from, to)| to <= from + 2),
            }
        }
        (content, all_read)
    }

    /// Whether a layer is hidden, or a set of layers with none shown.
    fn layer_hidden(&self, layer: u32) -> bool {
        let members = self.objects.get(&layer).map_or_else(Vec::new, |o| dict_refs(&o.text, b"/OCGs"));
        self.hidden.contains(&layer) || (!members.is_empty() && members.iter().all(|m| self.hidden.contains(m)))
    }
}

impl Document for Pdf<'_> {
    fn found(&self, name: &[u8], resources: &Rc<[u8]>, work: &mut Budget) -> Option<Found> {
        let xobjects = looked_up(&self.objects, resources, b"/XObject", work)?;
        let number = dict_ref(&xobjects, name)?;
        let o = self.objects.get(&number)?;
        if dict_ref(&o.text, b"/OC").is_some_and(|layer| self.layer_hidden(layer)) {
            return Some(Found::Hidden);
        }
        if has_name(&o.text, b"/Subtype", b"/Image") {
            return Some(Found::Picture);
        }
        if !has_name(&o.text, b"/Subtype", b"/Form") {
            return None;
        }
        let m = dict_array(&self.objects, &o.text, b"/Matrix").and_then(|m| m.try_into().ok()).unwrap_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        let inner = self
            .form_resources
            .borrow_mut()
            .entry(number)
            .or_insert_with(|| resolve_dict(&self.objects, &o.text, b"/Resources").map(Rc::from))
            .clone();
        let content = self
            .forms
            .borrow_mut()
            .entry(number)
            .or_insert_with(|| stream_data(self.bytes, o, &mut self.budget.borrow_mut()).map(Rc::from))
            .clone();
        Some(Found::Form(content?, m, inner.unwrap_or_else(|| resources.clone())))
    }

    fn hidden(&self, name: &[u8], resources: &[u8], work: &mut Budget) -> bool {
        looked_up(&self.objects, resources, b"/Properties", work)
            .and_then(|p| dict_ref(&p, name))
            .is_some_and(|layer| self.layer_hidden(layer))
    }
}

/// The dictionary under `key` in some resources, what is read to find it taken from `work`:
/// the resources, then the dictionary found. None once `work` is spent.
fn looked_up(objects: &HashMap<u32, Object>, resources: &[u8], key: &[u8], work: &mut Budget) -> Option<Vec<u8>> {
    if !work.take(resources.len()) {
        return None;
    }
    let found = resolve_dict(objects, resources, key)?;
    work.take(found.len()).then_some(found)
}
