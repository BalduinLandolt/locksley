//! The table of lints.

use crate::datastar::did_you_mean;

/// What a finding of a lint does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Nothing: it is not reported.
    Allow,
    /// It is reported.
    Warn,
    /// It is reported as an error.
    Deny,
}

impl Level {
    /// `allow`, `warn` or `deny`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Warn => "warn",
            Self::Deny => "deny",
        }
    }

    /// The level called `name`.
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Allow, Self::Warn, Self::Deny]
            .into_iter()
            .find(|level| level.as_str() == name)
    }
}

/// A lint of `locksley check`.
#[derive(Debug)]
pub struct Lint {
    /// The snake_case name, as in `locksley.toml` and in suppression comments.
    pub name: &'static str,
    /// The level without configuration.
    pub default: Level,
    /// What it reports, in one line.
    pub summary: &'static str,
    /// Whether `locksley check --fix` can fix findings of it; not every one has a fix.
    pub fixable: bool,
    /// A form it reports and one it does not.
    pub example: Example,
    /// Whether only the CLI runs it, not the functions of [`lint`](crate::lint).
    pub cli_only: bool,
}

/// A form that a lint reports, and the form to write instead.
#[derive(Debug)]
pub struct Example {
    /// What the two forms are.
    pub input: Input,
    /// Reported.
    pub wrong: &'static str,
    /// Not reported.
    pub right: &'static str,
}

/// What an [`Example`] is a piece of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The body of `html!`, with the feature `datastar`.
    Datastar,
    /// The body of `html!`, without the feature `datastar`.
    Plain,
    /// The body of `ids!`.
    Ids,
    /// A Rust file.
    File,
}

/// The lint called `name`.
pub fn find(name: &str) -> Option<&'static Lint> {
    REGISTRY.iter().find(|lint| lint.name == name)
}

/// The lint name that `name` is probably a misspelling of.
pub fn suggest(name: &str) -> Option<&'static str> {
    did_you_mean(name, REGISTRY.iter().map(|lint| lint.name))
}

const fn lint(
    name: &'static str,
    default: Level,
    summary: &'static str,
    input: Input,
    wrong: &'static str,
    right: &'static str,
) -> Lint {
    Lint {
        name,
        default,
        summary,
        fixable: false,
        example: Example {
            input,
            wrong,
            right,
        },
        cli_only: false,
    }
}

impl Lint {
    const fn fixable(mut self) -> Self {
        self.fixable = true;
        self
    }

    const fn cli_only(mut self) -> Self {
        self.cli_only = true;
        self
    }
}

