//! Emits parser diagnostics as `compile_error!` invocations.

use locksley_syntax::Diagnostic;
use proc_macro2::{Delimiter, Group, Ident, Literal, Punct, Spacing, TokenStream, TokenTree};

/// The message of a diagnostic with one `help: ...` line per help text.
pub(crate) fn message(diagnostic: &Diagnostic) -> String {
    let mut message = diagnostic.message.clone();
    for help in &diagnostic.help {
        message.push_str("\nhelp: ");
        message.push_str(help);
    }
    message
}

/// `::core::compile_error! { "message" }`, with the path spanned at the diagnostic's
/// start and the braces at its end, so rustc underlines the whole range on stable (the
/// technique of `syn::Error::to_compile_error`).
pub(crate) fn to_compile_error(diagnostic: &Diagnostic) -> TokenStream {
    let start = diagnostic.span;
    let end = diagnostic.end_span;

    let punct = |ch, spacing| {
        let mut punct = Punct::new(ch, spacing);
        punct.set_span(start);
        TokenTree::Punct(punct)
    };

    let mut literal = Literal::string(&message(diagnostic));
    literal.set_span(end);
    let mut group = Group::new(Delimiter::Brace, TokenTree::Literal(literal).into());
    group.set_span(end);

    [
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        TokenTree::Ident(Ident::new("core", start)),
        punct(':', Spacing::Joint),
        punct(':', Spacing::Alone),
        TokenTree::Ident(Ident::new("compile_error", start)),
        punct('!', Spacing::Alone),
        TokenTree::Group(group),
    ]
    .into_iter()
    .collect()
}

#[cfg(test)]
mod test {
    use proc_macro2::Span;

    use super::*;

    #[test]
    fn help_lines_follow_the_message() {
        let diagnostic =
            Diagnostic::new(Span::call_site(), "found keyword `if`").help("should this be `@if`?");
        assert_eq!(
            message(&diagnostic),
            "found keyword `if`\nhelp: should this be `@if`?"
        );
    }

    #[test]
    fn emits_compile_error() {
        let diagnostic = Diagnostic::new(Span::call_site(), "oops");
        assert_eq!(
            to_compile_error(&diagnostic).to_string(),
            r#":: core :: compile_error ! { "oops" }"#
        );
    }
}
