//! The rules for attributes of an [`AttributeTable`] (Datastar), switched on by
//! [`CheckOptions`](super::CheckOptions).
//!
//! An attribute belongs to the table when its name starts with a bare fragment equal to
//! the prefix's word (`data`, compared case-insensitively) followed by `-`. A name that
//! is entirely quoted (`"data-theme"`) is the unchecked escape hatch. Checked, in order:
//!
//! 1. An event key that, joined with `-`, names another attribute (`data-on:interval` for
//!    `data-on-interval`).
//! 2. Quoted parts (`data-on:"click"`): Datastar names are written unquoted, except the tag
//!    of a property-name modifier (`__prop."selected-tags"`), which skips the list of allowed
//!    properties.
//! 3. Upper case anywhere: the browser lowercases attribute names.
//! 4. The attribute is in the table (with a did-you-mean for typos and for `-` written
//!    where a `:` belongs, `data-on-click`).
//! 5. Key rules, modifiers (known, not repeated, their tags, `__case` needs a key) and
//!    value rules (presence and form: a value is a splice `(expr)` or `[option]`; string
//!    literals only where the table allows them).
//!
//! `data-nonce` is checked per element: it belongs on `html` only.

use std::ops::Range;

use proc_macro2::Span;
use syn::{Lit, punctuated::Pair};

use super::{CheckOptions, Checker, on, on_range};
use crate::{
    ast::{
        Attribute, AttributeType, Element, HtmlLit, HtmlName, HtmlNameFragment, HtmlNamePunct,
        Markup, NoElement,
    },
    datastar::{
        AttributeSpec, AttributeTable, KeyCase, KeyKind, KeyRule, Lookup, ModifierParts,
        ModifierRole, ModifierSpec, NameParts, Part, PropertyNames, TagRule, ValueKind, ValueRule,
        did_you_mean, find, has_unsafe_key, is_time, lookup, property_name, sets_attribute,
        split_name, unsafe_key,
    },
    diagnostic::Diagnostic,
    names::has_quoted_fragment,
};

/// The name of a table attribute as text, with the span of each piece (fragment or
/// punctuation) and its byte range in the text.
struct NameText {
    text: String,
    pieces: Vec<(Range<usize>, Span)>,
    quoted: Vec<Range<usize>>,
}

impl NameText {
    fn new(name: &HtmlName) -> Self {
        let mut text = String::new();
        let mut pieces = Vec::new();
        let mut quoted = Vec::new();
        let mut push = |text: &mut String, piece: String, span: Span| {
            let start = text.len();
            text.push_str(&piece);
            pieces.push((start..text.len(), span));
        };
        for pair in name.name.pairs() {
            let (fragment, punct) = match pair {
                Pair::Punctuated(fragment, punct) => (fragment, Some(punct)),
                Pair::End(fragment) => (fragment, None),
            };
            match fragment {
                HtmlNameFragment::Ident(ident) => {
                    push(&mut text, ident.token.to_string(), ident.token.span());
                }
                HtmlNameFragment::LitInt(lit) => {
                    push(&mut text, lit.token.to_string(), lit.token.span());
                }
                HtmlNameFragment::LitStr(lit) => {
                    let start = text.len();
                    push(&mut text, lit.token.value(), lit.token.span());
                    quoted.push(start..text.len());
                }
                HtmlNameFragment::Empty => {}
            }
            match punct {
                Some(HtmlNamePunct::Colon(colon)) => {
                    push(&mut text, ":".to_owned(), colon.token.spans[0]);
                }
                Some(HtmlNamePunct::Hyphen(hyphen)) => {
                    push(&mut text, "-".to_owned(), hyphen.token.spans[0]);
                }
                Some(HtmlNamePunct::Dot(dot)) => {
                    push(&mut text, ".".to_owned(), dot.token.spans[0]);
                }
                None => {}
            }
        }
        Self {
            text,
            pieces,
            quoted,
        }
    }

    /// A name as a help writes it: a quoted tag in quotes.
    fn from_written(written: &str) -> Self {
        let mut text = String::new();
        let mut quoted = Vec::new();
        for (index, piece) in written.split('"').enumerate() {
            let start = text.len();
            text.push_str(piece);
            if index % 2 == 1 {
                quoted.push(start..text.len());
            }
        }
        Self {
            pieces: vec![(0..text.len(), Span::call_site())],
            text,
            quoted,
        }
    }

    fn written(&self) -> String {
        self.written_part(0..self.text.len())
    }

    /// A part of the name as written. `range` does not cut a quoted fragment.
    fn written_part(&self, range: Range<usize>) -> String {
        let mut written = String::new();
        let mut end = range.start;
        for quoted in &self.quoted {
            if range.start <= quoted.start && quoted.end <= range.end {
                written.push_str(&self.text[end..quoted.start]);
                written.push_str(&quoted_text(&self.text[quoted.clone()]));
                end = quoted.end;
            }
        }
        written.push_str(&self.text[end..range.end]);
        written
    }

    fn is_quoted(&self, part: &Part) -> bool {
        self.quoted.contains(&part.range)
    }

    /// Whether a quoted fragment is anything but the tag of a property-name modifier. A tag
    /// of an unknown attribute or modifier does not count: the unknown name is the error.
    fn has_stray_quotes(&self, table: &AttributeTable) -> bool {
        let lower = self.text.to_ascii_lowercase();
        let Some(parts) = split_name(table, &lower) else {
            return !self.quoted.is_empty();
        };
        let spec = find(table, parts.plugin.text);
        self.quoted.iter().any(|quoted| {
            !parts.modifiers.iter().any(|modifier| {
                modifier.tags.iter().any(|tag| tag.range == *quoted)
                    && spec
                        .and_then(|spec| spec.modifier(modifier.name.text))
                        .is_none_or(|spec| matches!(spec.role, ModifierRole::PropertyName(_)))
            })
        })
    }

    /// The first and last span of the pieces overlapping `bytes`.
    fn spans(&self, bytes: &Range<usize>) -> Option<(Span, Span)> {
        let mut overlapping = self.pieces.iter().filter(|(piece, _)| {
            piece.start < bytes.end.max(bytes.start + 1) && bytes.start < piece.end
        });
        // An empty part (`.""`) overlaps nothing.
        let first = overlapping.next().or_else(|| self.pieces.last())?;
        let last = overlapping.next_back().unwrap_or(first);
        Some((first.1, last.1))
    }
}

/// Whether `name` belongs to the table: it starts with the table's word as a bare
/// fragment followed by `-` (`data-`, any case), or it is partly quoted with a first
/// quoted fragment that is the word or starts with the prefix (`"data"-on:click`,
/// `"data-on":click`; reported as quoted parts). Only a name that is one quoted literal
/// (`"data-theme"`) is the escape hatch.
pub(super) fn belongs_to(table: &AttributeTable, name: &HtmlName) -> bool {
    let word = table.prefix.trim_end_matches('-');
    let mut pairs = name.name.pairs();
    let Some(first) = pairs.next() else {
        return false;
    };
    match first.value() {
        HtmlNameFragment::Ident(ident) => {
            ident.token.to_string().eq_ignore_ascii_case(word)
                && matches!(first.punct(), Some(HtmlNamePunct::Hyphen(_)))
        }
        HtmlNameFragment::LitStr(lit) => {
            let value = lit.token.value().to_ascii_lowercase();
            first.punct().is_some() && (value == word || value.starts_with(table.prefix))
        }
        _ => false,
    }
}

