//! Diagnostics produced by the parser.

use proc_macro2::Span;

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
}

impl Diagnostic {
    /// A diagnostic on a single span.
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            end_span: span,
            message: message.into(),
            help: Vec::new(),
        }
    }

    /// A diagnostic covering `span` to `end_span`.
    pub fn spanning(span: Span, end_span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            end_span,
            message: message.into(),
            help: Vec::new(),
        }
    }

    /// Adds a help line.
    #[must_use]
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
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
