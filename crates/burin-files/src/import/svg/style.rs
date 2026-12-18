//! What a drawing's style sheets and style attributes say of an element.

use roxmltree::{Node, NodeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// The properties that decide whether something shows, and how a text is written.
const WANTED: [&str; 6] = ["display", "visibility", "clip-path", "mask", "font-size", "text-anchor"];
/// How many rules may be tried against elements in one reading, all lookups together: well under
/// a second's work. Ordinary drawings try a few rules per element, a few million in all; past it
/// the sheet is made to hang Burin, and the reading stops.
const RULE_TRY_ALLOWANCE: usize = 30_000_000;
/// The longest value of a property that is kept, in bytes: those that matter here are a word, a
/// size or a link to a clip. A longer one is passed over, so that it is never copied.
const LONGEST_VALUE: usize = 256;
/// A `style` attribute longer than this, in bytes, is read once and kept, not again for each
/// copy of its element.
const LONG_STYLE: usize = 256;

/// One rule of a style sheet: which elements it is for, and what it says of them.
struct Rule {
    tag: String,
    id: String,
    classes: Vec<String>,
    /// What the block says, shared by all of its selectors.
    said: Rc<[(String, String)]>,
}

impl Rule {
    /// The rule of a plain selector (`path`, `.cut`, `#a`, `g.cut`); none for one that goes by
    /// what surrounds the element.
    fn of(selector: &str, said: &Rc<[(String, String)]>) -> Option<Rule> {
        let selector = selector.trim();
        if selector.is_empty() || selector.contains([' ', '>', '+', '~', ':', '[']) {
            return None;
        }
        let mut rule = Rule { tag: String::new(), id: String::new(), classes: Vec::new(), said: Rc::clone(said) };
        // Each piece starts with its sign; the one with none is the kind of element.
        let mut rest = selector;
        while let Some(first) = rest.chars().next() {
            let sign = usize::from(matches!(first, '.' | '#'));
            let end = rest[sign..].find(['.', '#']).map_or(rest.len(), |p| p + sign);
            let name = rest[sign..end].to_string();
            match first {
                '.' => rule.classes.push(name),
                '#' => rule.id = name,
                _ => rule.tag = name.replace('*', ""),
            }
            rest = &rest[end..];
        }
        Some(rule)
    }

    fn is_for(&self, node: Node) -> bool {
        let classes = || node.attribute("class").unwrap_or("").split_whitespace();
        (self.tag.is_empty() || self.tag == node.tag_name().name())
            && (self.id.is_empty() || node.attribute("id") == Some(&self.id))
            && self.classes.iter().all(|wanted| classes().any(|c| c == wanted))
    }

    /// A rule that names the element more closely wins.
    fn closeness(&self) -> (bool, usize, bool) {
        (!self.id.is_empty(), self.classes.len(), !self.tag.is_empty())
    }
}

/// The rules of a drawing's style sheets, found by the id, the classes or the kind of element
/// they name, so that an element is tried only against the rules that may be for it.
pub(super) struct Styles {
    rules: Vec<Rule>,
    by_id: HashMap<String, Vec<usize>>,
    by_class: HashMap<String, Vec<usize>>,
    by_tag: HashMap<String, Vec<usize>>,
    /// Rules for any element (`*`).
    any: Vec<usize>,
    /// Rules tried, and classes looked up, so far.
    tries: Cell<usize>,
    /// Long `style` attributes already read, by element.
    long_styles: RefCell<HashMap<NodeId, Vec<(String, String)>>>,
}

impl Styles {
    pub(super) fn of(root: Node) -> Styles {
        let mut rules = Vec::new();
        for sheet in root.descendants().filter(|n| n.tag_name().name() == "style") {
            for text in sheet.children().filter_map(|n| n.text()) {
                add_rules(&without_comments(text), &mut rules);
            }
        }
        let mut styles = Styles {
            rules: Vec::new(),
            by_id: HashMap::new(),
            by_class: HashMap::new(),
            by_tag: HashMap::new(),
            any: Vec::new(),
            tries: Cell::new(0),
            long_styles: RefCell::new(HashMap::new()),
        };
        for (k, rule) in rules.iter().enumerate() {
            let at = |map: &mut HashMap<String, Vec<usize>>, key: &str| map.entry(key.to_string()).or_default().push(k);
            match rule.classes.first() {
                _ if !rule.id.is_empty() => at(&mut styles.by_id, &rule.id),
                Some(class) => at(&mut styles.by_class, class),
                None if !rule.tag.is_empty() => at(&mut styles.by_tag, &rule.tag),
                None => styles.any.push(k),
            }
        }
        styles.rules = rules;
        styles
    }

    /// What is said of a property of this element itself: by its `style`, the style sheets, or
    /// an attribute, the first that says.
    pub(super) fn of_element(&self, node: Node, property: &str) -> Option<String> {
        let own = node.attribute("style").and_then(|s| self.own_style(node, s, property));
        own.or_else(|| self.of_sheets(node, property))
            .or_else(|| node.attribute(property).map(str::trim).filter(|v| v.len() <= LONGEST_VALUE).map(str::to_string))
    }

    /// Whether the sheets have been tried so much that the drawing is made to hang Burin: they are
    /// no longer looked at, and the reading stops.
    pub(super) fn is_worn_out(&self) -> bool {
        self.tries.get() >= RULE_TRY_ALLOWANCE
    }

    /// What the element's own `style` says of a property; a long one read once only.
    fn own_style(&self, node: Node, style: &str, property: &str) -> Option<String> {
        if style.len() <= LONG_STYLE {
            return found(&declarations(style), property);
        }
        let mut kept = self.long_styles.borrow_mut();
        found(kept.entry(node.id()).or_insert_with(|| last_of_each(declarations(style))), property)
    }

    /// What the style sheets say of a property of the element: the last of the rules that name
    /// it most closely.
    fn of_sheets(&self, node: Node, property: &str) -> Option<String> {
        if self.rules.is_empty() || self.is_worn_out() {
            return None;
        }
        let mut maybe: Vec<usize> = self.any.clone();
        let mut add = |map: &HashMap<String, Vec<usize>>, key: &str| maybe.extend(map.get(key).into_iter().flatten());
        add(&self.by_tag, node.tag_name().name());
        if let Some(id) = node.attribute("id") {
            add(&self.by_id, id);
        }
        let mut classes = 0;
        for class in node.attribute("class").unwrap_or("").split_whitespace() {
            add(&self.by_class, class);
            classes += 1;
        }
        maybe.sort_unstable();
        maybe.dedup();
        self.tries.set(self.tries.get() + classes + maybe.len());
        let rules = maybe.iter().filter_map(|k| self.rules.get(*k)).filter(|r| r.is_for(node) && found(&r.said, property).is_some());
        // The last of those as close.
        found(&rules.max_by_key(|r| r.closeness())?.said, property)
    }
}

fn found(said: &[(String, String)], property: &str) -> Option<String> {
    said.iter().rfind(|d| d.0 == property).map(|d| d.1.clone())
}

/// The declarations among `a: b; c: d` that matter here.
fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';')
        .filter_map(|d| d.split_once(':'))
        // Nothing long is copied: the wanted names are short, and so are the values kept.
        .filter(|(name, value)| name.len() <= LONGEST_VALUE && value.len() <= 2 * LONGEST_VALUE)
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.replace("!important", "").trim().to_string()))
        .filter(|d| WANTED.contains(&d.0.as_str()) && d.1.len() <= LONGEST_VALUE)
        .collect()
}

/// The declarations with only the last of each property kept, which is the one that counts: a
/// block saying the same thing thousands of times holds it once.
fn last_of_each(said: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for d in said {
        out.retain(|o| o.0 != d.0);
        out.push(d);
    }
    out
}

fn add_rules(sheet: &str, rules: &mut Vec<Rule>) {
    for part in sheet.split('}') {
        // Inside an @media block the selector follows a second brace.
        let Some((before, body)) = part.rsplit_once('{') else { continue };
        let selectors = before.rsplit('{').next().unwrap_or(before);
        let said: Rc<[(String, String)]> = last_of_each(declarations(body)).into();
        if !said.is_empty() && !before.contains("@media print") {
            rules.extend(selectors.split(',').filter_map(|s| Rule::of(s, &said)));
        }
    }
}

fn without_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out += &rest[..start];
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    // Some programs hide a style sheet in an XML comment or CDATA marks written as text.
    (out + rest).replace("<!--", "").replace("-->", "")
}