/// What the attribute is called in messages: `data-on`.
fn display_name(table: &AttributeTable, spec: &AttributeSpec) -> String {
    format!("{}{}", table.prefix, spec.name)
}

const CLASS_HINT: &str = "classes come before attributes, so a `.` after a modifier is one of \
                          its tags; write a class before the attribute";

/// `name=(expr)` with the placeholder of the attribute's kind.
fn with_value(name: &str, spec: &AttributeSpec, keyed: bool) -> String {
    match spec.kind_for(keyed) {
        Some(kind) => format!("{name}={}", kind.placeholder()),
        None => name.to_owned(),
    }
}

/// A list for help texts: `a, b, c`.
fn listing<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    items.into_iter().collect::<Vec<_>>().join(", ")
}

impl Checker {
    /// Checks a named attribute that [`belongs_to`] the table.
    pub(super) fn table_attribute(
        &mut self,
        table: &AttributeTable,
        attr: &Attribute,
        name: &HtmlName,
        attr_type: &AttributeType,
    ) {
        let name_text = NameText::new(name);
        let text = name_text.text.as_str();
        let whole = 0..text.len();

        // Before the quotes, the upper case and `::`: their helps would lead to this error.
        let lower = text.to_ascii_lowercase();
        if let Some(Lookup {
            parts,
            spec: Some(spec),
        }) = lookup(table, &lower)
            && let Some(plugin) = dash_plugin(table, spec, &parts)
        {
            self.table_dash_plugin(table, spec, plugin, &name_text, &parts);
            return;
        }

        if name_text.has_stray_quotes(table) {
            self.table_quoted(table, &name_text);
            return;
        }

        if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
            self.table_uppercase(table, &name_text);
            return;
        }

        let Some(parts) = split_name(table, text) else {
            return;
        };
        let Some(spec) = find(table, parts.plugin.text) else {
            self.table_unknown(table, &name_text, &parts);
            return;
        };
        let attribute = display_name(table, spec);
        let keyed = parts.key.is_some();

        // `data-signals:__ifmissing`: Datastar ignores the whole attribute.
        if let Some(colon) = parts.empty_key {
            let without = format!("{}{}", &text[..colon], &text[colon + 1..]);
            let help = if is_valid_name(table, &without) {
                format!("write a key or drop the `:`: `{without}`")
            } else {
                "write a key or drop the `:`".to_owned()
            };
            let diagnostic = self
                .name_diagnostic(&name_text, &(colon..colon + 1), "empty key after `:`")
                .map(|diagnostic| diagnostic.help(help));
            self.push(diagnostic);
            return;
        }

        // `data-on::click`: the key starts with `:`.
        if let Some(key) = &parts.key
            && key.text.starts_with(':')
        {
            let colons = key.text.len() - key.text.trim_start_matches(':').len();
            let fixed = format!(
                "{}{}",
                &text[..key.range.start],
                &text[key.range.start + colons..]
            );
            let help = if is_valid_name(table, &fixed) {
                format!("write one `:`: `{fixed}`")
            } else {
                "write one `:` before the key".to_owned()
            };
            let diagnostic = self
                .name_diagnostic(
                    &name_text,
                    &(key.range.start..key.range.start + colons),
                    "a key cannot start with `:`",
                )
                .map(|diagnostic| diagnostic.help(help));
            self.push(diagnostic);
            return;
        }

        // A `.` in a key: a signal path where the key names a signal, else an error (a
        // class written after the attribute continues the key; classes come first).
        if let Some(dot) = dotted_key(spec, &parts) {
            let key = parts.key.as_ref().map_or("", |key| key.text);
            let fixed = format!(
                "{}{}",
                &text[..dot],
                parts
                    .modifiers
                    .first()
                    .map_or("", |m| &text[m.range.start..])
            );
            let mut diagnostic = match self.name_diagnostic(
                &name_text,
                &(dot..parts.key.as_ref().map_or(dot, |key| key.range.end)),
                format!("`{attribute}` keys cannot contain `.`: `{key}`"),
            ) {
                Some(diagnostic) => diagnostic,
                None => return,
            };
            if is_valid_name(table, &fixed) {
                diagnostic = diagnostic.help(format!("write `{fixed}`"));
            }
            diagnostic = diagnostic.help(
                "classes come before attributes, so a `.` after a key continues the key; \
                 write a class before the attribute",
            );
            self.diagnostics.push(diagnostic);
        }

        match (spec.key, &parts.key) {
            (KeyRule::Required, None) => {
                let example = format!("{attribute}:{}", spec.key_example);
                let diagnostic = self
                    .name_diagnostic(
                        &name_text,
                        &whole,
                        format!("`{attribute}` needs a key: `{example}`"),
                    )
                    .map(|diagnostic| {
                        diagnostic.help(format!(
                            "write the key after a colon: `{}`",
                            with_value(&example, spec, true)
                        ))
                    });
                self.push(diagnostic);
            }
            (KeyRule::Denied, Some(key)) => {
                let colon = key.range.start - 1..key.range.end;
                let diagnostic = self
                    .name_diagnostic(&name_text, &colon, format!("`{attribute}` takes no key"))
                    .map(|diagnostic| {
                        diagnostic.help(format!("write `{}`", with_value(&attribute, spec, false)))
                    });
                self.push(diagnostic);
            }
            _ => {}
        }

        if sets_attribute(spec)
            && let Some(key) = &parts.key
            && let Some((sets, help)) = unsafe_key(key.text)
        {
            let lower = key.text.to_ascii_lowercase();
            let diagnostic = self
                .name_diagnostic(
                    &name_text,
                    &key.range,
                    format!("`{attribute}:{lower}` would set {sets} from a client-side expression"),
                )
                .map(|diagnostic| {
                    diagnostic.help(help).help(format!(
                        "a value you trust: quote the name, `\"{text}\"=..` (unchecked)"
                    ))
                });
            self.push(diagnostic);
            // The value and modifiers of a name that has to go need no errors of their own.
            return;
        }

