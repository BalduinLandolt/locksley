//! Diagnostics of the parser and the check, and fixes.

use std::ops::Range;

use proc_macro2::{Span, TokenStream, TokenTree};

use crate::trivia::comments;

/// A change to the source that repairs a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// The bytes to replace.
    pub range: Range<usize>,
    /// The new text.
    pub replacement: String,
    /// Whether it writes names that nothing checks, quoted or in a block. `locksley check
    /// --fix` does not apply such a fix.
    pub unchecked: bool,
}

impl Fix {
    /// The replacement of `range` in `source`, so that the text still lexes next to what
    /// follows it: `panel` directly before `#` would be a reserved prefix, a word directly
    /// after a string its suffix, and the `1.` of `mt-1."x"` a float.
    ///
    /// `None` when a comment or the suffix of a string literal (`"panel"hidden`, a compile
    /// error) would be lost, or when the replacement ends in a line comment, which would
    /// swallow what follows.
    pub(crate) fn new(source: &str, range: Range<usize>, replacement: String) -> Option<Self> {
        let replaced = &source[range.clone()];
        if comments(replaced)? != comments(&replacement)?
            || suffixes(replaced.parse().ok()?) != suffixes(replacement.parse().ok()?)
        {
            return None;
        }
        let with_more: TokenStream = format!("{replacement} more").parse().ok()?;
        if !matches!(with_more.into_iter().last(), Some(TokenTree::Ident(last)) if last == "more") {
            return None;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let after = &source[range.end..];
        let last_word = replacement.rsplit(|c| !word(c)).next().unwrap_or_default();
        let float = last_word.starts_with(|c: char| c.is_ascii_digit())
            && after
                .strip_prefix('.')
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphabetic() || c == '_'));
        let glued = float
            || ((!last_word.is_empty() || replacement.ends_with('"'))
                && after.starts_with(|c| word(c) || matches!(c, '#' | '"' | '\'')));
        Some(Self {
            range,
            replacement: if glued {
                replacement + " "
            } else {
                replacement
            },
            unchecked: false,
        })
    }

    pub(crate) fn mark_unchecked(self, unchecked: bool) -> Self {
        Self { unchecked, ..self }
    }
}

/// The number of string literals with a suffix in `tokens`.
fn suffixes(tokens: TokenStream) -> usize {
    tokens
        .into_iter()
        .map(|token| match token {
            TokenTree::Group(group) => suffixes(group.stream()),
            TokenTree::Literal(literal) => match syn::Lit::new(literal) {
                syn::Lit::Str(string) => usize::from(!string.suffix().is_empty()),
                _ => 0,
            },
            _ => 0,
        })
        .sum()
}

/// An error found while parsing or checking a template.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    /// Where the error starts. In tools mode `span.start()` gives line and column and
    /// `span.byte_range()` the offsets into the parsed string.
    pub span: Span,
    /// Where the error ends (the last token it covers). Equal to `span` for errors on a
    /// single token. Emitting a `compile_error!` from `span` to `end_span` makes rustc
    /// underline the whole range on stable.
    pub end_span: Span,
    /// The error message.
    pub message: String,
    /// Help lines, each rendered as `help: ...`.
    pub help: Vec<String>,
    /// The change that repairs it, made by `locksley check --fix` unless it is
    /// [unchecked](Fix::unchecked); only for a template from
    /// [`parse_str`](crate::parse_str).
    pub fix: Option<Fix>,
}

impl Diagnostic {
    /// A diagnostic on a single span.
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            end_span: span,
            message: message.into(),
            help: Vec::new(),
            fix: None,
        }
    }

    /// A diagnostic covering `span` to `end_span`.
    pub fn spanning(span: Span, end_span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            end_span,
            message: message.into(),
            help: Vec::new(),
            fix: None,
        }
    }

    /// Adds a help line.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
        self
    }

    /// Sets the fix, if there is one.
    #[must_use]
    pub(crate) fn fix(mut self, fix: Option<Fix>) -> Self {
        self.fix = fix;
        self
    }

    /// Converts a `syn` error (which may hold several messages) into diagnostics. A
    /// message line starting with `help: ` becomes a help line, so hard parse errors can
    /// carry help too.
    pub fn from_syn(error: syn::Error) -> impl Iterator<Item = Self> {
        error.into_iter().map(|error| {
            let text = error.to_string();
            let mut lines = text.split('\n');
            let mut diagnostic = Self::new(error.span(), lines.next().unwrap_or_default());
            for line in lines {
                match line.strip_prefix("help: ") {
                    Some(help) => diagnostic.help.push(help.to_owned()),
                    None => {
                        diagnostic.message.push('\n');
                        diagnostic.message.push_str(line);
                    }
                }
            }
            diagnostic
        })
    }
}
