//! The naming rule for checked class and id names, the function names of id families,
//! and the id-reference attributes (single-id and list-valued).
//!
//! A checked name matches `[a-z][a-z0-9_-]*`. Its constant is the name in upper case with
//! `-` replaced by `_` and `_` by a middle dot (`list-pane` -> `LIST_PANE`, `card__title` ->
//! `CARD··TITLE`). Within that character set the mapping is one-to-one. rustc takes the dot
//! (U+00B7) in an upper-case identifier, but its lint `confusable_idents` compares such
//! constants: `STEP··0` and `STEP··O` look alike.
//!
//! An id family is a name with holes (`user-(i64)-access`): segments separated by single
//! hyphens, each a literal `[a-z0-9]+` (the first starts with a letter) or a hole. Its
//! function is the segments joined by `_`, a hole written `_` (`user___access`); `ids!`,
//! the templates and `id!` all derive the name here ([`family_fn_name`]). Literal segments
//! have no `_`, so the name decodes to the shape ([`segments_of_fn`]) and distinct shapes
//! have distinct names. Everything that checks or maps names uses this module; nothing
//! else duplicates the rule.

use proc_macro2::Span;
use syn::punctuated::Pair;

use crate::ast::{HtmlName, HtmlNameFragment, HtmlNamePunct, IdFragment, IdName};

/// The id-reference attributes that take exactly one id: `#name` or an `Id` value, never
/// a free string.
pub const SINGLE_ID_REF_ATTRIBUTES: &[&str] = &[
    "for",
    "list",
    "form",
    "popovertarget",
    "commandfor",
    "aria-activedescendant",
    "aria-errormessage",
    "aria-details",
];

/// The id-reference attributes that take one or more ids, rendered space-separated:
/// one `#a`, a list in parentheses `(#a #b)`, or a list value (`IdRefList`).
pub const ID_LIST_ATTRIBUTES: &[&str] = &[
    "aria-labelledby",
    "aria-describedby",
    "aria-controls",
    "aria-owns",
    "headers",
    "itemref",
];

/// Whether `name` (the full attribute name, such as `aria-labelledby`) is an
/// id-reference attribute, single or list-valued. HTML attribute names are
/// ASCII-case-insensitive, so `For` is one too.
pub fn is_id_ref_attribute(name: &str) -> bool {
    contains(SINGLE_ID_REF_ATTRIBUTES, name) || is_id_list_attribute(name)
}

/// Whether `name` is a list-valued id-reference attribute (`aria-labelledby`, ...),
/// compared ASCII-case-insensitively.
pub fn is_id_list_attribute(name: &str) -> bool {
    contains(ID_LIST_ATTRIBUTES, name)
}

fn contains(table: &[&str], name: &str) -> bool {
    table
        .iter()
        .any(|attribute| attribute.eq_ignore_ascii_case(name))
}

/// The URL attributes.
pub const URL_ATTRIBUTES: &[&str] = &["href", "src", "action", "formaction", "xlink:href"];

/// Whether `name` is a URL attribute, compared ASCII-case-insensitively.
pub fn is_url_attribute(name: &str) -> bool {
    contains(URL_ATTRIBUTES, name)
}

/// The SVG elements that animate the attribute named by their `attributeName`.
/// `animateMotion` is not one: it has no `attributeName`.
const ANIMATION_ELEMENTS: &[&str] = &["animate", "animateTransform", "set"];

/// The attributes of [`ANIMATION_ELEMENTS`] that give the animated attribute's new value.
const ANIMATION_VALUE_ATTRIBUTES: &[&str] = &["values", "to", "from", "by"];

/// Whether `name` is an SVG element that sets the attribute named by its `attributeName`
/// (`animate`, `animateTransform`, `set`), compared ASCII-case-insensitively.
pub fn is_animation_element(name: &str) -> bool {
    contains(ANIMATION_ELEMENTS, name)
}

/// Whether `name` gives the animated value on an [animation element](is_animation_element)
/// (`values`, `to`, `from`, `by`), compared ASCII-case-insensitively.
pub fn is_animation_value_attribute(name: &str) -> bool {
    contains(ANIMATION_VALUE_ATTRIBUTES, name)
}