        self.table_modifiers(table, spec, &name_text, &parts);
        self.table_value(table, spec, attr, &name_text, attr_type, keyed);
    }

    fn table_dash_plugin(
        &mut self,
        table: &AttributeTable,
        spec: &AttributeSpec,
        plugin: &AttributeSpec,
        name_text: &NameText,
        parts: &NameParts,
    ) {
        let key = parts.key.as_ref().map_or("", event_key);
        let written = format!("{}:{key}", display_name(table, spec));
        let attribute = display_name(table, plugin);
        let mut fixed = attribute.clone();
        push_known_modifiers(&mut fixed, plugin, name_text, parts);
        if !is_valid_name(table, &fixed) {
            fixed.clone_from(&attribute);
        }
        let end = parts
            .key
            .as_ref()
            .map_or(name_text.text.len(), |key| key.range.end);
        let diagnostic = self
            .name_diagnostic(
                name_text,
                &(0..end),
                format!(
                    "`{written}` listens to a DOM event named `{key}`, which never fires; \
                     {}'s `{key}` is the attribute `{attribute}`",
                    table.family
                ),
            )
            .map(|diagnostic| {
                diagnostic
                    .help(format!("write `{}`", with_value(&fixed, plugin, false)))
                    .help(format!(
                        "for an event of your own with that name, quote the attribute name: \
                         `\"{}\"=(..)` (unchecked)",
                        name_text.text.to_ascii_lowercase().replacen("::", ":", 1)
                    ))
            });
        self.push(diagnostic);
    }

    /// Reports `data-nonce` off `html`. Datastar reads it from `document.documentElement` only:
    /// <https://github.com/starfederation/datastar/blob/v1.0.5/library/src/engine/csp.ts>
    pub(super) fn table_nonce(&mut self, table: &AttributeTable, element: &Element) {
        let is_root = element
            .name
            .as_ref()
            .is_some_and(|name| name.to_string().eq_ignore_ascii_case("html"));
        if is_root {
            return;
        }
        for attr in &element.attrs {
            let Attribute::Named { name, .. } = attr else {
                continue;
            };
            let text = name.to_string();
            let Some(spec) = lookup(table, &text).and_then(|lookup| lookup.spec) else {
                continue;
            };
            if spec.kind != Some(ValueKind::Nonce) || has_quoted_fragment(name) {
                continue;
            }
            let attribute = display_name(table, spec);
            let diagnostic = on(
                name,
                format!("{} reads `{attribute}` only from `<html>`", table.family),
            )
            .map(|diagnostic| {
                diagnostic.help(format!(
                    "write it on the page's root element: `html {}`",
                    with_value(&attribute, spec, false)
                ))
            });
            self.push(diagnostic);
        }
    }

    fn name_diagnostic(
        &self,
        name_text: &NameText,
        bytes: &Range<usize>,
        message: impl Into<String>,
    ) -> Option<Diagnostic> {
        on_range(name_text.spans(bytes), message)
    }

    /// `data-on:"click"`, `data-"theme"`.
    fn table_quoted(&mut self, table: &AttributeTable, name_text: &NameText) {
        let text = &name_text.text;
        let whole = 0..text.len();
        let valid = text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-:_.".contains(&byte))
            && is_valid_name(table, text);
        let message = if valid {
            format!("write {} names unquoted: `{text}`", table.family)
        } else {
            format!("a {} name cannot have quoted parts", table.family)
        };
        let help = if valid {
            format!(
                "or quote the whole name for a non-{} attribute: `\"{text}\"`",
                table.family
            )
        } else {
            format!(
                "quote the whole name for a non-{} attribute: `\"{text}\"`",
                table.family
            )
        };
        // A quoted tag may be a class written after the attribute (`__once ."md:flex"`).
        let tag = split_name(table, text).is_some_and(|parts| {
            parts
                .modifiers
                .iter()
                .any(|modifier| modifier.tags.iter().any(|tag| name_text.is_quoted(tag)))
        });
        let diagnostic = self
            .name_diagnostic(name_text, &whole, message)
            .map(|diagnostic| {
                let diagnostic = diagnostic.help(help);
                if tag {
                    diagnostic.help(CLASS_HINT)
                } else {
                    diagnostic
                }
            });
        self.push(diagnostic);
    }

    /// `data-on:keyDown`, `data-Show`.
    fn table_uppercase(&mut self, table: &AttributeTable, name_text: &NameText) {
        let text = &name_text.text;
        let lower = text.to_ascii_lowercase();
        let whole = 0..text.len();
        let mut diagnostic = match self.name_diagnostic(
            name_text,
            &whole,
            format!("attribute names are lowercase in the browser (`{text}` defines `{lower}`)"),
        ) {
            Some(diagnostic) => diagnostic,
            None => return,
        };

        for help in uppercase_help(table, name_text, &lower) {
            diagnostic = diagnostic.help(help);
        }
        self.diagnostics.push(diagnostic);
    }

    /// A name the table does not know.
    fn table_unknown(&mut self, table: &AttributeTable, name_text: &NameText, parts: &NameParts) {
        let text = &name_text.text;
        let plugin = parts.plugin.text;
        let written = format!("{}{plugin}", table.prefix);
        let suggestion = suggest(table, name_text, parts);

        let mut diagnostic = match self.name_diagnostic(
            name_text,
            &parts.plugin.range,
            format!("unknown {} attribute `{written}`", table.family),
        ) {
            Some(diagnostic) => diagnostic,
            None => return,
        };
        if let Some(suggestion) = suggestion {
            diagnostic = diagnostic.help(format!("did you mean `{suggestion}`?"));
        }
        diagnostic = diagnostic.help(format!(
            "a data attribute that is not {}'s is written quoted: `\"{text}\"=(..)`",
            table.family
        ));
        self.diagnostics.push(diagnostic);
    }

    fn table_modifiers(
        &mut self,
        table: &AttributeTable,
        spec: &AttributeSpec,
        name_text: &NameText,
        parts: &NameParts,
    ) {
        let attribute = display_name(table, spec);
        if parts.modifiers.is_empty() {
            return;
        }
        if spec.modifiers.is_empty() {
            let first = parts.modifiers.first().map_or(0, |m| m.range.start);
            let last = parts.modifiers.last().map_or(0, |m| m.range.end);
            let without = &name_text.text[..first];
            let diagnostic = self
                .name_diagnostic(
                    name_text,
                    &(first..last),
                    format!("`{attribute}` takes no modifiers"),
                )
                .map(|diagnostic| {
                    diagnostic.help(if is_valid_name(table, without) {
                        format!("remove them: `{without}`")
                    } else {
                        "remove the modifiers".to_owned()
                    })
                });
            self.push(diagnostic);
            return;
        }

        let mut seen: Vec<&str> = Vec::new();
        for modifier in &parts.modifiers {
            let name = modifier.name.text;
            if name.is_empty() {
                let valid = listing(spec.modifiers.iter().map(|m| m.name));
                let diagnostic = self
                    .name_diagnostic(name_text, &modifier.range, "empty modifier after `__`")
                    .map(|diagnostic| {
                        diagnostic.help(format!(
                            "remove the extra `__`, or name a modifier: {valid}"
                        ))
                    });
                self.push(diagnostic);
                continue;
            }
            let Some(modifier_spec) = spec.modifier(name) else {
                let valid = listing(spec.modifiers.iter().map(|m| m.name));
                let mut diagnostic = match self.name_diagnostic(
                    name_text,
                    &modifier.name.range,
                    format!("`__{name}` is not a modifier of `{attribute}`"),
                ) {
                    Some(diagnostic) => diagnostic,
                    None => continue,
                };
                if let Some(suggestion) = did_you_mean(name, spec.modifiers.iter().map(|m| m.name))
                {
                    // A time modifier written without tags: with an example time, when the
                    // name is valid then.
                    let timed = format!("__{suggestion}.300ms");
                    let text = &name_text.text;
                    let with_time = format!(
                        "{}{timed}{}",
                        &text[..modifier.range.start],
                        &text[modifier.range.end..]
                    );
                    let time_rule = matches!(
                        spec.modifier(suggestion).map(|m| &m.tags),
                        Some(TagRule::Time { .. })
                    );
                    let written = if time_rule
                        && modifier.tags.is_empty()
                        && is_valid_name(table, &with_time)
                    {
                        timed
                    } else {
                        format!("__{suggestion}")
                    };
                    diagnostic = diagnostic.help(format!("did you mean `{written}`?"));
                }
                diagnostic = diagnostic.help(format!("valid modifiers: {valid}"));
                self.diagnostics.push(diagnostic);
                continue;
            };
            if seen.contains(&name) {
                let diagnostic = self
                    .name_diagnostic(
                        name_text,
                        &modifier.range,
                        format!("`__{name}` appears twice"),
                    )
                    .map(|diagnostic| diagnostic.help("remove the repeated one"));
                self.push(diagnostic);
                continue;
            }
            seen.push(name);

            if let ModifierRole::KeyCase(case_tags) = &modifier_spec.role
                && parts.key.is_none()
            {
                let example = format!("{attribute}:my-key__{name}.{}", case_tags.camel);
                let diagnostic = self
                    .name_diagnostic(
                        name_text,
                        &modifier.range,
                        format!("`__{name}` converts the key; `{attribute}` has none here"),
                    )
                    .map(|diagnostic| {
                        diagnostic.help(format!("add a key (`{example}`) or remove `__{name}`"))
                    });
                self.push(diagnostic);
                continue;
            }

            self.table_tags(table, name_text, modifier, modifier_spec);
        }
    }

    /// The tags of one modifier against its rule.
    fn table_tags(
        &mut self,
        table: &AttributeTable,
        name_text: &NameText,
        modifier: &ModifierParts,
        spec: &ModifierSpec,
    ) {
        let name = modifier.name.text;
        let tags = &modifier.tags;
        let all_tags = || {
            let start = tags
                .first()
                .map_or(modifier.range.end, |tag| tag.range.start - 1);
            start..modifier.range.end
        };
        // An error on the last tag of a modifier may be a class written after the
        // attribute (`__debounce.300ms.leading .card`): state the rule.
        let report =
            |checker: &mut Self, bytes: Range<usize>, message: String, mut help: Vec<String>| {
                if !tags.is_empty()
                    && bytes.end == modifier.range.end
                    && !help.iter().any(|line| line == CLASS_HINT)
                {
                    help.push(CLASS_HINT.to_owned());
                }
                let diagnostic = checker
                    .name_diagnostic(name_text, &bytes, message)
                    .map(|diagnostic| help.into_iter().fold(diagnostic, Diagnostic::help));
                checker.push(diagnostic);
            };
        match &spec.tags {
            TagRule::None => {
                if !tags.is_empty() {
                    report(
                        self,
                        all_tags(),
                        format!("`__{name}` takes no tags"),
                        vec![format!("write `__{name}` alone"), CLASS_HINT.to_owned()],
                    );
                }
            }
            TagRule::Time { flags } => {
                let flags_help = if flags.is_empty() {
                    format!("`__{name}` takes only a time")
                } else {
                    format!("flags after the time: {}", listing(flags.iter().copied()))
                };
                match tags.first() {
                    Some(first) if is_time(first.text) => {
                        let mut seen_flags: Vec<&str> = Vec::new();
                        for tag in &tags[1..] {
                            if flags.contains(&tag.text) {
                                if seen_flags.contains(&tag.text) {
                                    report(
                                        self,
                                        tag.range.clone(),
                                        format!("`{}` appears twice in `__{name}`", tag.text),
                                        vec!["remove the repeated one".to_owned()],
                                    );
                                } else {
                                    seen_flags.push(tag.text);
                                }
                                continue;
                            }
                            let mut help = Vec::new();
                            if let Some(suggestion) = did_you_mean(tag.text, flags.iter().copied())
                            {
                                help.push(format!("did you mean `{suggestion}`?"));
                            }
                            help.push(flags_help.clone());
                            report(
                                self,
                                tag.range.clone(),
                                format!("`{}` is not a tag of `__{name}`", tag.text),
                                help,
                            );
                        }
                    }
                    _ => {
                        let bytes = match tags.first() {
                            Some(first) => first.range.clone(),
                            None => modifier.name.range.clone(),
                        };
                        report(
                            self,
                            bytes,
                            format!("`__{name}` needs a time first: `__{name}.300ms`"),
                            vec![
                                "a time is digits with an optional `ms` or `s` suffix \
                                 (`300ms`, `1s`, `500`)"
                                    .to_owned(),
                                flags_help,
                            ],
                        );
                    }
                }
            }
            TagRule::Number {
                max,
                meaning,
                example,
            } => {
                let valid = matches!(tags.as_slice(), [tag]
                    if tag.text.bytes().all(|byte| byte.is_ascii_digit())
                        && tag.text.parse::<u32>().is_ok_and(|number| number <= *max));
                if !valid {
                    let bytes = if tags.is_empty() {
                        modifier.name.range.clone()
                    } else {
                        all_tags()
                    };
                    report(
                        self,
                        bytes,
                        format!("`__{name}` takes a number from 0 to {max}"),
                        vec![format!("{meaning}: `__{name}.{example}`")],
                    );
                }
            }
            TagRule::OneOf(options) => {
                let help = vec![format!(
                    "valid tags: {} (`__{name}.{}`)",
                    listing(options.iter().copied()),
                    options.first().copied().unwrap_or_default()
                )];
                match tags.as_slice() {
                    [] => report(
                        self,
                        modifier.name.range.clone(),
                        format!("`__{name}` needs a tag"),
                        help,
                    ),
                    [tag] if options.contains(&tag.text) => {}
                    [tag] => {
                        let mut help = help;
                        if let Some(suggestion) = did_you_mean(tag.text, options.iter().copied()) {
                            help.insert(0, format!("did you mean `{suggestion}`?"));
                        }
                        report(
                            self,
                            tag.range.clone(),
                            format!("`{}` is not a tag of `__{name}`", tag.text),
                            help,
                        );
                    }
                    [_, ..] => report(
                        self,
                        all_tags(),
                        format!("`__{name}` takes exactly one tag"),
                        help,
                    ),
                }
            }
            TagRule::Name => {
                let help = vec![format!("one lowercase name: `__{name}.value`")];
                match tags.as_slice() {
                    [] => report(
                        self,
                        modifier.name.range.clone(),
                        format!("`__{name}` needs a name: `__{name}.value`"),
                        help,
                    ),
                    [tag] if !is_tag_name(tag.text) => report(
                        self,
                        tag.range.clone(),
                        format!("`{}` is not a name for `__{name}`", tag.text),
                        help,
                    ),
                    [tag] if name_text.is_quoted(tag) => {}
                    [tag] => {
                        if let Some(names) = refused_property(spec, tag.text) {
                            let kebab: Vec<String> = names
                                .allowed
                                .iter()
                                .map(|property| kebab_key(property).0)
                                .collect();
                            let mut help = Vec::new();
                            if let Some(suggestion) =
                                did_you_mean(tag.text, kebab.iter().map(String::as_str))
                            {
                                help.push(format!("did you mean `__{name}.{suggestion}`?"));
                            }
                            help.push(properties_help(names));
                            help.push(quoted_property_help(
                                name,
                                tag.text,
                                modifier.range.end == name_text.text.len(),
                            ));
                            let message = format!(
                                "`__{name}.{}` would set the unchecked property `{}` from a signal",
                                tag.text,
                                property_name(tag.text)
                            );
                            let diagnostic = self
                                .name_diagnostic(name_text, &tag.range, message)
                                .map(|diagnostic| {
                                    help.into_iter().fold(diagnostic, Diagnostic::help)
                                });
                            self.push(diagnostic);
                        }
                    }
                    [first, ..] => report(
                        self,
                        all_tags(),
                        format!("`__{name}` takes exactly one name"),
                        vec![match refused_property(spec, first.text) {
                            Some(names) if !name_text.is_quoted(first) => properties_help(names),
                            _ => format!(
                                "{} reads only the first: `__{name}.{}`",
                                table.family,
                                if name_text.is_quoted(first) {
                                    quoted_text(first.text)
                                } else {
                                    first.text.to_owned()
                                }
                            ),
                        }],
                    ),
                }
            }
            TagRule::Names => {
                let help = vec![format!(
                    "names are lowercase and separated by `.`: `__{name}.value`"
                )];
                if tags.is_empty() {
                    report(
                        self,
                        modifier.name.range.clone(),
                        format!("`__{name}` needs one or more names: `__{name}.value`"),
                        help,
                    );
                    return;
                }
                for tag in tags {
                    if !is_tag_name(tag.text) {
                        report(
                            self,
                            tag.range.clone(),
                            format!("`{}` is not a name for `__{name}`", tag.text),
                            help.clone(),
                        );
                    }
                }
            }
        }
    }

    /// Value presence and form.
    fn table_value(
        &mut self,
        table: &AttributeTable,
        spec: &AttributeSpec,
        attr: &Attribute,
        name_text: &NameText,
        attr_type: &AttributeType,
        keyed: bool,
    ) {
        let attribute = display_name(table, spec);
        let value = match attr_type {
            AttributeType::Normal { value, .. } => Some(value),
            AttributeType::Optional { .. }
            | AttributeType::IdRef { .. }
            | AttributeType::IdRefList { .. }
            | AttributeType::Js { .. }
            | AttributeType::Signal { .. } => None,
            AttributeType::Empty(_) => {
                let key_or_value = !keyed && spec.value == ValueRule::Exclusive;
                let needs = spec.value == ValueRule::Required || key_or_value;
                if needs {
                    let whole = 0..name_text.text.len();
                    // The examples name the attribute as written (with key and
                    // modifiers) when that is a valid name.
                    let written = &name_text.written();
                    let (message, example_help) = if key_or_value {
                        let keyed_form = format!("{attribute}:{}", spec.key_example);
                        let value_form = with_value(written, spec, false);
                        if is_valid_name(table, &keyed_form) && is_valid_name(table, written) {
                            (
                                format!(
                                    "`{attribute}` needs a key or a value: `{keyed_form}` or \
                                     `{value_form}`"
                                ),
                                format!("write `{keyed_form}` or `{value_form}`"),
                            )
                        } else {
                            (
                                format!("`{attribute}` needs a key or a value"),
                                format!(
                                    "write a key after `:`, or a value `={}`",
                                    spec.kind_for(false)
                                        .map_or("(expr)", ValueKind::placeholder)
                                ),
                            )
                        }
                    } else if is_valid_name(table, written) {
                        let example = with_value(written, spec, keyed);
                        (
                            format!("`{attribute}` needs a value: `{example}`"),
                            format!("write `{example}`"),
                        )
                    } else {
                        let placeholder = spec
                            .kind_for(keyed)
                            .map_or("(expr)", ValueKind::placeholder);
                        (
                            format!("`{attribute}` needs a value"),
                            format!("write a value: `={placeholder}` or `=[option]`"),
                        )
                    };
                    let diagnostic = self
                        .name_diagnostic(name_text, &whole, message)
                        .map(|diagnostic| diagnostic.help(example_help));
                    self.push(diagnostic);
                }
                return;
            }
        };

        // A value is written (`=..`).
        match spec.value {
            // `data-ignore=#x`, `data-ignore=(#a #b)`: only the id-reference error
            // (reported by the caller).
            ValueRule::Denied
                if matches!(
                    attr_type,
                    AttributeType::IdRef { .. } | AttributeType::IdRefList { .. }
                ) =>
            {
                return;
            }
            ValueRule::Denied => {
                let written = &name_text.written();
                let help = if is_valid_name(table, written) {
                    format!("write `{written}` alone, or `{written}[condition]` to toggle it")
                } else {
                    "drop the value (`[condition]` toggles the attribute)".to_owned()
                };
                let diagnostic = on(attr, format!("`{attribute}` takes no value"))
                    .map(|diagnostic| diagnostic.help(help));
                self.push(diagnostic);
                return;
            }
            ValueRule::Exclusive if keyed => {
                // The key form as written (`data-bind:email`) when it is a valid name.
                let written = &name_text.written();
                let key_form = if is_valid_name(table, written) {
                    written.clone()
                } else {
                    format!("{attribute}:{}", spec.key_example)
                };
                let diagnostic = on(
                    attr,
                    format!(
                        "`{attribute}` takes a key or a value, not both: `{key_form}` or `{}`",
                        with_value(&attribute, spec, false)
                    ),
                )
                .map(|diagnostic| {
                    diagnostic.help(format!(
                        "the key form names the signal in the attribute name: `{key_form}`"
                    ))
                });
                self.push(diagnostic);
                return;
            }
            _ => {}
        }

        let Some(value) = value else {
            return;
        };
        let Some(kind) = spec.kind_for(keyed) else {
            return;
        };
        self.table_value_form(table, &attribute, &name_text.written(), kind, value);
    }

    /// The form of a written `=value`: a splice, or a string literal where allowed.
    /// `attribute` is the attribute (`data-on`) for messages, `written` the name as
    /// written (`data-on:click`) for the examples in helps, which use it only when it is
    /// a valid name.
    fn table_value_form(
        &mut self,
        table: &AttributeTable,
        attribute: &str,
        written: &str,
        kind: ValueKind,
        value: &Markup<NoElement>,
    ) {
        let unquoted = written.replace('"', "");
        let placeholder = kind.placeholder();
        let example = if is_valid_name(table, written) {
            format!("`{written}={placeholder}`")
        } else {
            format!("`={placeholder}`")
        };
        let diagnostic = match value {
            Markup::Splice { .. } | Markup::Error(_) => return,
            Markup::Lit(HtmlLit { lit }) => {
                if !matches!(lit.node, Lit::Str(_)) {
                    // Reported by the parser.
                    return;
                }
                match kind {
                    ValueKind::AttributeNames => return,
                    ValueKind::Nonce => on(
                        value,
                        format!("`{attribute}` takes the request's nonce, not a string literal"),
                    )
                    .map(|diagnostic| {
                        diagnostic
                            .help(format!("a fixed nonce defeats the CSP; pass it: {example}"))
                    }),
                    _ if kind.takes_js() => on(
                        value,
                        format!(
                            "{} values are typed: `{attribute}` takes `js!{{ .. }}`, not a \
                             string literal",
                            table.family
                        ),
                    )
                    .map(|diagnostic| {
                        diagnostic
                            .help(format!(
                                "write the value with `js!`: {example}, or splice a `Js` value \
                                 built with `js!`"
                            ))
                            .help(format!(
                                "for a non-{} attribute, quote the name: `\"{unquoted}\"=..`",
                                table.family
                            ))
                    }),
                    _ => {
                        let trait_name = kind.trait_name().unwrap_or_default();
                        on(
                            value,
                            format!(
                                "{} values are typed: `{attribute}` takes `{trait_name}`, not a \
                                 string literal",
                                table.family
                            ),
                        )
                        .map(|diagnostic| {
                            diagnostic
                                .help(format!(
                                    "pass a value of a type that implements `{}::{trait_name}`: \
                                     {example}",
                                    table.traits
                                ))
                                .help(format!(
                                    "for a non-{} attribute, quote the name: `\"{unquoted}\"=..`",
                                    table.family
                                ))
                        })
                    }
                }
            }
            _ => {
                let forms = if kind == ValueKind::AttributeNames {
                    "a string, a spliced value `(expr)` or `[option]`"
                } else if kind.takes_js() {
                    "`js!{ .. }`, a spliced value `(expr)` or `[option]`"
                } else if kind == ValueKind::SignalName {
                    "a signal `$name`, a spliced value `(expr)` or `[option]`"
                } else {
                    "a spliced value `(expr)` or `[option]`"
                };
                on(value, format!("`{attribute}` takes {forms}")).map(|diagnostic| {
                    let help = match kind.trait_name() {
                        Some(_) if kind.takes_js() => format!(
                            "write the value with `js!`: {example}, or splice a `Js` value \
                             built with `js!`"
                        ),
                        Some(trait_name) => format!(
                            "pass a value of a type that implements `{}::{trait_name}`: \
                             {example}",
                            table.traits
                        ),
                        None => format!("build the value in Rust: {example}"),
                    };
                    diagnostic.help(help)
                })
            }
        };
        self.push(diagnostic);
    }
}

