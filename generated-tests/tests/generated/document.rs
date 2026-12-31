//! The document an HTML parser (html5ever) builds from rendered output.

#[cfg(not(feature = "strict-values"))]
use std::collections::BTreeSet;

use html5ever::{ParseOpts, parse_document, tendril::TendrilSink, tree_builder::TreeBuilderOpts};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use proptest::{prop_assert_eq, test_runner::TestCaseResult};

/// The harmless value.
pub const PLACEHOLDER: &str = "PLACEHOLDER";

/// A node of a parsed document. Adjacent text is one node; empty text is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    Doctype(String),
    Element {
        name: String,
        attributes: Vec<(String, Value)>,
        children: Vec<Node>,
    },
    Text(String),
    Comment(String),
}

/// An attribute's value; `srcdoc` holds a document of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    Document(Vec<Node>),
}

/// Whether the browser runs scripts. If it does, the content of `noscript` is one text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scripting {
    On,
    Off,
}

fn parse(html: &str, scripting: Scripting) -> Vec<Node> {
    let options = ParseOpts {
        tree_builder: TreeBuilderOpts {
            scripting_enabled: scripting == Scripting::On,
            ..TreeBuilderOpts::default()
        },
        ..ParseOpts::default()
    };
    let dom = parse_document(RcDom::default(), options).one(html);
    children(&dom.document, scripting)
}

fn children(parent: &Handle, scripting: Scripting) -> Vec<Node> {
    let children = parent.children.borrow();
    children
        .iter()
        .map(|child| node(child, scripting))
        .collect()
}

fn node(handle: &Handle, scripting: Scripting) -> Node {
    match &handle.data {
        NodeData::Doctype { name, .. } => Node::Doctype(name.to_string()),
        NodeData::Text { contents } => Node::Text(contents.borrow().to_string()),
        NodeData::Comment { contents } => Node::Comment(contents.to_string()),
        NodeData::Element {
            name,
            attrs,
            template_contents,
            ..
        } => Node::Element {
            name: name.local.to_string(),
            attributes: attrs
                .borrow()
                .iter()
                .map(|attribute| {
                    let local = &attribute.name.local;
                    let name = match &attribute.name.prefix {
                        Some(prefix) => format!("{prefix}:{local}"),
                        None => local.to_string(),
                    };
                    let value = if name == "srcdoc" {
                        Value::Document(parse(&attribute.value, scripting))
                    } else {
                        Value::Text(attribute.value.to_string())
                    };
                    (name, value)
                })
                .collect(),
            children: match template_contents.borrow().as_ref() {
                Some(contents) => children(contents, scripting),
                None => children(handle, scripting),
            },
        },
        NodeData::Document | NodeData::ProcessingInstruction { .. } => {
            unreachable!("not a child in an HTML document")
        }
    }
}

/// What the HTML parser makes of NUL in a text.
#[derive(Clone, Copy)]
pub enum Nul {
    Dropped,
    Replaced,
}

impl Nul {
    /// `text` as the HTML parser reads it: line breaks are `\n`.
    pub fn normalize(self, text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        match self {
            Self::Dropped => text.replace('\0', ""),
            Self::Replaced => text.replace('\0', "\u{fffd}"),
        }
    }
}

/// The nodes with `change` applied to every text and attribute value, normalized for its
/// place. Text that becomes empty is dropped.
fn map(
    nodes: Vec<Node>,
    scripting: Scripting,
    nul: Nul,
    change: &dyn Fn(&str) -> String,
) -> Vec<Node> {
    nodes
        .into_iter()
        .map(|node| match node {
            Node::Text(text) => Node::Text(nul.normalize(&change(&text))),
            Node::Element {
                name,
                attributes,
                children,
            } => {
                let attributes = attributes.into_iter().map(|(name, value)| {
                    let value = match value {
                        Value::Text(text) => Value::Text(Nul::Replaced.normalize(&change(&text))),
                        // The parser has read the attribute's value before the document.
                        Value::Document(nodes) => {
                            let change = |text: &str| Nul::Replaced.normalize(&change(text));
                            Value::Document(map(nodes, scripting, Nul::Dropped, &change))
                        }
                    };
                    (name, value)
                });
                let nul = match (name.as_str(), nul) {
                    // The content of a `title` in `svg` is HTML.
                    ("title", Nul::Replaced) => Nul::Dropped,
                    ("title" | "textarea" | "svg" | "script" | "style", _) => Nul::Replaced,
                    ("noscript", _) if scripting == Scripting::On => Nul::Replaced,
                    _ => nul,
                };
                Node::Element {
                    attributes: attributes.collect(),
                    children: map(children, scripting, nul, change),
                    name,
                }
            }
            node => node,
        })
        .filter(|node| *node != Node::Text(String::new()))
        .collect()
}