/// The event handler attributes.
///
/// Lowercase and sorted, as of 2026-12. Maintained by hand from the HTML Standard and the
/// specs that add handlers (SVG, Pointer Events, CSS, Fullscreen, Selection, Touch Events,
/// WebXR), plus `onmousewheel` and `onsearch`, which browsers still run. A missing name
/// only leaves that attribute unchecked.
pub const EVENT_HANDLER_ATTRIBUTES: &[&str] = &[
    "onabort",
    "onafterprint",
    "onanimationcancel",
    "onanimationend",
    "onanimationiteration",
    "onanimationstart",
    "onauxclick",
    "onbeforeinput",
    "onbeforematch",
    "onbeforeprint",
    "onbeforetoggle",
    "onbeforeunload",
    "onbeforexrselect",
    "onbegin",
    "onblur",
    "oncancel",
    "oncanplay",
    "oncanplaythrough",
    "onchange",
    "onclick",
    "onclose",
    "oncommand",
    "oncontextlost",
    "oncontextmenu",
    "oncontextrestored",
    "oncopy",
    "oncuechange",
    "oncut",
    "ondblclick",
    "ondrag",
    "ondragend",
    "ondragenter",
    "ondragleave",
    "ondragover",
    "ondragstart",
    "ondrop",
    "ondurationchange",
    "onemptied",
    "onend",
    "onended",
    "onerror",
    "onfocus",
    "onformdata",
    "onfullscreenchange",
    "onfullscreenerror",
    "ongotpointercapture",
    "onhashchange",
    "oninput",
    "oninvalid",
    "onkeydown",
    "onkeypress",
    "onkeyup",
    "onlanguagechange",
    "onload",
    "onloadeddata",
    "onloadedmetadata",
    "onloadstart",
    "onlostpointercapture",
    "onmessage",
    "onmessageerror",
    "onmousedown",
    "onmouseenter",
    "onmouseleave",
    "onmousemove",
    "onmouseout",
    "onmouseover",
    "onmouseup",
    "onmousewheel",
    "onoffline",
    "ononline",
    "onpagehide",
    "onpagereveal",
    "onpageshow",
    "onpageswap",
    "onpaste",
    "onpause",
    "onplay",
    "onplaying",
    "onpointercancel",
    "onpointerdown",
    "onpointerenter",
    "onpointerleave",
    "onpointermove",
    "onpointerout",
    "onpointerover",
    "onpointerrawupdate",
    "onpointerup",
    "onpopstate",
    "onprogress",
    "onratechange",
    "onrejectionhandled",
    "onrepeat",
    "onreset",
    "onresize",
    "onscroll",
    "onscrollend",
    "onscrollsnapchange",
    "onscrollsnapchanging",
    "onsearch",
    "onsecuritypolicyviolation",
    "onseeked",
    "onseeking",
    "onselect",
    "onselectionchange",
    "onselectstart",
    "onslotchange",
    "onstalled",
    "onstorage",
    "onsubmit",
    "onsuspend",
    "ontimeupdate",
    "ontoggle",
    "ontouchcancel",
    "ontouchend",
    "ontouchmove",
    "ontouchstart",
    "ontransitioncancel",
    "ontransitionend",
    "ontransitionrun",
    "ontransitionstart",
    "onunhandledrejection",
    "onunload",
    "onvolumechange",
    "onwaiting",
    "onwebkitanimationend",
    "onwebkitanimationiteration",
    "onwebkitanimationstart",
    "onwebkittransitionend",
    "onwheel",
];

/// Whether `name` is an event handler attribute, compared ASCII-case-insensitively.
pub fn is_event_handler_attribute(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    EVENT_HANDLER_ATTRIBUTES
        .binary_search(&lower.as_str())
        .is_ok()
}

/// The event of an event handler attribute (`onClick` -> `click`), `None` for other names.
pub fn handler_event(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    let event = lower.strip_prefix("on")?;
    EVENT_HANDLER_ATTRIBUTES
        .binary_search(&lower.as_str())
        .is_ok()
        .then(|| event.to_owned())
}

/// How the value of an unquoted attribute name is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueRule {
    /// Any text.
    Plain,
    /// [`SINGLE_ID_REF_ATTRIBUTES`].
    IdRef,
    /// [`ID_LIST_ATTRIBUTES`].
    IdList,
    /// [`EVENT_HANDLER_ATTRIBUTES`].
    EventHandler,
    /// [`URL_ATTRIBUTES`].
    Url,
    /// `srcdoc`.
    Srcdoc,
}

/// The rule for the value of the unquoted attribute name `name`.
pub fn value_rule(name: &str) -> ValueRule {
    if is_id_list_attribute(name) {
        ValueRule::IdList
    } else if contains(SINGLE_ID_REF_ATTRIBUTES, name) {
        ValueRule::IdRef
    } else if is_event_handler_attribute(name) {
        ValueRule::EventHandler
    } else if is_url_attribute(name) {
        ValueRule::Url
    } else if name.eq_ignore_ascii_case("srcdoc") {
        ValueRule::Srcdoc
    } else {
        ValueRule::Plain
    }
}

/// An element whose text the HTML parser takes as raw text: it decodes no entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawTextElement {
    /// `script`.
    Script,
    /// `style`.
    Style,
}

/// How the HTML parser reads the text at a place in a template. The default is HTML text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextContext {
    /// Directly inside this element.
    pub raw_text: Option<RawTextElement>,
    /// In foreign content (`svg`, `math`), where the parser decodes entities in `script` and
    /// `style` too.
    pub foreign: bool,
}

/// The SVG elements whose content is HTML again. MathML's (`mtext`, ...) are left out: a
/// `script` or `style` in one is escaped although the parser reads it as raw text.
const INTEGRATION_POINTS: &[&str] = &["foreignObject", "desc", "title"];