/// The allowed properties, if `tag` names a property outside them.
fn refused_property<'s>(spec: &'s ModifierSpec, tag: &str) -> Option<&'s PropertyNames> {
    let ModifierRole::PropertyName(names) = &spec.role else {
        return None;
    };
    (!names.allowed.contains(&property_name(tag).as_str())).then_some(names)
}

fn properties_help(names: &PropertyNames) -> String {
    format!(
        "only properties that take any value safely are allowed: {}",
        names.docs
    )
}

/// The help that suggests quoting the tag; unless `last`, the tag has to move to the end.
fn quoted_property_help(modifier: &str, tag: &str, last: bool) -> String {
    let place = if last { "" } else { " at the end of the name" };
    format!(
        "a signal you trust: quote the property, `__{modifier}.{}`{place} (unchecked)",
        quoted_text(tag)
    )
}

fn quoted_text(text: &str) -> String {
    format!("\"{text}\"")
}

/// `myKey` -> (`my-key`, false), `MyKey` -> (`my-key`, true): the kebab form of a key
/// and whether it was PascalCase.
fn kebab_key(key: &str) -> (String, bool) {
    let pascal = key.starts_with(|c: char| c.is_ascii_uppercase());
    let mut kebab = String::new();
    for (index, c) in key.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if index > 0 && !kebab.ends_with('-') && !kebab.ends_with('.') {
                kebab.push('-');
            }
            kebab.push(c.to_ascii_lowercase());
        } else {
            kebab.push(c);
        }
    }
    (kebab, pascal)
}

