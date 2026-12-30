//! `js_stubs!`: one stub per line, each checked against its JS file by a `const` item
//! that calls `::locksley::js::export_arity` on the file's text (`include_str!`).
//! One more `include_str!` per macro call reads the file even when no line gets a check.
//!
//! The stub line's grammar and the kind names live here. The stub's shape must match what
//! `js!` expands `@name(..)` to (`js_gen.rs`): `action::name(args)` returning a
//! `Call<K>`, each argument bounded by `Arg<K>`.

use locksley_syntax::{
    check::check_string,
    js::{BACKEND_ACTIONS, OTHER_DATASTAR_ACTIONS},
};
use proc_macro2::{Literal, Span, TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use syn::{
    Attribute, Error, Ident, LitStr, Token,
    ext::IdentExt,
    parenthesized,
    parse::{ParseStream, Parser},
    punctuated::Punctuated,
    spanned::Spanned,
};

use crate::diagnostic::to_compile_error;

const LINE: &str = "js_stubs!: expected `fn name(arg: Kind, ..) -> Kind;`";
const PATH: &str =
    "js_stubs!: expected the JS file's path, a string literal followed by `:`, before the stubs";
const ARG_KINDS: &[&str] = &["Bool", "Num", "Str", "Any"];
/// The return kind of a line without `->`, and the one kind only a return can have.
const STMTS: &str = "Stmts";
const ATTRIBUTE: &str = "js_stubs!: only doc comments go on a stub line";

/// One stub line as written.
struct Stub {
    attrs: Vec<Attribute>,
    name: Ident,
    args: Vec<(Ident, Ident)>,
    ret: Option<Ident>,
}

pub(crate) fn expand(input: TokenStream) -> TokenStream {
    let head = |input: ParseStream| -> syn::Result<(LitStr, TokenStream)> {
        let path: LitStr = input.parse()?;
        input.parse::<Token![:]>()?;
        Ok((path, input.parse()?))
    };
    let (path, body) = match head.parse2(input) {
        Ok(parsed) => parsed,
        Err(error) => return Error::new(error.span(), PATH).to_compile_error(),
    };
    let suffix = check_string(&path).map(|error| to_compile_error(&error));
    // Without a suffix, which rustc would report again in the `include_str!`.
    let path = LitStr::new(&path.value(), path.span());
    let mut errors: Option<Error> = None;
    let mut push = |error: Error| match &mut errors {
        Some(errors) => errors.combine(error),
        None => errors = Some(error),
    };
    let mut items = TokenStream::new();
    for (line, semicolon) in lines(body) {
        // Where a line that ends too early is reported: its `;` or its last token, not
        // the whole macro call (syn's span for the end of the input).
        let end = semicolon
            .or_else(|| line.last().map(TokenTree::span))
            .unwrap_or_else(Span::call_site);
        let stub = match parse_stub.parse2(line.iter().cloned().collect()) {
            Ok(stub) => stub,
            Err(error) if error.to_string().starts_with("unexpected end of input") => {
                push(Error::new(end, LINE));
                continue;
            }
            Err(error) => {
                push(Error::new(error.span(), LINE));
                continue;
            }
        };
        if semicolon.is_none() {
            push(Error::new(end, LINE));
            continue;
        }
        let mut valid = true;
        for error in check(&stub) {
            valid = false;
            push(error);
        }
        if valid {
            items.extend(stub_items(&path, &stub));
        }
    }
    let errors = errors.map(|errors| errors.to_compile_error());
    // The literal keeps the path's span, so `include_str!` resolves it relative to the
    // file of the macro call, and a missing file is one error at the path (rustc drops
    // the identical copies of the stubs' checks).
    let file = quote_spanned! {path.span()=>
        const _: &::core::primitive::str = ::core::include_str!(#path);
    };
    quote! {
        #suffix
        #errors
        #file
        #items
    }
}

/// The input after the path, split at the `;`s outside groups, each part with the `;`
/// that ended it. A final empty part is dropped.
fn lines(body: TokenStream) -> Vec<(Vec<TokenTree>, Option<Span>)> {
    let mut lines = Vec::new();
    let mut line = Vec::new();
    for token in body {
        match token {
            TokenTree::Punct(punct) if punct.as_char() == ';' => {
                lines.push((std::mem::take(&mut line), Some(punct.span())));
            }
            token => line.push(token),
        }
    }
    if !line.is_empty() {
        lines.push((line, None));
    }
    lines
}

/// The structure of a line; the names and kinds are checked by [`check`].
fn parse_stub(input: ParseStream) -> syn::Result<Stub> {
    let attrs = input.call(Attribute::parse_outer)?;
    input.parse::<Token![fn]>()?;
    // A raw name (`r#name`) is the JS name without `r#`; `check` rejects keywords.
    let name = input.call(Ident::parse_any)?;
    let name = Ident::new(&name.unraw().to_string(), name.span());
    let content;
    parenthesized!(content in input);
    let args = Punctuated::<(Ident, Ident), Token![,]>::parse_terminated_with(
        &content,
        |input: ParseStream| {
            let arg: Ident = input.parse()?;
            input.parse::<Token![:]>()?;
            Ok((arg, input.call(Ident::parse_any)?))
        },
    )?;
    let ret = if input.peek(Token![->]) {
        input.parse::<Token![->]>()?;
        Some(input.call(Ident::parse_any)?)
    } else {
        None
    };
    Ok(Stub {
        attrs,
        name,
        args: args.into_iter().collect(),
        ret,
    })
}

/// The attributes (doc comments only), the name rules (a Rust identifier `js!` can call,
/// not a Datastar action) and the kinds.
fn check(stub: &Stub) -> Vec<Error> {
    let mut errors: Vec<Error> = stub
        .attrs
        .iter()
        .filter(|attr| !attr.path().is_ident("doc"))
        .map(|attr| Error::new(attr.span(), ATTRIBUTE))
        .collect();
    let name = stub.name.to_string();
    let span = stub.name.span();
    if name == "_" {
        errors.push(Error::new(
            span,
            "js_stubs!: `_` is not a name `js!` can call; rename the JS function",
        ));
    // `gen` is reserved in edition 2024, which `syn` does not know.
    } else if name == "gen" || syn::parse_str::<Ident>(&name).is_err() {
        errors.push(Error::new(
            span,
            format!(
                "js_stubs!: `{name}` is a Rust keyword, so `js!` cannot call it as `@{name}(..)`; rename the JS function"
            ),
        ));
    } else if !name.is_ascii() {
        errors.push(Error::new(
            span,
            format!(
                "js_stubs!: `{name}` is not an ASCII name; an action's name is ASCII letters, digits and `_`"
            ),
        ));
    } else if BACKEND_ACTIONS
        .iter()
        .chain(OTHER_DATASTAR_ACTIONS)
        .any(|action| *action == name)
    {
        let actions: Vec<String> = BACKEND_ACTIONS
            .iter()
            .chain(OTHER_DATASTAR_ACTIONS)
            .map(|action| format!("`{action}`"))
            .collect();
        errors.push(Error::new(
            span,
            format!(
                "js_stubs!: `{name}` is one of Datastar's own actions ({}); rename the JS function",
                actions.join(", ")
            ),
        ));
    }
    for (_, kind) in &stub.args {
        if !ARG_KINDS.contains(&kind.to_string().as_str()) {
            errors.push(Error::new(
                kind.span(),
                format!(
                    "js_stubs!: `{kind}` is not a kind; an argument is {}",
                    kinds(ARG_KINDS)
                ),
            ));
        }
    }
    if let Some(kind) = &stub.ret {
        let text = kind.to_string();
        if !ARG_KINDS.contains(&text.as_str()) && text != STMTS {
            let all: Vec<&str> = ARG_KINDS.iter().copied().chain([STMTS]).collect();
            errors.push(Error::new(
                kind.span(),
                format!(
                    "js_stubs!: `{kind}` is not a kind; a return kind is {}",
                    kinds(&all)
                ),
            ));
        }
    }
    errors
}

/// The check and the stub function of a valid line.
fn stub_items(path: &LitStr, stub: &Stub) -> TokenStream {
    let name = &stub.name;
    let name_text = name.to_string();
    let file = format!("{:?}", path.value());
    let count = stub.args.len();
    let missing = format_literal(&format!(
        "js_stubs!: no `export function {name_text}(..)` at the start of a line in {file}; an action is a plain function declaration, not `async`, not a generator, not `export const`"
    ));
    let arity = format_literal(&format!(
        "js_stubs!: `{name_text}` in {file} does not take {count} argument{} after the context parameter",
        if count == 1 { "" } else { "s" }
    ));
    let count = Literal::usize_unsuffixed(count);
    let source = quote_spanned! {path.span()=> ::core::include_str!(#path) };
    let check = quote_spanned! {name.span()=>
        const _: () = {
            let found = ::locksley::js::export_arity(#source, #name_text);
            ::core::assert!(found.is_some(), #missing);
            ::core::assert!(
                ::core::matches!(found, ::core::option::Option::Some(#count)),
                #arity
            );
        };
    };
    let attrs = &stub.attrs;
    // Spanned at the kind, where rustc reports a call's argument of another kind.
    let params = stub.args.iter().map(|(arg, kind)| {
        quote_spanned! {kind.span()=>
            #arg: impl ::locksley::js::Arg<::locksley::js::#kind>
        }
    });
    let args = stub.args.iter().map(|(arg, _)| quote!(#arg.into_arg()));
    let ret = stub
        .ret
        .clone()
        .unwrap_or_else(|| Ident::new(STMTS, name.span()));
    // Spanned at the name, not the macro call: rustc reports no `dead_code` for an item of
    // another crate's macro.
    let function = quote_spanned! {name.span()=>
        #[allow(non_snake_case, reason = "the JS function's name")]
        #[allow(clippy::too_many_arguments, reason = "one per JS argument")]
        pub(crate) fn #name(#(#params),*) -> ::locksley::js::Call<::locksley::js::#ret> {
            ::locksley::js::Call::new(#name_text, [#(#args),*])
        }
    };
    quote! {
        #check
        #(#attrs)*
        #function
    }
}

/// `` `A`, `B` or `C` ``.
fn kinds(kinds: &[&str]) -> String {
    let quoted: Vec<String> = kinds.iter().map(|kind| format!("`{kind}`")).collect();
    match quoted.split_last() {
        Some((tail, [])) => tail.clone(),
        Some((tail, init)) => format!("{} or {tail}", init.join(", ")),
        None => String::new(),
    }
}

/// A string literal for `assert!`'s format string that prints `text` as it is.
fn format_literal(text: &str) -> Literal {
    Literal::string(&text.replace('{', "{{").replace('}', "}}"))
}

#[cfg(test)]
mod test {
    use super::*;

    fn expand_str(source: &str) -> String {
        expand(source.parse().expect("tokens")).to_string()
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    #[test]
    fn one_check_and_one_function_per_line() {
        let expanded = expand_str(
            r#""menu.js":
            /// The left edge.
            fn menuLeft(x: Num) -> Str;
            fn anchorLeft() -> Num;
            fn focus();"#,
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
        assert_eq!(count(&expanded, "export_arity"), 3, "{expanded}");
        assert_eq!(count(&expanded, "pub (crate) fn"), 3, "{expanded}");
        assert!(
            expanded.contains("Call < :: locksley :: js :: Stmts >"),
            "{expanded}"
        );
        assert!(expanded.contains("The left edge."), "{expanded}");
    }

    #[test]
    fn each_wrong_line_is_its_own_error() {
        let expanded = expand_str(
            r#""menu.js":
            fn post();
            fn ok(x: Number) -> Text;
            let x = 1;
            fn good();
            fn last()"#,
        );
        assert_eq!(count(&expanded, "compile_error"), 5, "{expanded}");
        assert_eq!(count(&expanded, "pub (crate) fn"), 1, "{expanded}");
    }

    #[test]
    fn a_raw_name_is_the_js_name() {
        let expanded = expand_str(r#""menu.js": fn r#menuLeft();"#);
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
        assert!(expanded.contains("fn menuLeft"), "{expanded}");
        assert!(expanded.contains(r#""menuLeft""#), "{expanded}");
    }

    #[test]
    fn the_file_is_read_without_stubs() {
        let expanded = expand_str(r#""menu.js":"#);
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
        assert_eq!(count(&expanded, "include_str"), 1, "{expanded}");
    }

    #[test]
    fn braces_in_the_path_are_not_format_arguments() {
        let expanded = expand_str(r#""{a}.js": fn f();"#);
        assert!(expanded.contains(r#"\"{{a}}.js\""#), "{expanded}");
    }
}
