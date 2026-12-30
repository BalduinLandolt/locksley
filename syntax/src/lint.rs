//! Lints: rules of `locksley check` that the compiler does not enforce.
//!
//! A lint has a level that a project chooses; a rule that must hold is a compile error in
//! [`check`](crate::check). The lints here see syntax only: the template, and through a
//! [`Scope`] what the function around it says about names. The CLI adds the lints on Rust
//! items. [`REGISTRY`] lists them all.

mod expr;
mod ids;
mod registry;
mod scope;
mod suppress;
mod template;

use std::ops::Range;

use proc_macro2::Span;

pub use ids::lint_ids;
pub use registry::{Example, Input, Level, Lint, REGISTRY, find, suggest};
pub use scope::Scope;
pub use suppress::{Suppressions, suppressions};
pub use template::{lint, lint_js};

use crate::{
    diagnostic::Fix,
    walk::{Walk, span_range},
};

/// What a lint found. Offsets are bytes of the source that was linted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The lint's name in [`REGISTRY`].
    pub lint: &'static str,
    /// What the message is about.
    pub range: Range<usize>,
    /// What is wrong.
    pub message: String,
    /// Help lines.
    pub help: Vec<String>,
    /// The change `locksley check --fix` makes.
    pub fix: Option<Fix>,
    /// Where the things start that a suppression comment can stand in front of.
    pub anchors: Vec<usize>,
}

impl Finding {
    /// A finding without help, fix and anchors.
    pub fn new(lint: &'static str, range: Range<usize>, message: impl Into<String>) -> Self {
        Self {
            lint,
            range,
            message: message.into(),
            help: Vec::new(),
            fix: None,
            anchors: Vec::new(),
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
    pub fn fix(mut self, fix: Option<Fix>) -> Self {
        self.fix = fix;
        self
    }

    /// Sets the anchors.
    #[must_use]
    pub fn anchors(mut self, anchors: impl Into<Vec<usize>>) -> Self {
        self.anchors = anchors.into();
        self
    }
}

/// The bytes from the first to the last span.
fn bytes((first, last): (Span, Span)) -> Range<usize> {
    first.byte_range().start..last.byte_range().end
}

/// The bytes of a node; empty for a node without tokens.
fn range_of<T: Walk + Clone>(node: &T) -> Range<usize> {
    span_range(&mut node.clone()).map_or(0..0, bytes)
}