/// The documents of `html` with scripting on and off, without the order of attributes and of
/// classes, and with a class that is written twice once.
#[cfg(not(feature = "strict-values"))]
pub fn unordered(html: &str) -> [Vec<Node>; 2] {
    fn sort(nodes: Vec<Node>) -> Vec<Node> {
        nodes
            .into_iter()
            .map(|node| match node {
                Node::Element {
                    name,
                    mut attributes,
                    children,
                } => {
                    for (name, value) in &mut attributes {
                        if let ("class", Value::Text(text)) = (name.as_str(), value) {
                            let classes: BTreeSet<&str> = text.split_ascii_whitespace().collect();
                            *text = classes.into_iter().collect::<Vec<_>>().join(" ");
                        }
                    }
                    attributes.sort_by(|(a, _), (b, _)| a.cmp(b));
                    Node::Element {
                        name,
                        attributes,
                        children: sort(children),
                    }
                }
                node => node,
            })
            .collect()
    }
    [Scripting::On, Scripting::Off].map(|scripting| sort(parse(html, scripting)))
}

/// Checks that `render(value)` parses to the document of a harmless value, with `value` in
/// its place.
pub fn only_value_differs(value: &str, render: impl Fn(&str) -> String) -> TestCaseResult {
    renders_as(value, |text| text.replace(PLACEHOLDER, value), render)
}

/// Checks that `render(value)` parses to the document of [`PLACEHOLDER`] with `change`
/// applied to its texts and attribute values, with scripting on and off.
pub fn renders_as(
    value: &str,
    change: impl Fn(&str) -> String,
    render: impl Fn(&str) -> String,
) -> TestCaseResult {
    let html = render(value);
    let harmless = render(PLACEHOLDER);
    for scripting in [Scripting::On, Scripting::Off] {
        let expected = map(
            parse(&harmless, scripting),
            scripting,
            Nul::Dropped,
            &change,
        );
        prop_assert_eq!(
            parse(&html, scripting),
            expected,
            "with scripting {:?}, the value changes the document of {}",
            scripting,
            html
        );
    }
    Ok(())
}

/// The text directly in the first element `name` of the document.
pub fn text_of(html: &str, name: &str) -> String {
    fn find(nodes: &[Node], wanted: &str) -> Option<String> {
        nodes.iter().find_map(|node| match node {
            Node::Element { name, children, .. } if name == wanted => {
                Some(match children.first() {
                    Some(Node::Text(text)) => text.clone(),
                    _ => String::new(),
                })
            }
            Node::Element { children, .. } => find(children, wanted),
            _ => None,
        })
    }
    find(&parse(html, Scripting::On), name).unwrap_or_else(|| panic!("no `{name}` in {html:?}"))
}

/// The value of the first attribute `name` in the document, in source order.
pub fn attribute(html: &str, name: &str) -> String {
    fn find(nodes: &[Node], wanted: &str) -> Option<String> {
        nodes.iter().find_map(|node| {
            let Node::Element {
                attributes,
                children,
                ..
            } = node
            else {
                return None;
            };
            attributes
                .iter()
                .find_map(|(name, value)| match value {
                    Value::Text(text) if name == wanted => Some(text.clone()),
                    _ => None,
                })
                .or_else(|| find(children, wanted))
        })
    }
    find(&parse(html, Scripting::On), name)
        .unwrap_or_else(|| panic!("no attribute `{name}` in {html:?}"))
}