impl TextContext {
    /// The context of the body of the element `name`, compared ASCII-case-insensitively.
    pub fn inside(self, name: &str) -> TextContext {
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        TextContext {
            raw_text: if is("script") {
                Some(RawTextElement::Script)
            } else if is("style") {
                Some(RawTextElement::Style)
            } else {
                None
            },
            foreign: is("svg")
                || is("math")
                || (self.foreign && !contains(INTEGRATION_POINTS, name)),
        }
    }

    /// Whether the parser drops a line break directly after the start tag of the element
    /// `name` in this context, compared ASCII-case-insensitively.
    // https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inbody. In foreign
    // content a `pre` or `listing` start tag ends it, a `textarea` is an SVG or MathML element:
    // https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-inforeign
    pub fn drops_leading_newline(self, name: &str) -> bool {
        let is = |other: &str| name.eq_ignore_ascii_case(other);
        is("pre") || is("listing") || (is("textarea") && !self.foreign)
    }
}

/// Where the HTML tokenizer ends or rejects an attribute name, besides whitespace and
/// control characters.
const NAME_DELIMITERS: &[char] = &['"', '\'', '>', '/', '='];

/// [`invalid_attribute_name`]'s rule in words, for diagnostics. Keep in sync with
/// `NAME_DELIMITERS`.
pub const ATTRIBUTE_NAME_RULE: &str =
    "an attribute name has no whitespace, control characters, `\"`, `'`, `>`, `/` or `=`";

/// What is wrong with the quoted attribute name `name`, if anything: it is empty or breaks
/// [`ATTRIBUTE_NAME_RULE`].
pub fn invalid_attribute_name(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("it is empty".to_owned());
    }
    let bad = name
        .chars()
        .find(|c| c.is_ascii_whitespace() || c.is_control() || NAME_DELIMITERS.contains(c))?;
    Some(format!("it contains {}", describe_char(bad)))
}

fn describe_char(c: char) -> String {
    if c.is_ascii_whitespace() || c.is_control() {
        format!(
            "the {} character U+{:04X}",
            if c.is_ascii_whitespace() {
                "whitespace"
            } else {
                "control"
            },
            c as u32
        )
    } else {
        format!("`{c}`")
    }
}

/// The help line that states the rule, for diagnostics.
pub const RULE_HELP: &str = "checked names use a-z, 0-9, `-` and `_` and start with a letter \
                             (`.list-pane` -> `class::LIST_PANE`, `.card__title` -> \
                             `class::CARD··TITLE`)";

/// The help line that states the rule for ids, for diagnostics about ids.
pub const ID_RULE_HELP: &str = "ids use a-z, 0-9, `-` and `_` and start with a letter \
                                (`#page-title` -> `id::PAGE_TITLE`, `#main_nav` -> \
                                `id::MAIN·NAV`)";

/// The help line that states the rule for id families, whose parts have no `_`.
pub const FAMILY_RULE_HELP: &str = "id families use a-z, 0-9 and `-` and start with a letter \
                                    (`#book-(id)`)";