/// The help for an id-reference value (`=#x`) on a table attribute `name`: a splice
/// with the placeholder of its kind, when the name is valid.
pub(super) fn id_ref_help(table: &AttributeTable, name: &HtmlName) -> String {
    let text = NameText::new(name).text;
    let kind = split_name(table, &text)
        .and_then(|parts| find(table, parts.plugin.text)?.kind_for(parts.key.is_some()));
    match kind {
        Some(kind) if kind.takes_js() && is_valid_name(table, &text) => format!(
            "{} values are `js!` values or splices: `{text}={}`, `{text}=(value)` or \
             `{text}=[option]`",
            table.family,
            kind.placeholder()
        ),
        Some(kind) if is_valid_name(table, &text) => format!(
            "{} values are splices: `{text}={}` or `{text}=[option]`",
            table.family,
            kind.placeholder()
        ),
        _ => format!("{} values are splices `(expr)` or `[option]`", table.family),
    }
}

/// `my-key` -> `myKey` (camel) or `MyKey` (pascal), as the bundle's conversions do.
/// Like the bundle's `/-[a-z]/` replacement, only a `-` followed by a lowercase letter
/// is converted; other `-` stay.
fn convert(kebab: &str, pascal: bool) -> String {
    let mut out = String::new();
    let mut chars = kebab.chars().peekable();
    let mut first = true;
    while let Some(c) = chars.next() {
        if c == '-' && chars.peek().is_some_and(char::is_ascii_lowercase) {
            if let Some(next) = chars.next() {
                out.push(next.to_ascii_uppercase());
            }
        } else if first && pascal {
            out.push(c.to_ascii_uppercase());
        } else {
            out.push(c);
        }
        first = false;
    }
    out
}

