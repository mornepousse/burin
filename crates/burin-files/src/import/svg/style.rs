//! What a drawing's style sheets and style attributes say of an element.

use roxmltree::Node;

/// The properties that decide whether something shows, and how a text is written.
const WANTED: [&str; 6] = ["display", "visibility", "clip-path", "mask", "font-size", "text-anchor"];

/// One rule of a style sheet: which elements it is for, and what it says of them.
struct Rule {
    tag: String,
    id: String,
    classes: Vec<String>,
    said: Vec<(String, String)>,
}

impl Rule {
    /// The rule of a plain selector (`path`, `.cut`, `#a`, `g.cut`); none for one that goes by
    /// what surrounds the element.
    fn of(selector: &str, said: &[(String, String)]) -> Option<Rule> {
        let selector = selector.trim();
        if selector.is_empty() || selector.contains([' ', '>', '+', '~', ':', '[']) {
            return None;
        }
        let mut rule = Rule { tag: String::new(), id: String::new(), classes: Vec::new(), said: said.to_vec() };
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

/// The rules of a drawing's style sheets.
pub(super) struct Styles(Vec<Rule>);

impl Styles {
    pub(super) fn of(root: Node) -> Styles {
        let mut rules = Vec::new();
        for sheet in root.descendants().filter(|n| n.tag_name().name() == "style") {
            for text in sheet.children().filter_map(|n| n.text()) {
                add_rules(&without_comments(text), &mut rules);
            }
        }
        Styles(rules)
    }

    /// What is said of a property of this element itself: by its `style`, the style sheets, or
    /// an attribute, the first that says.
    pub(super) fn of_element(&self, node: Node, property: &str) -> Option<String> {
        let own = node.attribute("style").and_then(|s| found(&declarations(s), property));
        own.or_else(|| {
            let rules = self.0.iter().filter(|r| r.is_for(node) && found(&r.said, property).is_some());
            // The last of those as close.
            found(&rules.max_by_key(|r| r.closeness())?.said, property)
        })
        .or_else(|| node.attribute(property).map(|v| v.trim().to_string()))
    }
}

fn found(said: &[(String, String)], property: &str) -> Option<String> {
    said.iter().rfind(|d| d.0 == property).map(|d| d.1.clone())
}

/// The declarations among `a: b; c: d` that matter here.
fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.replace("!important", "").trim().to_string()))
        .filter(|d| WANTED.contains(&d.0.as_str()))
        .collect()
}

fn add_rules(sheet: &str, rules: &mut Vec<Rule>) {
    for part in sheet.split('}') {
        // Inside an @media block the selector follows a second brace.
        let Some((before, body)) = part.rsplit_once('{') else { continue };
        let selectors = before.rsplit('{').next().unwrap_or(before);
        let said = declarations(body);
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