/// Every lint, sorted by name.
pub const REGISTRY: &[Lint] = &[
    lint(
        "class_alias",
        Level::Allow,
        "a class or id splice of a local that is only another name for a constant",
        Input::Plain,
        "@let kind = class::OPEN; p.(kind) {}",
        "p.open {}",
    ),
    lint(
        "client_routing",
        Level::Warn,
        "a link to `#` with a click handler",
        Input::Datastar,
        "a href=\"#\" data-on:click=js!{ $open = true } { \"Open\" }",
        "button data-on:click=js!{ $open = true } { \"Open\" }",
    ),
    lint(
        "constant_id_new",
        Level::Warn,
        "`Id::new(\"..\")` in a template: a fixed id that is not declared",
        Input::Datastar,
        "p #(Id::new(\"intro\")) {}",
        "p #intro {}",
    ),
    lint(
        "constant_in_class_splice",
        Level::Warn,
        "a class or id splice that only chooses between constants",
        Input::Datastar,
        "p.(if open { class::OPEN } else { class::CLOSED }) {}",
        "p.open[open].closed[!open] {}",
    ),
    lint(
        "constant_splice",
        Level::Deny,
        "a splice of a class or id constant, instead of the literal",
        Input::Plain,
        "p.(class::OPEN) {}",
        "p.open {}",
    )
    .fixable(),
    lint(
        "data_show_without_hidden",
        Level::Allow,
        "`data-show` on an element without a `style`, which flashes before Datastar runs",
        Input::Datastar,
        "p data-show=js!{ $open } {}",
        "p style=\"display: none\" data-show=js!{ $open } {}",
    ),
    lint(
        "empty_signal_filter",
        Level::Warn,
        "a signal filter that lets nothing through: `include = []` or `exclude = \"\"`",
        Input::Datastar,
        "pre data-json-signals=js!{ include = [] } {}",
        "pre data-json-signals=js!{ include = [$query] } {}",
    ),
    lint(
        "family_splice",
        Level::Deny,
        "a splice of an id family's function or of `id!`, instead of the literal",
        Input::Plain,
        "p #(id::book__(id)) {}",
        "p #book-(id) {}",
    )
    .fixable(),
    lint(
        "id_family_overlap",
        Level::Warn,
        "two families of one `ids!` that can render the same id",
        Input::Ids,
        "row-(&'static str), row-(i64)-(i64)",
        "row-(i64), cell-(i64)-(i64)",
    ),
    lint(
        "id_from_loop_index",
        Level::Warn,
        "an element id built from the index of a loop, which moves when the list changes",
        Input::Datastar,
        "@for (i, book) in books.iter().enumerate() { li #book-(i) { (book.title) } }",
        "@for book in &books { li #book-(book.id) { (book.title) } }",
    ),
    lint(
        "id_from_string",
        Level::Warn,
        "a string as an id, instead of an `Id` or a family",
        Input::Datastar,
        "li #(format!(\"book-{}\", book.id)) {}",
        "li #book-(book.id) {}",
    ),
    lint(
        "id_list_of_one",
        Level::Deny,
        "a list with one id, instead of the id",
        Input::Plain,
        "p aria-labelledby=(#title) {}",
        "p aria-labelledby=#title {}",
    )
    .fixable(),
    lint(
        "inline_handler",
        Level::Warn,
        "an event handler attribute with inline JavaScript",
        Input::Datastar,
        "button onclick=\"history.back()\" {}",
        "button data-on:click=js!{ @back() } {}",
    ),
    lint(
        "local_signal_deserialized",
        Level::Warn,
        "a local signal (`_name`) that `Deserialize` expects, although the server never gets it",
        Input::File,
        "#[derive(Signals, Deserialize)] struct Search { query: String, _open: bool }",
        "#[derive(Signals, Deserialize)] struct Search { query: String, \
         #[serde(skip_deserializing)] _open: bool }",
    )
    .cli_only(),
    lint(
        "polling",
        Level::Warn,
        "`data-on-interval` that calls `@get` or `@query`",
        Input::Datastar,
        "div data-on-interval__duration.60s=js!{ @get(Stock, signals = none) } {}",
        "div data-init=js!{ @get(StockStream, signals = none) } {}",
    ),
    lint(
        "quoted_checkable_name",
        Level::Warn,
        "a quoted class or id that could be checked",
        Input::Datastar,
        "div.\"panel\" {}",
        "div.panel {}",
    )
    .fixable(),
    lint(
        "quoted_datastar_name",
        Level::Warn,
        "a quoted Datastar attribute that could be checked",
        Input::Datastar,
        "button \"data-on:click\"=js!{ $open = true } {}",
        "button data-on:click=js!{ $open = true } {}",
    )
    .fixable(),
    lint(
        "quoted_id_with_space",
        Level::Warn,
        "a quoted id with a space, which is two ids",
        Input::Datastar,
        "p aria-labelledby=# \"title hint\" {}",
        "p aria-labelledby=(#title #hint) {}",
    ),
    lint(
        "script_style_splice",
        Level::Warn,
        "content of `script` or `style` that compiles and is probably a mistake",
        Input::Datastar,
        "script { \"let x = \\\"\" (json(name)) \"\\\";\" }",
        "script { \"let x = \" (json(name)) \";\" }",
    ),
    lint(
        "signal_patch_filter_alone",
        Level::Warn,
        "`data-on-signal-patch-filter` on an element without `data-on-signal-patch`",
        Input::Datastar,
        "div data-on-signal-patch-filter=js!{ include = [$query] } {}",
        "div data-on-signal-patch=js!{ $page = 1 } \
         data-on-signal-patch-filter=js!{ include = [$query] } {}",
    ),
    lint(
        "spaced_dot_in_name",
        Level::Warn,
        "a space before a `.` that is part of a `data-` name (without the feature `datastar`)",
        Input::Plain,
        "div data-ignore__self .card {}",
        "div.card data-ignore__self {}",
    ),
    lint(
        "spliced_id_reference",
        Level::Deny,
        "`attr=#(id)` for one spliced id, instead of `attr=(id)`",
        Input::Plain,
        "label for=#(id) {}",
        "label for=(id) {}",
    )
    .fixable(),
    lint(
        "suppression_without_reason",
        Level::Warn,
        "a suppression comment without a reason, which has no effect",
        Input::File,
        "fn f() {\n    // locksley: allow(polling)\n    g();\n}",
        "fn f() {\n    // locksley: allow(polling) the supplier has no stream\n    g();\n}",
    ),
    lint(
        "unknown_element_or_attribute",
        Level::Allow,
        "an element or attribute that HTML, SVG and ARIA do not have (`--strict-html` denies it)",
        Input::Plain,
        "p { input placehodler=\"Title\"; }",
        "p { input placeholder=\"Title\"; }",
    )
    .cli_only(),
    lint(
        "unknown_lint",
        Level::Warn,
        "a suppression comment that names no lint",
        Input::File,
        "fn f() {\n    // locksley: allow(poling) the supplier has no stream\n    g();\n}",
        "fn f() {\n    // locksley: allow(polling) the supplier has no stream\n    g();\n}",
    ),
    lint(
        "url_from_string",
        Level::Warn,
        "a URL built from strings, instead of a typed route",
        Input::Datastar,
        "a href=(format!(\"/books/{}\", book.id)) {}",
        "a href=(BookPage { id: book.id }) {}",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted_and_snake_case() {
        assert!(REGISTRY.windows(2).all(|pair| pair[0].name < pair[1].name));
        for lint in REGISTRY {
            assert!(
                lint.name
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
                "{}",
                lint.name
            );
        }
    }

    #[test]
    fn misspelled_names_get_a_suggestion() {
        assert_eq!(suggest("poling"), Some("polling"));
        assert_eq!(
            suggest("quoted-checkable-name"),
            Some("quoted_checkable_name")
        );
        assert_eq!(suggest("something_else"), None);
    }

    #[test]
    fn levels_have_names() {
        for level in [Level::Allow, Level::Warn, Level::Deny] {
            assert_eq!(Level::parse(level.as_str()), Some(level));
        }
        assert_eq!(Level::parse("forbid"), None);
    }
}
