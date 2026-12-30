//! Parser, AST and lossless printer for Locksley templates, used by the macros, the
//! formatter and the CLI.
//!
//! The grammar is Maud 0.28's, with the extensions described in
//! <https://balduinlandolt.github.io/locksley/reference/syntax.html>. Two entry points
//! share one parser:
//!
//! - [`parse_tokens`] (macro mode) parses a token stream. Spans are the compiler's;
//!   trivia and verbatim texts are empty.
//! - [`parse_str`] (tools mode) lexes a template body (the text inside `html! { .. }`)
//!   and attaches trivia and verbatim texts. Spans have line, column and byte offsets,
//!   and [`fn@print`] gives the source back unchanged.
//!
//! A parse always yields a [`Template`]; errors are [`Diagnostic`]s. After a hard error
//! the parser skips to the next `;` or brace group and keeps the skipped tokens as an
//! [`ErrorNode`](ast::ErrorNode). Locksley's rules for classes, ids, id references and
//! Datastar attributes are a separate pass, [`check::check`], so tools can parse
//! templates that would not compile.
//!
//! `parse_str` is for normal programs, not for use inside a procedural macro. Each call
//! adds its source to `proc-macro2`'s thread-local fallback source map, which never
//! shrinks: long-running tools should parse on a short-lived thread.

pub mod ast;
pub mod check;
pub mod datastar;
mod diagnostic;
pub mod find;
pub mod ids;
pub mod js;
pub mod lint;
pub mod names;
mod parse;
mod print;
mod trivia;
pub mod url;
mod walk;

#[cfg(test)]
#[path = "../tests/support/bodies.rs"]
mod test_bodies;

use proc_macro2::{LexError, TokenStream};
use syn::parse::{ParseStream, Parser};

pub use ast::Template;
pub use diagnostic::{Diagnostic, Fix};
pub use print::{print, rust_fragments};

use crate::{
    ast::Markups,
    parse::{DiagnosticParse, parse_recovering},
};

/// The result of a parse: the template and the errors found in it.
#[derive(Debug, Clone)]
pub struct Parsed {
    /// The parsed template, complete even when there are errors.
    pub template: Template,
    /// The parse errors.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses a template from a token stream (macro mode). Trivia and verbatim texts stay
/// empty.
pub fn parse_tokens(tokens: TokenStream) -> Parsed {
    let (result, mut diagnostics) = parse_recovering::<Markups<_>>(tokens);
    let markups = result.unwrap_or_else(|error| {
        // Recovery consumes the whole input, so this is not expected; keep the error
        // rather than losing it.
        diagnostics.extend(Diagnostic::from_syn(error));
        Markups {
            markups: Vec::new(),
        }
    });
    Parsed {
        template: Template {
            markups,
            trailing: String::new(),
            from_source: false,
        },
        diagnostics,
    }
}

/// Parses the input of `id!` (macro mode): one id name, normally a family
/// (`row-link-(row)`). `None` when nothing parsed; the errors are in the diagnostics.
pub fn parse_id_name(tokens: TokenStream) -> (Option<ast::IdName>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let result = Parser::parse2(
        |input: ParseStream| {
            let name = ast::IdName::diagnostic_parse(input, &mut diagnostics)?;
            if !input.is_empty() {
                return Err(input.error(
                    "unexpected token after the id: `id!` takes one id family, such as \
                     `id!{task-(id)}`",
                ));
            }
            Ok(name)
        },
        tokens,
    );
    match result {
        Ok(name) => (Some(name), diagnostics),
        Err(error) => {
            let before = diagnostics.len();
            diagnostics.extend(Diagnostic::from_syn(error));
            // The adjacent-holes error shows the template form; here it is `id!{..}`.
            for diagnostic in &mut diagnostics[before..] {
                if let Some(start) = diagnostic.message.find("write `#") {
                    let example = diagnostic.message[start + 8..].trim_end_matches('`');
                    diagnostic.message =
                        format!("{}write `id!{{{example}}}`", &diagnostic.message[..start]);
                }
            }
            (None, diagnostics)
        }
    }
}

/// Lexes and parses a template body (tools mode) and attaches trivia and verbatim texts.
///
/// # Errors
///
/// Lexing errors (unbalanced delimiters, malformed literals, and with `proc-macro2` 1.0.110
/// or later a reserved prefix such as `section#id`); parse errors are in the
/// returned [`Parsed::diagnostics`].
pub fn parse_str(source: &str) -> Result<Parsed, LexError> {
    let tokens: TokenStream = source.parse()?;
    let mut parsed = parse_tokens(tokens);
    trivia::attach(&mut parsed.template, source);

    // `syn` reports "unexpected end of input" at the top level with a call-site span,
    // which has no position in tools mode. Point those at the last token instead.
    if let Some((_, last)) = walk::span_range(&mut parsed.template) {
        for diagnostic in &mut parsed.diagnostics {
            if diagnostic.span.byte_range() == (0..0) {
                diagnostic.span = last;
                diagnostic.end_span = last;
            }
        }
    }

    Ok(parsed)
}

/// Like [`parse_str`], for a template written for Maud: a `.` always ends an attribute name, so
/// in `data-indicator:busy .card` the `.card` is a class, not a part of the name.
///
/// # Errors
///
/// `source` does not lex as Rust.
pub fn parse_maud(source: &str) -> Result<Parsed, LexError> {
    parse::as_maud(|| parse_str(source))
}
