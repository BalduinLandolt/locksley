//! The lint `unknown_element_or_attribute` (`locksley check --strict-html`).

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::LazyLock,
};

use locksley_syntax::{
    ast::{Attribute, Element, HtmlName, HtmlNameFragment, Template},
    datastar::did_you_mean,
    lint::Finding,
    names::{self, TextContext},
};

use crate::elements::{attribute_start, walk};

#[cfg(test)]
mod standards;

pub(crate) const LINT: &str = "unknown_element_or_attribute";

static HTML: LazyLock<Table> = LazyLock::new(|| Table::new(include_str!("html/html.txt")));
static SVG: LazyLock<Table> = LazyLock::new(|| Table::new(include_str!("html/svg.txt")));
/// The attributes that every HTML and SVG element takes for assistive technology.
static ARIA: LazyLock<Vec<&str>> = LazyLock::new(|| lines(include_str!("html/aria.txt")).collect());

fn lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// The attributes of each element, by its name in lower case.
struct Table(BTreeMap<String, Row>);

#[derive(Default)]
struct Row {
    /// The name as the standard writes it.
    name: &'static str,
    attributes: Vec<&'static str>,
}

impl Table {
    fn new(text: &'static str) -> Self {
        let mut rows: BTreeMap<String, Row> = BTreeMap::new();
        for line in lines(text) {
            let (name, attributes) = line.split_once(':').unwrap_or((line, ""));
            let row = rows.entry(name.to_ascii_lowercase()).or_default();
            row.name = name;
            row.attributes.extend(attributes.split_ascii_whitespace());
        }
        Self(rows)
    }

    /// The row of an element; the parser ignores the case of names, and in SVG corrects it.
    fn element(&self, name: &str) -> Option<&Row> {
        self.0
            .get(&name.to_ascii_lowercase())
            .filter(|row| row.name != "*")
    }

    fn elements(&self) -> impl Iterator<Item = &Row> {
        self.0.values().filter(|row| row.name != "*")
    }

    fn global(&self) -> &[&'static str] {
        self.0.get("*").map_or(&[], |row| &row.attributes)
    }
}

impl Row {
    fn has(&self, attribute: &str) -> bool {
        contains(&self.attributes, attribute)
    }
}

fn contains(names: &[&str], name: &str) -> bool {
    names.iter().any(|other| other.eq_ignore_ascii_case(name))
}

/// The languages an element can belong to. Without any (in `math`) nothing is checked.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Languages {
    html: bool,
    svg: bool,
}

impl Languages {
    /// The root of a template: the caller can put it in an `svg`.
    const ROOT: Self = Self {
        html: true,
        svg: true,
    };
    const HTML: Self = Self {
        html: true,
        svg: false,
    };
    const SVG: Self = Self {
        html: false,
        svg: true,
    };
    const NONE: Self = Self {
        html: false,
        svg: false,
    };

    fn tables(self) -> impl Iterator<Item = &'static Table> {
        let html = self.html.then(|| &*HTML);
        html.into_iter().chain(self.svg.then(|| &*SVG))
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::SVG => "SVG",
            Self::HTML => "HTML",
            _ => "HTML or SVG",
        }
    }
}

/// Reports the elements and attributes that the tables do not have. Offsets are those of the
/// template's source.
pub(crate) fn lint(template: &Template) -> Vec<Finding> {
    let mut findings = Vec::new();
    walk(
        &template.markups,
        Languages::ROOT,
        &mut |element, around| {
            let start = match (&element.name, element.attrs.first()) {
                (Some(name), _) => names::first_span(name).byte_range().start,
                (None, Some(attribute)) => attribute_start(attribute),
                (None, None) => return around,
            };
            let Some((own, inside)) = languages_of(element, around) else {
                if let Some(name) = &element.name {
                    findings.push(unknown_element(name, around).anchors([start]));
                }
                return around;
            };
            for attribute in &element.attrs {
                if let Attribute::Named { name, .. } = attribute
                    && let Some(finding) = unknown_attribute(element, own, name)
                {
                    findings.push(finding.anchors([start, attribute_start(attribute)]));
                }
            }
            inside
        },
    );
    findings
}

fn tag(element: &Element) -> String {
    element
        .name
        .as_ref()
        .map_or_else(|| "div".to_owned(), HtmlName::to_string)
}

/// The languages in which `element` exists of those `around` it, and those of its children.
/// `None` if it exists in none.
fn languages_of(element: &Element, around: Languages) -> Option<(Languages, Languages)> {
    if around == Languages::NONE {
        return Some((Languages::NONE, Languages::NONE));
    }
    if element
        .name
        .as_ref()
        .is_some_and(names::has_quoted_fragment)
    {
        return Some((Languages::NONE, Languages::ROOT));
    }
    let name = tag(element);
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    if is("svg") {
        return Some((Languages::SVG, Languages::SVG));
    }
    if around.html && is("math") {
        return Some((Languages::NONE, Languages::NONE));
    }
    // A custom element takes any attribute:
    // https://html.spec.whatwg.org/multipage/custom-elements.html#autonomous-custom-element
    if around.html && name.contains('-') {
        return Some((Languages::NONE, Languages::HTML));
    }
    let own = Languages {
        html: around.html && HTML.element(&name).is_some(),
        svg: around.svg && SVG.element(&name).is_some(),
    };
    let foreign = TextContext {
        raw_text: None,
        foreign: true,
    };
    match own {
        Languages::NONE => None,
        Languages::SVG if !foreign.inside(&name).foreign => Some((own, Languages::HTML)),
        _ => Some((own, own)),
    }
}