/// Whether `name` meets the rule `[a-z][a-z0-9_-]*`.
pub fn is_checkable(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

/// Whether `name` is a checkable name that can be written without quotes: `col-2__element`
/// does not lex, and a written name does not end with `-`.
pub fn is_bare(name: &str) -> bool {
    is_checkable(name) && lexes(name) && !name.ends_with('-')
}

/// Whether rustc lexes every part of the checkable name `name`.
fn lexes(name: &str) -> bool {
    name.split('-').all(lexes_in_a_name)
}

/// The error on a [`NameKind::Unlexable`] name; `word` is `class` or `id`.
pub fn unlexable_message(word: &str, name: &str) -> String {
    format!(
        "{word} name `{name}` does not compile unquoted: Rust reads its part that starts with a \
         digit as a malformed number"
    )
}

/// Whether rustc lexes `fragment`, a piece of a bare name without `-` and `.`, as one word or
/// integer. `2e` and `0x` are malformed numbers, which `proc-macro2`'s own lexer accepts.
pub(crate) fn lexes_in_a_name(fragment: &str) -> bool {
    if !fragment.starts_with(|c: char| c.is_ascii_digit()) {
        return true;
    }
    let (digits, radix) = match fragment.get(..2) {
        Some("0x") => (&fragment[2..], 16),
        Some("0o") => (&fragment[2..], 8),
        Some("0b") => (&fragment[2..], 2),
        _ => (fragment, 10),
    };
    let is_digit = |c: char| c.is_digit(radix.max(10)) || c == '_';
    let suffix = digits.trim_start_matches(is_digit);
    let digits = &digits[..digits.len() - suffix.len()];
    digits.contains(|c| c != '_')
        && digits.chars().all(|c| c == '_' || c.is_digit(radix))
        && (suffix.is_empty()
            || suffix.starts_with(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E'))
}

/// What a `_` of a name is in its constant.
const MIDDLE_DOT: &str = "\u{b7}";

/// The constant name for a checked name (`list-pane` -> `LIST_PANE`, `card__title` ->
/// `CARD··TITLE`), or `None` when the name does not meet the rule.
pub fn const_name(name: &str) -> Option<String> {
    is_checkable(name).then(|| {
        name.to_ascii_uppercase()
            .replace('_', MIDDLE_DOT)
            .replace('-', "_")
    })
}

/// The name a constant stands for (`LIST_PANE` -> `list-pane`), or `None` when the
/// constant is not the image of a checked name.
pub fn name_of_const(constant: &str) -> Option<String> {
    let name = constant
        .to_ascii_lowercase()
        .replace('_', "-")
        .replace(MIDDLE_DOT, "_");
    (const_name(&name).as_deref() == Some(constant)).then_some(name)
}

/// How a class or id name written in a template is treated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameKind {
    /// Only bare fragments and `-`, meeting the rule: checked against a constant. Holds
    /// the name.
    Checked(String),
    /// A single quoted fragment (`."md:flex"`): unchecked.
    Quoted,
    /// Bare fragments that meet the rule but that rustc does not lex (`col-2__element`).
    /// Holds the name.
    Unlexable(String),
    /// Bare fragments that break the rule (upper case, a leading digit, `-` or `_`).
    /// Holds the name.
    Uncheckable(String),
    /// Bare and quoted fragments mixed, or a `:`. Holds the name.
    Mixed(String),
}

/// Classifies a class or id name.
pub fn classify(name: &HtmlName) -> NameKind {
    let text = name.to_string();
    let mut quoted = 0;
    let mut bare = 0;
    for fragment in &name.name {
        match fragment {
            HtmlNameFragment::LitStr(_) => quoted += 1,
            HtmlNameFragment::Ident(_) | HtmlNameFragment::LitInt(_) => bare += 1,
            HtmlNameFragment::Empty => {}
        }
    }
    let colon = name
        .name
        .pairs()
        .any(|pair| matches!(pair.punct(), Some(HtmlNamePunct::Colon(_))));

    if quoted == 1 && bare == 0 && name.name.len() == 1 {
        NameKind::Quoted
    } else if quoted > 0 || colon {
        NameKind::Mixed(text)
    } else if is_checkable(&text) {
        if lexes(&text) {
            NameKind::Checked(text)
        } else {
            NameKind::Unlexable(text)
        }
    } else {
        NameKind::Uncheckable(text)
    }
}

/// The quoted (unchecked) form of a name after `prefix` (`.`, `#` or `for=#`), for help
/// texts: `."md:flex"`, `# "Foo"`.
///
/// After `#` it keeps a space, because Rust 2024 reserves `#"` (guarded string literals)
/// and would not lex `#"Foo"`.
pub fn quoted(prefix: &str, name: &str) -> String {
    let space = if prefix.ends_with('#') { " " } else { "" };
    format!("{prefix}{space}{name:?}")
}

/// Whether a name has a quoted fragment (a quoted attribute name such as `"for"` is not
/// compared with the id-reference attributes).
pub fn has_quoted_fragment(name: &HtmlName) -> bool {
    name.name
        .iter()
        .any(|fragment| matches!(fragment, HtmlNameFragment::LitStr(_)))
}

/// Whether a named attribute's name is unchecked: a quoted fragment and no [`quoted_tag`].
///
/// A quoted tag (`data-bind:tags__prop."selected-tags"`) leaves only that tag unchecked;
/// other quoted parts next to it are errors of the table check.
pub fn is_unchecked_attribute(name: &HtmlName) -> bool {
    has_quoted_fragment(name) && quoted_tag(name).is_none()
}

/// The first quoted fragment of a named attribute's name that follows a `.`.
pub fn quoted_tag(name: &HtmlName) -> Option<&syn::LitStr> {
    let mut after_dot = false;
    name.name.pairs().find_map(|pair| {
        let tag = match pair.value() {
            HtmlNameFragment::LitStr(lit) if after_dot => Some(&lit.token),
            _ => None,
        };
        after_dot = matches!(pair.punct(), Some(HtmlNamePunct::Dot(_)));
        tag
    })
}

/// The most holes an id family has.
pub const MAX_HOLES: usize = 4;

/// One segment of an id family's shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Text of `[a-z0-9]+`; the first segment of a shape starts with a letter.
    Literal(String),
    /// A hole.
    Hole,
}

/// Whether `text` is a literal segment of a family shape: `[a-z0-9]+`, and for the first
/// segment (`first`) starting with a letter.
pub fn is_segment(text: &str, first: bool) -> bool {
    let mut bytes = text.bytes();
    let Some(head) = bytes.next() else {
        return false;
    };
    let head_ok = head.is_ascii_lowercase() || (!first && head.is_ascii_digit());
    head_ok && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// The number of holes in a shape.
pub fn hole_count(segments: &[Segment]) -> usize {
    segments
        .iter()
        .filter(|segment| matches!(segment, Segment::Hole))
        .count()
}

/// The function of a family (`user-(i64)-access` -> `user___access`).
///
/// The segments are joined by `_`, a hole written `_`. The names are distinct for
/// distinct shapes (literal segments have no `_`), and contain `_` (a family has a hole),
/// so they are no keyword.
pub fn family_fn_name(segments: &[Segment]) -> String {
    let parts: Vec<&str> = segments
        .iter()
        .map(|segment| match segment {
            Segment::Literal(text) => text.as_str(),
            Segment::Hole => "_",
        })
        .collect();
    parts.join("_")
}

/// The shape of a family function name (`user___access` -> `user-(..)-access`), or `None`
/// when the name is not the image of a shape with a hole.
pub fn segments_of_fn(name: &str) -> Option<Vec<Segment>> {
    let bytes = name.as_bytes();
    let mut segments = Vec::new();
    let mut i = 0;
    loop {
        let start = i;
        while i < bytes.len() && bytes[i] != b'_' {
            i += 1;
        }
        let text = &name[start..i];
        if !is_segment(text, segments.is_empty()) {
            return None;
        }
        segments.push(Segment::Literal(text.to_owned()));
        let run_start = i;
        while i < bytes.len() && bytes[i] == b'_' {
            i += 1;
        }
        let run = i - run_start;
        if i == bytes.len() {
            // A trailing run is a joiner and a hole, per hole.
            if !run.is_multiple_of(2) {
                return None;
            }
            segments.extend((0..run / 2).map(|_| Segment::Hole));
            return (hole_count(&segments) > 0).then_some(segments);
        }
        // Between literals: one joiner, then a joiner and a hole per hole.
        if run.is_multiple_of(2) {
            return None;
        }
        segments.extend((0..run / 2).map(|_| Segment::Hole));
    }
}

/// The literal text around the holes of a shape, one more than the holes, as the id is
/// rendered: `user-(i64)-access` -> `["user-", "-access"]`, `task-(i64)` -> `["task-",
/// ""]`.
pub fn family_pieces(segments: &[Segment]) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            text.push('-');
        }
        match segment {
            Segment::Literal(literal) => text.push_str(literal),
            Segment::Hole => pieces.push(std::mem::take(&mut text)),
        }
    }
    pieces.push(text);
    pieces
}