/// The help for an uppercase name `text` (`lower` is it in lower case). Modifier names
/// and tags are lowercased, except that a `__prop` tag is written in kebab-case (the
/// bundle converts it to camelCase: `__prop.value-as-number`). An uppercase key depends
/// on how the attribute converts it (`AttributeSpec::default_case`; a `__case` already
/// written keeps its tag):
///
/// - `on` (kebab, and DOM event names are case-sensitive): the lowercase name; a custom
///   camelCase event needs `__case.camel`.
/// - camel by default (`signals`, `bind`, ...): the kebab-case key already defines the
///   camelCase name (`__case.pascal` for PascalCase).
/// - `class` (kebab): the kebab-case key with `__case.camel` (or `.pascal`).
/// - `style` and `attr` use the key as written: the kebab-case key for CSS properties
///   and attribute names. A custom property is case-sensitive, and neither form can set
///   one with upper case (the object form runs keys through the bundle's `ge`, which
///   kebab-cases and lowercases), so it is named in kebab-case too. A case-sensitive
///   attribute name (`viewBox`) can be set with the `attr` object form, offered first.
/// - Anything else: the lowercase name.
///
/// Every concrete unquoted name in a help passes [`is_valid_name`]; when one would not, the
/// help is "write the name in lower case" plus the quoted escape hatch.
fn uppercase_help(table: &AttributeTable, name_text: &NameText, lower: &str) -> Vec<String> {
    let text = name_text.text.as_str();
    let quoted = format!(
        "a data attribute that is not {}'s is written quoted: `\"{text}\"=(..)`",
        table.family
    );
    let fallback = vec!["write the name in lower case".to_owned(), quoted.clone()];
    // `DATA-show`: the prefix compares case-insensitively (it is how the name was found).
    let normalized = match text.get(..table.prefix.len()) {
        Some(prefix) if prefix.eq_ignore_ascii_case(table.prefix) => {
            format!("{}{}", table.prefix, &text[table.prefix.len()..])
        }
        _ => text.to_owned(),
    };
    let (Some(lower_parts), Some(parts)) =
        (split_name(table, lower), split_name(table, &normalized))
    else {
        return fallback;
    };
    let Some(spec) = find(table, lower_parts.plugin.text) else {
        // Unknown in lower case too (`data-Txt`): the did-you-mean, in lower case.
        let lower_text = NameText {
            text: lower.to_owned(),
            pieces: Vec::new(),
            quoted: name_text.quoted.clone(),
        };
        return match suggest(table, &lower_text, &lower_parts) {
            Some(suggestion) => vec![format!(
                "did you mean `{suggestion}`? (attribute names are lowercase)"
            )],
            None => vec![quoted],
        };
    };
    let base = format!("{}{}", table.prefix, spec.name);

    // The modifiers, lowercased; property-name tags (`__prop`) in kebab-case.
    let mut prop_changed: Option<String> = None;
    let mut prop_refused: Option<Vec<String>> = None;
    let mut modifiers = String::new();
    for modifier in &parts.modifiers {
        let name = modifier.name.text.to_ascii_lowercase();
        let modifier_spec = spec.modifier(&name);
        modifiers.push_str("__");
        modifiers.push_str(&name);
        for (index, tag) in modifier.tags.iter().enumerate() {
            modifiers.push('.');
            if let Some(modifier_spec) = modifier_spec
                && matches!(modifier_spec.role, ModifierRole::PropertyName(_))
            {
                let kebab = if tag.text.bytes().any(|byte| byte.is_ascii_lowercase()) {
                    kebab_key(tag.text).0
                } else {
                    tag.text.to_ascii_lowercase()
                };
                if kebab != tag.text {
                    prop_changed = Some(name.clone());
                }
                if name_text.is_quoted(tag) {
                    modifiers.push_str(&quoted_text(&kebab));
                    continue;
                }
                // Only the first tag counts; more than one is an error of its own.
                if index == 0 && refused_property(modifier_spec, &kebab).is_some() {
                    let last = modifier.range.end == text.len();
                    let mut help = vec![format!(
                        "write the name in lower case, the key and the `__{name}` name in \
                         kebab-case"
                    )];
                    if is_tag_name(&kebab) {
                        help.push(quoted_property_help(&name, &kebab, last));
                    }
                    prop_refused = Some(help);
                }
                modifiers.push_str(&kebab);
            } else {
                modifiers.push_str(&tag.text.to_ascii_lowercase());
            }
        }
    }
    let prop_note = match &prop_changed {
        Some(name) => format!(
            " (`__{name}` names are kebab-case; {} converts them to camelCase)",
            table.family
        ),
        None => String::new(),
    };

    // (concrete name, help); every name must pass the checks.
    let lower_name = |key: &str| {
        format!(
            "{base}{}{modifiers}",
            if key.is_empty() {
                String::new()
            } else {
                format!(":{}", key.to_ascii_lowercase())
            }
        )
    };
    let fallback = prop_refused.unwrap_or(fallback);
    let write_lower = |key: &str| {
        let name = lower_name(key);
        vec![(name.clone(), format!("write `{name}`{prop_note}"))]
    };
    let Some(key) = parts
        .key
        .as_ref()
        .filter(|key| key.text.bytes().any(|byte| byte.is_ascii_uppercase()))
    else {
        let key = parts.key.as_ref().map_or("", |key| key.text);
        let helps = write_lower(key);
        return gate(table, helps, fallback);
    };
    let written = key.text;
    let (kebab, pascal) = kebab_key(written);
    let kebab_name = format!("{base}:{kebab}{modifiers}");
    let case = spec.case_modifier();
    // A key-case modifier already written: the kebab key, unless its tag keeps the key
    // as written (then lower case is right).
    if let Some((case_spec, case_tags)) = case
        && let Some(modifier) = lower_parts.modifiers_named(case_spec.name).next()
    {
        let helps = match modifier.tags.first().map(|tag| tag.text) {
            Some(tag) if tag != case_tags.as_written => vec![(
                kebab_name.clone(),
                format!(
                    "write the key in kebab-case: `{kebab_name}` (`__{}.{tag}` converts \
                     it){prop_note}",
                    case_spec.name
                ),
            )],
            _ => write_lower(written),
        };
        return gate(table, helps, fallback);
    }
    let converted = convert(&kebab, pascal);
    let case_name = if pascal { "PascalCase" } else { "camelCase" };
    let with_case = case.map(|(case_spec, case_tags)| {
        let tag = if pascal {
            case_tags.pascal
        } else {
            case_tags.camel
        };
        (
            // Before the other modifiers: a quoted tag ends the name.
            format!("{base}:{kebab}__{}.{tag}{modifiers}", case_spec.name),
            format!("__{}.{tag}", case_spec.name),
        )
    });
    let object = with_value(&base, spec, false);
    let helps: Vec<(String, String)> = match (spec.key_kind, with_case) {
        (KeyKind::Event, with_case) => {
            let mut helps = write_lower(written);
            helps[0].1 = format!(
                "write `{}`: DOM event names are case-sensitive and mostly lowercase{prop_note}",
                helps[0].0
            );
            // A custom camelCase event, unless the key is all caps (`CLICK`).
            if let Some((with_case, modifier)) = with_case
                && written.bytes().any(|byte| byte.is_ascii_lowercase())
            {
                helps.push((
                    with_case.clone(),
                    format!(
                        "for a custom {case_name} event `{converted}`, write the key in \
                         kebab-case with `{modifier}`: `{with_case}`"
                    ),
                ));
            }
            helps
        }
        (KeyKind::CssProperty, _) if written.starts_with("--") => vec![(
            kebab_name.clone(),
            format!(
                "custom properties are case-sensitive, and {} cannot set one with upper \
                 case: name it in kebab-case, `{kebab_name}`",
                table.family
            ),
        )],
        (KeyKind::CssProperty, _) => vec![(
            kebab_name.clone(),
            format!("CSS properties are kebab-case: `{kebab_name}`"),
        )],
        (KeyKind::AttributeName, _) => vec![
            (
                base.clone(),
                format!(
                    "for a case-sensitive name such as `viewBox`, use the object form: \
                     `{object}`"
                ),
            ),
            (
                kebab_name.clone(),
                format!("otherwise attribute names are kebab-case: `{kebab_name}`"),
            ),
        ],
        (KeyKind::Signal | KeyKind::Class, _)
            if spec.default_case == Some(KeyCase::Camel) && !pascal =>
        {
            vec![(
                kebab_name.clone(),
                format!(
                    "write the key in kebab-case: `{kebab_name}` (camelCase is the default \
                     for `{base}`, so it defines `{converted}`){prop_note}"
                ),
            )]
        }
        (KeyKind::Signal | KeyKind::Class, Some((with_case, modifier))) => vec![(
            with_case.clone(),
            format!(
                "write the key in kebab-case with `{modifier}`: `{with_case}` (it defines \
                 `{converted}`){prop_note}"
            ),
        )],
        (KeyKind::Signal | KeyKind::Class | KeyKind::None, _) => write_lower(written),
    };
    gate(table, helps, fallback)
}

