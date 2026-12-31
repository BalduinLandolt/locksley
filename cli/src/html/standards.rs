//! The comparison of the tables with the standards, run by `just check-html-names`. It reports
//! what a standard has and a table lacks, never the reverse: the tables keep obsolete names.
//!
//! The pages are read without an HTML parser, so no text in the first two columns of a table is
//! skipped: it is a name, `and` or one of the phrases below. The counts notice names that are
//! lost and tables that are new.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use locksley_syntax::names::is_event_handler_attribute;

use super::{ARIA, HTML, SVG, Table, contains};

/// Phrases that stand for every element.
const EVERY_ELEMENT: [&str; 4] = [
    "HTML elements",
    "Any element in the SVG namespace.",
    "Any element in the SVG namespace except for animation elements, which have a different \
     ‘fill’ attribute.",
    // The cell of `transform`.
    "For historical reasons, the transform property gets represented by different presentation \
     attributes depending on the SVG element it applies to: transform Any element in the SVG \
     namespace with the exception of the ‘pattern’, ‘linearGradient’ and ‘radialGradient’ \
     elements. ‘patternTransform’ ‘pattern’. ‘patternTransform’ gets mapped to the transform CSS \
     property [css-transforms-1]. ‘gradientTransform’ ‘linearGradient’ and ‘radialGradient’ \
     elements. ‘gradientTransform’ gets mapped to the transform CSS property [css-transforms-1].",
];

/// Phrases that name nothing the tables could have.
const NO_NAME: [&str; 6] = [
    "form-associated custom elements",
    "autonomous custom elements",
    "MathML ",
    "SVG ",
    "(in picture)",
    "(in video or audio)",
];

/// Words of the page of WAI-ARIA that are no state or property.
const NO_ARIA_NAME: [&str; 4] = ["aria-", "aria-attributes", "aria-foo", "aria-prefixed"];

/// The text between the only `start` and the `end` after it.
fn only<'p>(page: &'p str, start: &str, end: &str) -> &'p str {
    let mut parts = page.split(start).skip(1);
    match (parts.next(), parts.next()) {
        (Some(part), None) => {
            part.split_once(end)
                .unwrap_or_else(|| panic!("no {end:?} after {start:?}"))
                .0
        }
        _ => panic!("expected {start:?} once: did the markup of the page change?"),
    }
}

/// The text of `html`, which starts inside a tag, with single spaces.
fn text(html: &str) -> String {
    let text: String = html
        .split('<')
        .map(|part| part.split_once('>').map_or("", |(_, text)| text))
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The names in the text of a cell, `*` for every element. Panics at characters that no name has; other
/// words count as names, so the test reports them.
fn names(cell: &str) -> Vec<String> {
    if EVERY_ELEMENT.contains(&cell) {
        return vec!["*".to_owned()];
    }
    let mut rest = cell.to_owned();
    for phrase in NO_NAME {
        rest = rest.replace(phrase, "");
    }
    rest.split([' ', ',', ';', '‘', '’'])
        .filter(|word| !word.is_empty() && *word != "and")
        .map(|word| {
            assert!(
                word.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':'),
                "cannot read {word:?} in {cell:?}"
            );
            word.to_owned()
        })
        .collect()
}

/// A row of a table: the names in its first cell and the text of the second.
type Row = (Vec<String>, String);

/// The rows of the table that starts with `start` and has these `columns`.
fn rows(page: &str, start: &str, columns: &[&str]) -> Vec<Row> {
    let mut rows = only(page, start, "</table>")
        .split("<tr")
        .skip(1)
        .map(|row| {
            let cells: Vec<String> = row
                .split("<t")
                .skip(1)
                // The `<tbody>` after the header.
                .filter(|cell| !cell.starts_with("body"))
                .map(text)
                .collect();
            assert_eq!(cells.len(), columns.len(), "the cells of a row: {cells:?}");
            cells
        });
    assert_eq!(rows.next().unwrap_or_default(), columns, "the header");
    rows.map(|cells| (names(&cells[0]), cells[1].clone()))
        .collect()
}

/// Attributes, each with one of its elements.
type Attributes = Vec<(String, String)>;

fn attributes(rows: Vec<Row>) -> Attributes {
    let mut attributes = Vec::new();
    for (subjects, cell) in rows {
        let elements = names(&cell);
        // The SVG index lists the handlers of the window without an element.
        let without = cell == "form-associated custom elements"
            || subjects.iter().all(|name| is_event_handler_attribute(name));
        assert!(
            !subjects.is_empty() && (!elements.is_empty() || without),
            "cannot read the row {subjects:?}, {cell:?}"
        );
        for name in subjects {
            attributes.extend(elements.iter().map(|e| (name.clone(), e.clone())));
        }
    }
    attributes
}

/// Checks that a page has at least `count` entries, as many as when the number was last set:
/// names that are lost or stand in another place must not go unnoticed.
#[track_caller]
fn at_least(count: usize, what: &str, found: usize) {
    assert!(
        found >= count,
        "{found} {what}, expected {count}: lower the number if none moved to another place"
    );
}

/// Checks the number of tables or lists in a page: a new one could hold names.
#[track_caller]
fn exactly(count: usize, tag: &str, page: &str) {
    let found = page.to_ascii_lowercase().matches(tag).count();
    assert!(
        found == count,
        "{found} {tag} in the page, expected {count}: look for names in a new place, then \
         change the number"
    );
}