/// The shape as written, `holes` holding the text of each hole: `user-(i64)-access`.
pub fn family_shape(segments: &[Segment], holes: &[String]) -> String {
    let mut text = String::new();
    let mut hole = holes.iter();
    for (index, segment) in segments.iter().enumerate() {
        if index > 0 {
            text.push('-');
        }
        match segment {
            Segment::Literal(literal) => text.push_str(literal),
            Segment::Hole => {
                text.push('(');
                text.push_str(hole.next().map_or("..", String::as_str));
                text.push(')');
            }
        }
    }
    text
}

/// Why an id name with holes is not a family shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FamilyProblem {
    /// A hole `()` without a value.
    EmptyHole,
    /// A quoted part (`# "task"-(1)`).
    Quoted,
    /// A part outside `[a-z0-9]+`, or a `:`. Holds the name as written.
    Unchecked(String),
    /// Nothing between two `-`, or before the first one (`a--(x)`, `-(x)`).
    EmptyPart,
}

/// The shape of an id name written in a template (`#user-(id)-access`).
///
/// The check reports the problems; code generation skips a name with one.
///
/// # Errors
///
/// Why the name is not a family shape: an empty hole, a quoted part, a `:` or a part
/// outside the naming rule, or an empty part.
pub fn family_segments(name: &IdName) -> Result<Vec<Segment>, FamilyProblem> {
    if name.holes().any(|hole| hole.expr.is_none()) {
        return Err(FamilyProblem::EmptyHole);
    }
    let quoted = name
        .name
        .iter()
        .any(|fragment| matches!(fragment, IdFragment::Name(HtmlNameFragment::LitStr(_))));
    if quoted {
        return Err(FamilyProblem::Quoted);
    }
    let colon = name
        .name
        .pairs()
        .any(|pair| matches!(pair.punct(), Some(HtmlNamePunct::Colon(_))));
    if colon {
        return Err(FamilyProblem::Unchecked(name.to_string()));
    }
    let mut segments = Vec::new();
    for fragment in &name.name {
        match fragment {
            IdFragment::Hole(_) => segments.push(Segment::Hole),
            IdFragment::Name(HtmlNameFragment::Empty) => return Err(FamilyProblem::EmptyPart),
            IdFragment::Name(fragment) => {
                let text = fragment.to_string();
                if !is_segment(&text, segments.is_empty()) {
                    return Err(FamilyProblem::Unchecked(name.to_string()));
                }
                segments.push(Segment::Literal(text));
            }
        }
    }
    Ok(segments)
}