/// The helps, if every concrete name in them is valid; else `fallback`.
fn gate(
    table: &AttributeTable,
    helps: Vec<(String, String)>,
    fallback: Vec<String>,
) -> Vec<String> {
    if helps.iter().all(|(name, _)| is_valid_name(table, name)) {
        helps.into_iter().map(|(_, help)| help).collect()
    } else {
        fallback
    }
}

/// A suggestion for an unknown name (`parts` split from `text`): the closest attribute
/// by edit distance (`data-on-intersct` -> `data-on-intersect`), else a `-` where the
/// `:` of a key belongs (`data-on-click` -> `data-on:click`, the longest match). The
/// suggestion keeps the key only when the attribute takes one and only the modifiers
/// the attribute has (`data-txt:x__once` -> `data-text`), and it is offered only when it
/// passes the name checks itself (key rule, modifiers, tags) and lexes unquoted.
fn suggest(table: &AttributeTable, name_text: &NameText, parts: &NameParts) -> Option<String> {
    let plugin = parts.plugin.text;
    let (spec, key) = match did_you_mean(
        plugin,
        table.attributes.iter().map(|attribute| attribute.name),
    ) {
        Some(name) => (find(table, name)?, parts.key.as_ref().map(|key| key.text)),
        None if parts.key.is_none() => table
            .attributes
            .iter()
            .filter(|attribute| attribute.key != KeyRule::Denied)
            .filter_map(|attribute| {
                let key = plugin.strip_prefix(attribute.name)?.strip_prefix('-')?;
                (!key.is_empty()).then_some((attribute, Some(key)))
            })
            .max_by_key(|(attribute, _)| attribute.name.len())?,
        None => return None,
    };
    let mut suggestion = format!("{}{}", table.prefix, spec.name);
    if let Some(key) = key
        && spec.key != KeyRule::Denied
    {
        suggestion.push(':');
        suggestion.push_str(key);
    }
    push_known_modifiers(&mut suggestion, spec, name_text, parts);
    is_valid_name(table, &suggestion).then_some(suggestion)
}