fn unknown_element(name: &HtmlName, around: Languages) -> Finding {
    let text = name.to_string();
    let finding = Finding::new(
        LINT,
        range(name),
        format!("there is no {} element `{text}`", around.as_str()),
    );
    let candidates: Vec<&str> = around
        .tables()
        .flat_map(Table::elements)
        .map(|row| row.name)
        .collect();
    if around == Languages::HTML && SVG.element(&text).is_some() {
        finding.help(format!("`{text}` is an SVG element, which goes in `svg`"))
    } else if around == Languages::SVG && HTML.element(&text).is_some() {
        finding.help(format!(
            "`{text}` is an HTML element, which goes in the `foreignObject` of an `svg`"
        ))
    } else if let Some(suggestion) = suggest(&text, &candidates) {
        finding.help(format!("did you mean `{suggestion}`?"))
    } else if around.html {
        finding.help("the name of a custom element has a `-`")
    } else {
        finding
    }
}

fn unknown_attribute(element: &Element, languages: Languages, name: &HtmlName) -> Option<Finding> {
    let text = name.to_string();
    if languages == Languages::NONE
        || names::is_unchecked_attribute(name)
        || names::is_event_handler_attribute(&text)
        || contains(&ARIA, &text)
        || is_data_attribute(&text)
    {
        return None;
    }
    let element = tag(element);
    let mut candidates = ARIA.clone();
    for table in languages.tables() {
        candidates.extend(table.global());
        candidates.extend(
            table
                .element(&element)
                .iter()
                .flat_map(|row| &row.attributes),
        );
    }
    if contains(&candidates, &text) {
        return None;
    }
    let finding = Finding::new(
        LINT,
        range(name),
        format!("`{element}` has no attribute `{text}`"),
    );
    let elsewhere = Languages {
        html: !languages.html,
        svg: !languages.svg,
    };
    Some(if let Some(owners) = owners(&text, languages) {
        finding.help(format!("it is an attribute of {owners}"))
    } else if let Some(owners) = owners(&text, elsewhere) {
        finding.help(format!(
            "in {} it is an attribute of {owners}",
            elsewhere.as_str()
        ))
    } else if let Some(suggestion) = suggest(&text, &candidates) {
        finding.help(format!("did you mean `{suggestion}`?"))
    } else {
        finding.help(format!(
            "an attribute that is not in the standards goes in quotes: `{text:?}`"
        ))
    })
}

fn owners(attribute: &str, languages: Languages) -> Option<String> {
    if languages
        .tables()
        .any(|table| contains(table.global(), attribute))
    {
        return Some("every element".to_owned());
    }
    let owners: BTreeSet<String> = languages
        .tables()
        .flat_map(Table::elements)
        .filter(|row| row.has(attribute))
        .map(|row| format!("`{}`", row.name))
        .collect();
    match owners.len() {
        0 => None,
        1..=MAX_OWNERS => Some(owners.into_iter().collect::<Vec<_>>().join(", ")),
        _ => Some("other elements".to_owned()),
    }
}

fn suggest<'n>(name: &str, names: &[&'n str]) -> Option<&'n str> {
    if let Some(swapped) = names.iter().find(|other| is_swapped(name, other)) {
        return Some(swapped);
    }
    let lower: Vec<String> = names.iter().map(|name| name.to_ascii_lowercase()).collect();
    let suggestion = did_you_mean(&name.to_ascii_lowercase(), lower.iter().map(String::as_str))?;
    let index = lower.iter().position(|name| name == suggestion)?;
    names.get(index).copied()
}

/// Whether two neighbouring letters are swapped (`herf`, `dvi`), which [`did_you_mean`]
/// counts as two changes, too many in a short name.
fn is_swapped(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    let (a, b) = (a.as_bytes(), b.as_bytes());
    match a.iter().zip(b).position(|(a, b)| a != b) {
        Some(at) => {
            a.len() == b.len()
                && a.get(at) == b.get(at + 1)
                && a.get(at + 1) == b.get(at)
                && a.get(at + 2..) == b.get(at + 2..)
        }
        None => false,
    }
}

const MAX_OWNERS: usize = 6;

fn is_data_attribute(name: &str) -> bool {
    name.get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data-"))
        && name.len() > 5
}

fn range(name: &HtmlName) -> Range<usize> {
    let start = names::first_span(name).byte_range();
    let mut end = name.name.iter().filter_map(|fragment| match fragment {
        HtmlNameFragment::Ident(ident) => Some(ident.token.span()),
        HtmlNameFragment::LitInt(lit) => Some(lit.token.span()),
        HtmlNameFragment::LitStr(lit) => Some(lit.token.span()),
        HtmlNameFragment::Empty => None,
    });
    start.start
        ..end
            .next_back()
            .map_or(start.end, |span| span.byte_range().end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_have_what_the_standards_have() {
        for (table, element, attribute) in [
            (&*HTML, "input", "placeholder"),
            (&*HTML, "input", "capture"),
            (&*HTML, "marquee", "direction"),
            (&*HTML, "select", "multiple"),
            (&*SVG, "svg", "viewBox"),
            (&*SVG, "path", "d"),
            (&*SVG, "feGaussianBlur", "stdDeviation"),
        ] {
            let row = table.element(element).expect(element);
            assert!(row.has(attribute), "{element} {attribute}");
        }
        for (table, attribute) in [(&*HTML, "hidden"), (&*SVG, "xlink:href")] {
            assert!(contains(table.global(), attribute), "{attribute}");
        }
        assert!(contains(&ARIA, "aria-label") && contains(&ARIA, "role"));
        assert!(HTML.element("*").is_none());
        assert!(HTML.element("selectedcontent").is_some());
        assert!(HTML.element("path").is_none());
        assert!(HTML.elements().count() > 140 && SVG.elements().count() > 90);
    }
}