/// The span of the first token of an id name.
pub fn first_span_of_id(name: &IdName) -> Span {
    let Some(pair) = name.name.pairs().next() else {
        return Span::call_site();
    };
    match pair.value() {
        IdFragment::Name(HtmlNameFragment::Ident(ident)) => ident.token.span(),
        IdFragment::Name(HtmlNameFragment::LitInt(lit)) => lit.token.span(),
        IdFragment::Name(HtmlNameFragment::LitStr(lit)) => lit.token.span(),
        IdFragment::Name(HtmlNameFragment::Empty) => match pair.punct() {
            Some(HtmlNamePunct::Colon(colon)) => colon.token.spans[0],
            Some(HtmlNamePunct::Hyphen(hyphen)) => hyphen.token.spans[0],
            Some(HtmlNamePunct::Dot(dot)) => dot.token.spans[0],
            None => Span::call_site(),
        },
        IdFragment::Hole(hole) => hole.paren.token.span.open(),
    }
}

/// The span of the first token of a name (stable proc macros cannot join spans, so
/// generated references to a name's constant carry this span).
pub fn first_span(name: &HtmlName) -> Span {
    let Some(pair) = name.name.pairs().next() else {
        return Span::call_site();
    };
    let punct_span = |pair: Pair<&HtmlNameFragment, &HtmlNamePunct>| match pair.punct() {
        Some(HtmlNamePunct::Colon(colon)) => colon.token.spans[0],
        Some(HtmlNamePunct::Hyphen(hyphen)) => hyphen.token.spans[0],
        Some(HtmlNamePunct::Dot(dot)) => dot.token.spans[0],
        None => Span::call_site(),
    };
    match pair.value() {
        HtmlNameFragment::Ident(ident) => ident.token.span(),
        HtmlNameFragment::LitInt(lit) => lit.token.span(),
        HtmlNameFragment::LitStr(lit) => lit.token.span(),
        HtmlNameFragment::Empty => punct_span(pair),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_context() {
        let inside = |names: &[&str]| {
            let context = names
                .iter()
                .fold(TextContext::default(), |context, name| context.inside(name));
            (context.raw_text, context.foreign)
        };
        let (script, style) = (Some(RawTextElement::Script), Some(RawTextElement::Style));
        assert_eq!(inside(&["script"]), (script, false));
        assert_eq!(inside(&["div", "STYLE"]), (style, false));
        assert_eq!(inside(&["textarea"]), (None, false));
        assert_eq!(inside(&["script", "p"]), (None, false));
        assert_eq!(inside(&["script", "p", "style"]), (style, false));
        assert_eq!(inside(&["Svg", "g", "style"]), (style, true));
        assert_eq!(inside(&["math", "script"]), (script, true));
        assert_eq!(inside(&["svg", "foreignObject", "style"]), (style, false));
        assert_eq!(
            inside(&["svg", "foreignobject", "svg", "style"]),
            (style, true)
        );
    }

    #[test]
    fn leading_newline() {
        let html = TextContext::default();
        let svg = html.inside("svg");
        for name in ["textarea", "TextArea", "pre", "PRE", "listing"] {
            assert!(html.drops_leading_newline(name), "{name}");
            assert!(
                svg.inside("foreignObject").drops_leading_newline(name),
                "{name}"
            );
        }
        for name in ["div", "title", "r#pre", "pre-x", "xmp", "plaintext"] {
            assert!(!html.drops_leading_newline(name), "{name}");
        }
        assert!(!svg.drops_leading_newline("textarea"));
        assert!(!html.inside("math").drops_leading_newline("textarea"));
        assert!(svg.drops_leading_newline("pre"));
        assert!(svg.drops_leading_newline("listing"));
    }

    #[test]
    fn event_handler_table_is_sorted_and_lowercase() {
        assert!(
            EVENT_HANDLER_ATTRIBUTES
                .windows(2)
                .all(|pair| pair[0] < pair[1])
        );
        assert!(EVENT_HANDLER_ATTRIBUTES.iter().all(|name| {
            name.starts_with("on") && name.bytes().all(|byte| byte.is_ascii_lowercase())
        }));
    }

    #[test]
    fn value_rule_by_name() {
        assert_eq!(value_rule("onclick"), ValueRule::EventHandler);
        assert_eq!(value_rule("OnClick"), ValueRule::EventHandler);
        assert_eq!(value_rule("onbegin"), ValueRule::EventHandler);
        assert_eq!(value_rule("only"), ValueRule::Plain);
        assert_eq!(value_rule("onboarding-step"), ValueRule::Plain);
        assert_eq!(value_rule("for"), ValueRule::IdRef);
        assert_eq!(value_rule("Aria-LabelledBy"), ValueRule::IdList);
        assert_eq!(value_rule("title"), ValueRule::Plain);
        for url in [
            "href",
            "SRC",
            "Action",
            "formaction",
            "xlink:href",
            "XLINK:HREF",
        ] {
            assert_eq!(value_rule(url), ValueRule::Url, "{url}");
        }
        assert_eq!(value_rule("srcdoc"), ValueRule::Srcdoc);
        assert_eq!(value_rule("SrcDoc"), ValueRule::Srcdoc);
        for plain in ["poster", "srcset", "cite", "data", "ping"] {
            assert_eq!(value_rule(plain), ValueRule::Plain, "{plain}");
        }
    }

    #[test]
    fn attribute_names_are_validated() {
        for valid in ["data-theme", "data-on:click", "x", "@click", "[a]", "a.b"] {
            assert_eq!(invalid_attribute_name(valid), None, "{valid}");
        }
        for invalid in [
            "", "a b", "a=b", "a\"b", "a'b", "a/b", "a>b", "a\tb", "a\nb", "a\u{1}b",
        ] {
            assert!(invalid_attribute_name(invalid).is_some(), "{invalid:?}");
        }
    }

    #[test]
    fn fragments_that_rustc_lexes() {
        for fragment in [
            "", "list", "2", "2x", "300ms", "007", "1_0", "0a", "0x1f", "0b1", "0o17u8",
        ] {
            assert!(lexes_in_a_name(fragment), "{fragment}");
        }
        for fragment in [
            "2e", "2e3", "1E", "0x", "0b2", "0o8", "0b1e3", "2__event", "2_é",
        ] {
            assert!(!lexes_in_a_name(fragment), "{fragment}");
        }
    }

    #[test]
    fn const_name_follows_the_rule() {
        assert_eq!(const_name("list-pane").as_deref(), Some("LIST_PANE"));
        assert_eq!(const_name("h2").as_deref(), Some("H2"));
        assert_eq!(const_name("a--b").as_deref(), Some("A__B"));
        assert_eq!(const_name("x").as_deref(), Some("X"));
        assert_eq!(const_name("trailing-").as_deref(), Some("TRAILING_"));
        assert_eq!(const_name("card-title").as_deref(), Some("CARD_TITLE"));
        assert_eq!(const_name("card--title").as_deref(), Some("CARD__TITLE"));
        assert_eq!(const_name("card_title").as_deref(), Some("CARD·TITLE"));
        assert_eq!(const_name("card__title").as_deref(), Some("CARD··TITLE"));
        assert_eq!(
            const_name("card__title--active").as_deref(),
            Some("CARD··TITLE__ACTIVE")
        );
        assert_eq!(const_name("col_2").as_deref(), Some("COL·2"));
        assert_eq!(const_name("a-_").as_deref(), Some("A_·"));
    }

    #[test]
    fn const_name_rejects_names_outside_the_rule() {
        for name in [
            "", "Foo", "fooBar", "Foo_bar", "_x", "md:flex", "2col", "-x", "a b", "a·b", "é",
            "r#type",
        ] {
            assert_eq!(const_name(name), None, "{name:?}");
        }
    }

    #[test]
    fn name_of_const_inverts_const_name() {
        assert_eq!(name_of_const("LIST_PANE").as_deref(), Some("list-pane"));
        assert_eq!(name_of_const("H2").as_deref(), Some("h2"));
        assert_eq!(name_of_const("A__B").as_deref(), Some("a--b"));
        assert_eq!(name_of_const("CARD··TITLE").as_deref(), Some("card__title"));
        assert_eq!(name_of_const("card··title"), None);
        assert_eq!(name_of_const("·X"), None);
        assert_eq!(name_of_const("List_Pane"), None);
        assert_eq!(name_of_const("_X"), None);
        assert_eq!(name_of_const("2X"), None);
        assert_eq!(name_of_const(""), None);
    }

    #[test]
    fn constants_are_unique() {
        let mut names = vec!["a".to_owned()];
        let mut constants = std::collections::HashSet::new();
        for _ in 0..6 {
            for name in &names {
                let constant = const_name(name).unwrap_or_else(|| panic!("{name}"));
                assert_eq!(name_of_const(&constant).as_ref(), Some(name));
                assert!(constants.insert(constant), "{name}");
            }
            names = names
                .iter()
                .flat_map(|name| ["a", "2", "-", "_"].map(|end| format!("{name}{end}")))
                .collect();
        }
    }

    #[test]
    fn names_that_need_quotes() {
        for name in ["card__title", "col-2__title", "col_2e", "m-2", "a-_"] {
            assert!(is_bare(name), "{name}");
        }
        for name in ["col-2__element", "m-2e", "card-", "card__-", "Foo"] {
            assert!(!is_bare(name), "{name}");
        }
    }

    fn shape(text: &str) -> Vec<Segment> {
        text.split('-')
            .map(|part| {
                if part == "_" {
                    Segment::Hole
                } else {
                    Segment::Literal(part.to_owned())
                }
            })
            .collect()
    }

    #[test]
    fn family_function_names() {
        for (text, function) in [
            ("task-_", "task__"),
            ("row-link-_", "row_link__"),
            ("user-_-access", "user___access"),
            ("row-_-_", "row____"),
            ("a-_-_-_-_", "a________"),
            ("type-_", "type__"),
            ("a-2-_", "a_2__"),
        ] {
            let segments = shape(text);
            assert_eq!(family_fn_name(&segments), function, "{text}");
            assert_eq!(segments_of_fn(function), Some(segments), "{function}");
        }
    }

    #[test]
    fn family_function_names_are_unique() {
        // Every shape of up to five segments over a literal, a digit-led literal and a
        // hole, whose first segment is a literal and which has a hole.
        let atoms = ["a", "b2", "_"];
        let mut seen: Vec<(String, String)> = Vec::new();
        for length in 1..=5 {
            let mut indexes = vec![0usize; length];
            loop {
                let parts: Vec<&str> = indexes.iter().map(|&index| atoms[index]).collect();
                let text = parts.join("-");
                let segments = shape(&text);
                if matches!(segments[0], Segment::Literal(_)) && hole_count(&segments) > 0 {
                    let function = family_fn_name(&segments);
                    assert_eq!(segments_of_fn(&function), Some(segments), "{text}");
                    if let Some((other, _)) = seen.iter().find(|(_, seen)| *seen == function) {
                        panic!("{text} and {other} are both {function}");
                    }
                    seen.push((text, function));
                }
                let mut position = 0;
                while position < length {
                    indexes[position] += 1;
                    if indexes[position] < atoms.len() {
                        break;
                    }
                    indexes[position] = 0;
                    position += 1;
                }
                if position == length {
                    break;
                }
            }
        }
        assert!(seen.len() > 100);
    }

    #[test]
    fn segments_of_fn_rejects_non_families() {
        for name in [
            "task", "task_", "task___", "_task", "Task__", "a_b", "a__b_", "9a__", "",
        ] {
            assert_eq!(segments_of_fn(name), None, "{name:?}");
        }
    }

    #[test]
    fn family_pieces_and_shape() {
        let segments = shape("user-_-access");
        assert_eq!(family_pieces(&segments), ["user-", "-access"]);
        assert_eq!(family_pieces(&shape("task-_")), ["task-", ""]);
        assert_eq!(family_pieces(&shape("a-_-_")), ["a-", "-", ""]);
        assert_eq!(
            family_shape(&segments, &["i64".to_owned()]),
            "user-(i64)-access"
        );
        assert_eq!(family_shape(&segments, &[]), "user-(..)-access");
    }

    /// Every short name: [`is_bare`] is whether the parser reads it back as a checked name.
    #[test]
    fn bare_names_are_those_that_parse() {
        let mut names = vec![String::new()];
        let mut start = 0;
        for _ in 0..5 {
            let end = names.len();
            for index in start..end {
                for next in ["a", "e", "x", "0", "2", "-", "_"] {
                    names.push(format!("{}{next}", names[index]));
                }
            }
            start = end;
        }
        names.extend(["fn", "self", "async", "r", "br", "type-of"].map(str::to_owned));
        for name in names.iter().filter(|name| is_checkable(name)) {
            // `proc-macro2` lexes some malformed numbers that rustc does not.
            let lexes = name.split('-').all(lexes_in_a_name);
            for source in [
                format!("p.{name} {{}}"),
                format!("p #{name} {{}}"),
                format!("p for=#{name} {{}}"),
            ] {
                let parsed = crate::parse_str(&source);
                let parses = parsed.is_ok_and(|parsed| {
                    parsed.diagnostics.is_empty()
                        && crate::check::check(&parsed.template, &Default::default()).is_empty()
                });
                assert_eq!(is_bare(name), lexes && parses, "{source}");
            }
        }
    }

    #[test]
    fn id_ref_attributes() {
        assert!(is_id_ref_attribute("for"));
        assert!(is_id_ref_attribute("aria-labelledby"));
        assert!(is_id_ref_attribute("popovertarget"));
        assert!(is_id_ref_attribute("commandfor"));
        assert!(is_id_ref_attribute("itemref"));
        assert!(is_id_ref_attribute("For"));
        assert!(is_id_ref_attribute("ARIA-CONTROLS"));
        assert!(!is_id_ref_attribute("title"));
        assert!(!is_id_ref_attribute("id"));
        assert_eq!(SINGLE_ID_REF_ATTRIBUTES.len(), 8);
        assert_eq!(ID_LIST_ATTRIBUTES.len(), 6);
        for name in SINGLE_ID_REF_ATTRIBUTES.iter().chain(ID_LIST_ATTRIBUTES) {
            assert!(is_id_ref_attribute(name), "{name}");
        }
    }

    #[test]
    fn id_list_attributes() {
        for name in ID_LIST_ATTRIBUTES {
            assert!(is_id_list_attribute(name), "{name}");
        }
        for name in SINGLE_ID_REF_ATTRIBUTES {
            assert!(!is_id_list_attribute(name), "{name}");
        }
        assert!(is_id_list_attribute("Aria-LabelledBy"));
        assert!(is_id_list_attribute("HEADERS"));
        assert!(!is_id_list_attribute("title"));
    }
}