/// Appends the modifiers of `parts` that `spec` has.
fn push_known_modifiers(
    suggestion: &mut String,
    spec: &AttributeSpec,
    name_text: &NameText,
    parts: &NameParts,
) {
    for modifier in &parts.modifiers {
        if spec.modifier(modifier.name.text).is_some() {
            suggestion.push_str(&name_text.written_part(modifier.range.clone()));
        }
    }
}

/// The attribute that an event key names when joined with `-` (`data-on-interval` for
/// `data-on:interval`), unless `__case` changes the event name.
fn dash_plugin<'t>(
    table: &'t AttributeTable,
    spec: &AttributeSpec,
    parts: &NameParts,
) -> Option<&'t AttributeSpec> {
    let key = event_key(parts.key.as_ref()?);
    let converted = spec.case_modifier().is_some_and(|(case, tags)| {
        parts
            .modifiers_named(case.name)
            .flat_map(|modifier| &modifier.tags)
            .any(|tag| {
                tag.text == tags.pascal || (tag.text != tags.as_written && key.contains('-'))
            })
    });
    if spec.key_kind != KeyKind::Event || converted {
        return None;
    }
    find(table, &format!("{}-{key}", spec.name))
}

/// The key without the extra `:` of `data-on::interval`.
fn event_key<'a>(key: &Part<'a>) -> &'a str {
    key.text.strip_prefix(':').unwrap_or(key.text)
}

/// Whether `written` (a quoted tag in quotes) passes the name checks of
/// [`Checker::table_attribute`] (a known attribute in lower case, its key rule and unsafe
/// keys, modifiers and tags) and lexes as the name it is.
fn is_valid_name(table: &AttributeTable, written: &str) -> bool {
    let name_text = NameText::from_written(written);
    let text = name_text.text.as_str();
    let quoted_tag_is_last = name_text
        .quoted
        .iter()
        .all(|quoted| quoted.end == text.len());
    if name_text.has_stray_quotes(table) || !quoted_tag_is_last {
        return false;
    }
    if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return false;
    }
    let Some(parts) = split_name(table, text) else {
        return false;
    };
    let Some(spec) = find(table, parts.plugin.text) else {
        return false;
    };
    if parts.empty_key.is_some()
        || parts
            .key
            .as_ref()
            .is_some_and(|key| key.text.starts_with(':'))
        || dotted_key(spec, &parts).is_some()
    {
        return false;
    }
    match (spec.key, &parts.key) {
        (KeyRule::Required, None) | (KeyRule::Denied, Some(_)) => return false,
        _ => {}
    }
    if has_unsafe_key(table, text)
        || dash_plugin(table, spec, &parts).is_some()
        || !lexes_bare(&parts)
    {
        return false;
    }
    // The modifier rules, on a name text with one piece (the span is not used).
    let mut checker = Checker {
        diagnostics: Vec::new(),
        options: CheckOptions::default(),
        context: crate::names::TextContext::default(),
        animated: None,
    };
    checker.table_modifiers(table, spec, &name_text, &parts);
    checker.diagnostics.is_empty()
}

/// Whether a name, written without quotes, lexes as the name it is: no `.` before the
/// first `__`, and every tag an identifier or an integer (with a suffix that is not an
/// exponent), with no integer tag directly followed by a tag that starts with a digit
/// (`1.5s` lexes as one float).
fn lexes_bare(parts: &NameParts) -> bool {
    if parts.plugin.text.contains('.') {
        return false;
    }
    // The segments of a dotted key (`form.title`) lex like tags.
    let key_ok = parts.key.as_ref().is_none_or(|key| {
        let segments: Vec<&str> = key.text.split('.').collect();
        segments.len() == 1 || dotted_segments_lex(&segments)
    });
    key_ok
        && parts.modifiers.iter().all(|modifier| {
            let tags: Vec<&str> = modifier.tags.iter().map(|tag| tag.text).collect();
            dotted_segments_lex(&tags)
        })
}

/// Whether segments written after `.` lex as written: each an identifier or an integer
/// (with a suffix that is not an exponent), with no integer directly followed by a
/// segment that starts with a digit.
fn dotted_segments_lex(segments: &[&str]) -> bool {
    let starts_with_digit = |segment: &str| segment.starts_with(|c: char| c.is_ascii_digit());
    segments.iter().enumerate().all(|(index, segment)| {
        let Some(first) = segment.chars().next() else {
            return false;
        };
        if !starts_with_digit(segment) {
            return first.is_ascii_alphabetic() || first == '_';
        }
        let suffix = segment.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
        let suffix_ok = suffix.is_empty()
            || suffix.starts_with(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E');
        let next_ok = !suffix.is_empty()
            || segments
                .get(index + 1)
                .is_none_or(|next| !starts_with_digit(next));
        suffix_ok && next_ok
    })
}

/// The byte offset of the first `.` in the key, when the key does not name a signal (only
/// signal keys are paths, `form.title`).
fn dotted_key(spec: &AttributeSpec, parts: &NameParts) -> Option<usize> {
    let key = parts.key.as_ref()?;
    if spec.key_kind == KeyKind::Signal {
        return None;
    }
    key.text.find('.').map(|offset| key.range.start + offset)
}

/// A `__prop`/`__event` tag: `[a-z][a-z0-9-]*`.
fn is_tag_name(tag: &str) -> bool {
    let mut bytes = tag.bytes();
    bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