fn missing_elements(table: &Table, elements: &[String]) -> Vec<String> {
    elements
        .iter()
        .filter(|name| table.element(name).is_none())
        .map(|name| format!("the element `{name}`"))
        .collect()
}

/// The attributes that `table` lacks, each with its elements.
fn missing(table: &Table, attributes: &Attributes) -> Vec<String> {
    let mut missing: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (attribute, element) in attributes {
        let known = is_event_handler_attribute(attribute)
            || contains(&ARIA, attribute)
            || contains(table.global(), attribute)
            || table.element(element).is_some_and(|row| row.has(attribute));
        if !known {
            missing.entry(attribute).or_default().push(element);
        }
    }
    missing
        .into_iter()
        .map(|(attribute, elements)| format!("`{attribute}` of {}", elements.join(", ")))
        .collect()
}

fn page(name: &str) -> String {
    let dir = std::env::var("HTML_STANDARDS")
        .expect("HTML_STANDARDS names the directory with the pages of the standards");
    let path = Path::new(&dir).join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Fails if `table` lacks `names`.
fn assert_none(table: &str, names: &[String]) {
    let report: Vec<String> = names
        .iter()
        .map(|name| format!("{table} lacks {name}"))
        .collect();
    assert!(report.is_empty(), "\n{}", report.join("\n"));
}

#[test]
#[ignore = "needs the pages of the standards; run by `just check-html-names`"]
fn html_elements_and_attributes() {
    let page = page("html.html");
    exactly(6, "<table", &page);
    let columns = [
        "Element",
        "Description",
        "Categories",
        "Parents†",
        "Children",
        "Attributes",
        "Interface",
    ];
    let elements: Vec<String> = rows(&page, "<table><caption>List of elements<", &columns)
        .into_iter()
        .flat_map(|(names, _)| names)
        .collect();
    at_least(115, "HTML elements", elements.len());
    let columns = ["Attribute", "Element(s)", "Description", "Value"];
    let attributes = attributes(rows(&page, "<table id=attributes-1>", &columns));
    at_least(292, "HTML attributes", attributes.len());
    let mut lacking = missing_elements(&HTML, &elements);
    lacking.extend(missing(&HTML, &attributes));
    assert_none("cli/src/html/html.txt", &lacking);
}

#[test]
#[ignore = "needs the pages of the standards; run by `just check-html-names`"]
fn event_handlers() {
    let columns = ["Attribute", "Element(s)", "Description", "Value"];
    let handlers = attributes(rows(
        &page("html.html"),
        "<table id=ix-event-handlers>",
        &columns,
    ));
    at_least(89, "event handlers", handlers.len());
    let lacking: Vec<String> = handlers
        .into_iter()
        .filter(|(name, _)| !is_event_handler_attribute(name))
        .map(|(name, _)| format!("`{name}`"))
        .collect();
    assert_none("EVENT_HANDLER_ATTRIBUTES in syntax/src/names.rs", &lacking);
}

#[test]
#[ignore = "needs the pages of the standards; run by `just check-html-names`"]
fn svg_elements_and_attributes() {
    let elements = page("svg-elements.html");
    exactly(1, "<ul", &elements);
    exactly(0, "<table", &elements);
    let list = only(&elements, "<ul class=\"element-index\"", "</ul>");
    let elements = names(&text(list));
    at_least(63, "SVG elements", elements.len());
    let mut lacking = missing_elements(&SVG, &elements);

    // The list of presentation attributes in this page is not read: it has all properties, also
    // `path-length`, whose attribute is `pathLength`. The normative table is that of styling.
    let index = page("svg-attributes.html");
    exactly(1, "<table", &index);
    let columns = [
        "Attribute",
        "Elements on which the attribute may be specified",
        "Anim.",
    ];
    let start = "<table class=\"proptable attrtable\"";
    let index = attributes(rows(&index, start, &columns));
    at_least(3934, "SVG attributes", index.len());
    lacking.extend(missing(&SVG, &index));

    let styling = page("svg-styling.html");
    exactly(8, "<table", &styling);
    let columns = [
        "Properties with a presentation attribute",
        "Elements that support the presentation attribute",
    ];
    let presentation = attributes(rows(&styling, "<table class=\"vert\"", &columns));
    at_least(94, "presentation attributes", presentation.len());
    lacking.extend(missing(&SVG, &presentation));
    assert_none("cli/src/html/svg.txt", &lacking);
}

#[test]
#[ignore = "needs the pages of the standards; run by `just check-html-names`"]
fn aria_states_and_properties() {
    let page = page("aria.html");
    assert!(page.contains("</html>"), "the page of WAI-ARIA has no end");
    // Every word of the page, wherever it stands: the prefix is enough to find a name.
    let words: BTreeSet<&str> = page
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|word| word.starts_with("aria-") && !NO_ARIA_NAME.contains(word))
        .collect();
    at_least(48, "states and properties", words.len());
    let lacking: Vec<String> = words
        .iter()
        .filter(|name| !contains(&ARIA, name))
        .map(|name| format!("`{name}`"))
        .collect();
    assert_none("cli/src/html/aria.txt", &lacking);
}
