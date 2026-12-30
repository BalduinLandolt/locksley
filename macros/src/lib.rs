// Derived from maud_macros-0.28.0/src/lib.rs.

//! The procedural macros of Locksley (`html!`, `html_lazy!`, `ids!`, `id!`, `js!`,
//! `js_stubs!`, `derive(Signals)`), built on `locksley-syntax`.
//!
//! Use them through the `locksley` crate, which re-exports them and provides the runtime
//! the expansion refers to (`::locksley`). The expansion is produced also when the
//! template has errors: the diagnostics come first as `compile_error!` invocations, then
//! the code generated from everything that parsed, so the splices around a typo are still
//! type-checked.

mod diagnostic;
mod escape;
mod family;
mod generate;
mod js_gen;
mod signals;
mod stubs;

use locksley_syntax::{
    Parsed,
    ast::{Element, Markups},
    check::{CheckOptions, check, check_id_macro},
    datastar::DATASTAR,
    ids::{self, IdKind},
    js, parse_id_name, parse_tokens,
};
use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, quote_spanned};

/// Constructs an `Html` value. Documented on the re-export, `locksley::html`.
#[proc_macro]
pub fn html(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_html(input.into()).into()
}

/// Constructs an `HtmlLazy` fragment. Documented on the re-export,
/// `locksley::html_lazy`.
#[proc_macro]
pub fn html_lazy(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_html_lazy(input.into()).into()
}

/// Declares id constants. Documented on the re-export, `locksley::ids`.
#[proc_macro]
pub fn ids(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_ids(input.into()).into()
}

/// An id family as a value. Documented on the re-export, `locksley::id`.
#[proc_macro]
pub fn id(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_id(input.into()).into()
}

/// Constructs a `js::Js` value. Documented on the re-export, `locksley::js`.
#[proc_macro]
pub fn js(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_js(input.into()).into()
}

/// Declares checked stubs of app JS functions. Documented on the re-export,
/// `locksley::js_stubs`.
#[proc_macro]
pub fn js_stubs(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    stubs::expand(input.into()).into()
}

/// `derive(Signals)`. Documented on the re-export, `locksley::Signals`.
#[proc_macro_derive(Signals, attributes(signals))]
pub fn derive_signals(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    signals::derive(input.into()).into()
}

/// The Datastar version of the attribute table, as a string literal: the value of
/// `locksley::datastar::VERSION`.
#[doc(hidden)]
#[proc_macro]
pub fn datastar_version(_input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let version = DATASTAR.version;
    quote!(#version).into()
}

/// `js!`: the block's checks (`#name` ids) and its value, or the diagnostics and an
/// error value whose kind is inferred from where the `js!` is used (a `Js<Stmts>` where a
/// statement is expected), so the diagnostics are the only errors.
fn expand_js(input: TokenStream) -> TokenStream {
    let call_site = Span::call_site();
    let js::ParsedJs {
        block,
        mut diagnostics,
    } = js::parse_tokens(input);
    if block.stmts.is_empty() && diagnostics.is_empty() {
        diagnostics.push(
            locksley_syntax::Diagnostic::new(call_site, "an empty `js!{}`")
                .help("write a value or statements"),
        );
    }
    diagnostics.extend(js::check(&block, js::JsMode::Standalone, "js!"));
    if !diagnostics.is_empty() {
        let errors: TokenStream = diagnostics
            .iter()
            .map(diagnostic::to_compile_error)
            .collect();
        return quote! {{
            #errors
            ::locksley::js::error()
        }};
    }
    let generator = js_gen::JsGenerator::new();
    let value = generator.block(&block, js::JsMode::Standalone);
    let checks = generator.checks.into_inner();
    quote! {{
        #checks
        #value
    }}
}

/// The check options of this build: Datastar rules with the `datastar` feature.
fn options() -> CheckOptions {
    CheckOptions {
        datastar: cfg!(feature = "datastar"),
    }
}

fn output_ident() -> Ident {
    Ident::new("__locksley_output", Span::mixed_site())
}

fn expand_html(input: TokenStream) -> TokenStream {
    expand_html_with(input, &options())
}

fn expand_html_with(input: TokenStream, options: &CheckOptions) -> TokenStream {
    let output_ident = output_ident();

    // Heuristic: the size of the resulting markup tends to correlate with the
    // code size of the template itself
    let size_hint = input.to_string().len();

    let (markups, diagnostics) = parse(input, options);

    let generate::Generated { output, checks } =
        generate::generate_maybe_string_literal(markups, output_ident.clone(), options);
    let expanded = match output {
        Ok(literal) => quote!(::locksley::Html::from_already_escaped_const(#literal)),
        Err(stmts) => quote! {
            let mut #output_ident = ::locksley::macro_private::output_new(#size_hint);
            #stmts
            ::locksley::macro_private::output_finish(#output_ident)
        },
    };

    quote! {{
        #diagnostics
        #checks
        #expanded
    }}
}

fn expand_html_lazy(input: TokenStream) -> TokenStream {
    expand_html_lazy_with(input, &options())
}

fn expand_html_lazy_with(input: TokenStream, options: &CheckOptions) -> TokenStream {
    let output_ident = output_ident();

    let (markups, diagnostics) = parse(input, options);

    let generate::Generated {
        output: stmts,
        checks,
    } = generate::generate(markups, output_ident.clone(), options);

    quote! {{
        #diagnostics
        #checks
        ::locksley::macro_private::html_lazy_new(
            move |mut #output_ident: &mut ::locksley::Output| { #stmts }
        )
    }}
}

/// Parses and checks the template. Returns the markups (with error nodes where parsing
/// failed) and the diagnostics (parse errors, then the errors of the semantic check) as
/// `compile_error!` tokens.
fn parse(input: TokenStream, options: &CheckOptions) -> (Markups<Element>, TokenStream) {
    let Parsed {
        template,
        mut diagnostics,
    } = parse_tokens(input);
    diagnostics.extend(check(&template, options));
    let diagnostics = diagnostics
        .iter()
        .map(diagnostic::to_compile_error)
        .collect();
    (template.markups, diagnostics)
}

/// `ids!`: per valid entry its doc comments, a doc line naming the id, and for a fixed id
/// `pub(crate) const NAME: ::locksley::Id<'static> = ::locksley::Id::new("name");` with
/// the constant spanned at the name (so `dead_code` points there). A family is a
/// `pub(crate) fn` (see [`family_fn`]). Errors come first as `compile_error!`s.
fn expand_ids(input: TokenStream) -> TokenStream {
    let (entries, diagnostics) = ids::parse_ids(input);
    let diagnostics: TokenStream = diagnostics
        .iter()
        .map(diagnostic::to_compile_error)
        .collect();
    let items = entries.into_iter().map(|entry| {
        let docs = &entry.docs;
        let separator = (!docs.is_empty()).then(|| quote!(#[doc = ""]));
        let doc = format!("`#{}`", entry.name);
        let item = match &entry.kind {
            IdKind::Fixed { const_name } => {
                let constant = Ident::new(const_name, entry.span);
                let name = &entry.name;
                quote_spanned! {entry.span=>
                    pub(crate) const #constant: ::locksley::Id<'static> = ::locksley::Id::new(#name);
                }
            }
            IdKind::Family(family) => family_fn(entry.span, family),
        };
        quote! {
            #(#docs)*
            #separator
            #[doc = #doc]
            #item
        }
    });
    quote! {
        #diagnostics
        #(#items)*
    }
}

/// The function of an id family, such as
///
/// ```text
/// pub(crate) fn user___access(part0: i64) -> ::locksley::Id<'static> {
///     ::locksley::macro_private::id_family(
///         &["user-", "-access"],
///         &[::locksley::IdPart::id_part(&part0)],
///     )
/// }
/// ```
///
/// The function is spanned at the entry (so `dead_code` points there) and the `IdPart`
/// call at the declared type, so a type that is not a part is reported at the declaration.
/// The name has `__` in it, which `non_snake_case` would report.
fn family_fn(span: Span, family: &ids::Family) -> TokenStream {
    let function = Ident::new(&family.fn_name, span);
    let pieces = &family.pieces;
    let mut params = Vec::new();
    let mut parts = Vec::new();
    for (index, ty) in family.holes.iter().enumerate() {
        let ty_span = syn::spanned::Spanned::span(ty);
        let param = Ident::new(&format!("part{index}"), ty_span);
        parts.push(quote_spanned! {ty_span=> ::locksley::IdPart::id_part(&#param)});
        params.push(quote!(#param: #ty));
    }
    quote_spanned! {span=>
        #[allow(non_snake_case)]
        pub(crate) fn #function(#(#params),*) -> ::locksley::Id<'static> {
            ::locksley::macro_private::id_family(&[#(#pieces),*], &[#(#parts),*])
        }
    }
}

/// `id!{task-(x)}`: the call of the family's function. A name without a
/// hole, or one that breaks a rule of a shape, is reported and expands to a placeholder
/// id, so the error is the only one.
fn expand_id(input: TokenStream) -> TokenStream {
    let (name, mut diagnostics) = parse_id_name(input);
    if let Some(name) = &name {
        diagnostics.extend(check_id_macro(name));
    }
    let errors: TokenStream = diagnostics
        .iter()
        .map(diagnostic::to_compile_error)
        .collect();
    let call = name.as_ref().and_then(family::call);
    match call {
        Some(call) if diagnostics.is_empty() => call,
        _ => quote! {{
            #errors
            ::locksley::macro_private::id_error()
        }},
    }
}

#[cfg(test)]
mod test {
    use super::*;

    /// Tokens from source text, for templates `quote!` cannot hold (`#name` interpolates).
    fn toks(source: &str) -> TokenStream {
        source.parse().expect("the test template lexes")
    }

    fn count(haystack: &str, needle: &str) -> usize {
        haystack.matches(needle).count()
    }

    #[test]
    fn static_template_is_a_constant() {
        let expanded = expand_html(quote!(p.greeting { "Hello, " b { "world" } "!" })).to_string();
        assert!(
            expanded.contains("from_already_escaped_const"),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#""<p class=\"greeting\">Hello, <b>world</b>!</p>""#),
            "{expanded}"
        );
        assert!(!expanded.contains("output_new"), "{expanded}");
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn dynamic_template_writes_to_an_output() {
        let expanded = expand_html(quote!(p { (name) })).to_string();
        assert!(expanded.contains("output_new"), "{expanded}");
        assert!(expanded.contains("render_to"), "{expanded}");
        assert!(expanded.contains("output_finish"), "{expanded}");
    }

    #[test]
    fn syntax_error_still_expands_the_splices() {
        // `a (name)=..` is a hard error; the elements around it still expand.
        let expanded = expand_html(quote! {
            p { (before) }
            a (name)="about:blank" {}
            p { (after) }
        })
        .to_string();
        assert_eq!(count(&expanded, "compile_error"), 1, "{expanded}");
        assert!(expanded.contains("before"), "{expanded}");
        assert!(expanded.contains("after"), "{expanded}");
        assert!(!expanded.contains("about:blank"), "{expanded}");
        assert!(expanded.contains("output_finish"), "{expanded}");
    }

    #[test]
    fn one_compile_error_per_diagnostic() {
        let expanded = expand_html(quote! {
            p { (before) }
            br /
            a (name)="x" {}
            42
        })
        .to_string();
        assert_eq!(count(&expanded, "compile_error"), 3, "{expanded}");
        assert!(expanded.contains("before"), "{expanded}");
    }

    #[test]
    fn help_lines_are_part_of_the_message() {
        let expanded = expand_html(quote!(br /)).to_string();
        assert!(
            expanded.contains(r"void elements must use `;`, not `/`\nhelp: change this to `;`"),
            "{expanded}"
        );
    }

    #[test]
    fn diagnostics_come_before_the_code() {
        let expanded = expand_html(quote!(if { (x) })).to_string();
        let error = expanded.find("compile_error").expect("a compile_error");
        let code = expanded.find("output_new").expect("the code");
        assert!(error < code, "{expanded}");
        assert!(expanded.contains("render_to"), "{expanded}");
    }

    #[test]
    fn static_template_with_classes_stays_a_constant() {
        let expanded = expand_html(toks(r#"p.list-pane #page-title { "Hi" }"#)).to_string();
        assert!(
            expanded.contains("from_already_escaped_const"),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#""<p class=\"list-pane\" id=\"page-title\">Hi</p>""#),
            "{expanded}"
        );
        assert!(
            expanded.contains(
                r#"const _ : () = :: locksley :: macro_private :: check_class (class :: LIST_PANE , "list-pane")"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#"check_id (id :: PAGE_TITLE , "page-title")"#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
        let check = expanded.find("check_class").expect("a check");
        let code = expanded
            .find("from_already_escaped_const")
            .expect("the code");
        assert!(check < code, "{expanded}");
        // No `extern crate locksley;` in the block: rustc would then name runtime types in
        // diagnostics by a path through the enclosing function (`avatar::locksley::Html`).
        assert!(!expanded.contains("extern crate"), "{expanded}");
    }

    #[test]
    fn quoted_and_spliced_names_are_not_checked() {
        let expanded = expand_html(toks(r#"p."Foo_bar".(dynamic) # "x" {}"#)).to_string();
        assert!(!expanded.contains("check_"), "{expanded}");
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn id_references() {
        let expanded = expand_html(toks(
            r#"
            label for=#new-title {}
            label for=# "other" {}
            a popovertarget=(menu) {}
            a commandfor=[note] {}
            a "for"=(free) {}
            "#,
        ))
        .to_string();
        assert!(
            expanded.contains(r#"check_id (id :: NEW_TITLE , "new-title")"#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "check_id"), 1, "{expanded}");
        assert!(
            expanded.contains(r#"<label for=\"new-title\">"#),
            "{expanded}"
        );
        assert!(expanded.contains(r#"<label for=\"other\">"#), "{expanded}");
        assert!(
            expanded.contains(":: locksley :: macro_private :: id_ref (menu)"),
            "{expanded}"
        );
        assert!(
            expanded.contains(":: locksley :: macro_private :: id_ref (inner_value)"),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "id_ref"), 2, "{expanded}");
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn static_id_list_stays_a_constant() {
        let expanded = expand_html(toks(
            r#"p aria-labelledby=(#title #sub-title # "x&y") { "Hi" }"#,
        ))
        .to_string();
        assert!(
            expanded.contains("from_already_escaped_const"),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#""<p aria-labelledby=\"title sub-title x&amp;y\">Hi</p>""#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "check_id"), 2, "{expanded}");
        assert!(
            expanded.contains(r#"check_id (id :: TITLE , "title")"#),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#"check_id (id :: SUB_TITLE , "sub-title")"#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn spliced_list_items_render_through_id_ref() {
        let expanded = expand_html(toks("p headers=(#(first) #col) { }")).to_string();
        assert!(
            expanded.contains(":: locksley :: macro_private :: id_ref (first)"),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#"push_already_escaped ("<p headers=\"")"#),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#"push_already_escaped (" col\"></p>")"#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "check_id"), 1, "{expanded}");
    }

    #[test]
    fn list_attribute_splices_use_the_list_helper() {
        let expanded = expand_html(toks(
            "p aria-labelledby=(ids) headers=[maybe] for=(one) { }",
        ))
        .to_string();
        assert!(
            expanded.contains(
                r#":: locksley :: macro_private :: id_ref_list (& mut __locksley_output , " aria-labelledby=\"" , & (ids))"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains(
                r#"if let Some (inner_value) = (maybe) { :: locksley :: macro_private :: id_ref_list (& mut __locksley_output , " headers=\"" , & (inner_value)) ; }"#
            ),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "id_ref_list"), 2, "{expanded}");
        assert!(
            expanded.contains(":: locksley :: macro_private :: id_ref (one)"),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    const DATASTAR: CheckOptions = CheckOptions { datastar: true };

    #[test]
    fn datastar_values_use_the_trait_helpers_only_with_the_option() {
        let template = r#"
            button data-on:click__debounce.300ms=(go) data-show=[maybe] {}
            input data-bind=(name) data-signals=(all) data-signals:open=(flag);
            html data-nonce=(nonce) data-preserve-attr="open" "data-on:x"=(free) {}
        "#;
        let on = expand_html_with(toks(template), &DATASTAR).to_string();
        assert!(
            on.contains(
                r#"push_already_escaped ("<button data-on:click__debounce.300ms=\"") ; :: locksley :: macro_private :: datastar_statement (& mut __locksley_output , & (go)) ;"#
            ),
            "{on}"
        );
        assert!(
            on.contains(
                r#"if let Some (inner_value) = (maybe) { __locksley_output . push_already_escaped (" data-show=\"") ; :: locksley :: macro_private :: datastar_condition (& mut __locksley_output , & (inner_value)) ;"#
            ),
            "{on}"
        );
        assert!(
            on.contains(":: locksley :: macro_private :: datastar_signal_name (& mut __locksley_output , & (name))"),
            "{on}"
        );
        assert!(
            on.contains(":: locksley :: macro_private :: datastar_signals (& mut __locksley_output , & (all))"),
            "{on}"
        );
        assert!(
            on.contains(":: locksley :: macro_private :: datastar_attr_value (& mut __locksley_output , & (flag))"),
            "{on}"
        );
        // `data-nonce` goes through `datastar_text` (`Display`, escaped); the literal on
        // `data-preserve-attr` stays static text.
        assert!(
            on.contains(":: locksley :: macro_private :: datastar_text (& mut __locksley_output , & (nonce))"),
            "{on}"
        );
        assert!(on.contains(r#"data-preserve-attr=\"open\""#), "{on}");
        assert_eq!(count(&on, "datastar_"), 6, "{on}");
        assert_eq!(count(&on, "compile_error"), 0, "{on}");

        let off = expand_html_with(toks(template), &CheckOptions::default()).to_string();
        assert_eq!(count(&off, "datastar_"), 0, "{off}");
        assert_eq!(count(&off, "compile_error"), 0, "{off}");
        assert!(
            off.contains("attr_text (& mut __locksley_output , & (go)"),
            "{off}"
        );
    }

    #[test]
    fn datastar_check_errors_only_with_the_option() {
        let template = r#"p data-txt=(x) data-show="$open" {}"#;
        let on = expand_html_with(toks(template), &DATASTAR).to_string();
        assert_eq!(count(&on, "compile_error"), 2, "{on}");
        let off = expand_html_with(toks(template), &CheckOptions::default()).to_string();
        assert_eq!(count(&off, "compile_error"), 0, "{off}");
        let lazy = expand_html_lazy_with(toks(template), &DATASTAR).to_string();
        assert_eq!(count(&lazy, "compile_error"), 2, "{lazy}");
    }

    #[test]
    fn check_errors_are_compile_errors_and_code_is_still_generated() {
        let expanded =
            expand_html(quote!(p.(class::LIST_PANE) id="x" class="y" { (name) })).to_string();
        assert_eq!(count(&expanded, "compile_error"), 2, "{expanded}");
        assert!(expanded.contains("class :: LIST_PANE"), "{expanded}");
        assert!(expanded.contains("render_to"), "{expanded}");
    }

    #[test]
    fn the_fix_of_misplaced_items_keeps_the_expansion() {
        for source in [
            r#"p title=(a) .b[c] hidden #d.(e) { (f) }"#,
            r#"input type="text" #row-(id) ."md:wide";"#,
        ] {
            let parsed = locksley_syntax::parse_str(source).expect("lexes");
            let fix = locksley_syntax::check::check(&parsed.template, &CheckOptions::default())
                .into_iter()
                .find_map(|diagnostic| diagnostic.fix)
                .expect("a fix");
            let mut fixed = source.to_owned();
            fixed.replace_range(fix.range, &fix.replacement);
            let expanded = expand_html(toks(&fixed)).to_string();
            assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
            let original = expand_html(toks(source)).to_string();
            assert_eq!(count(&original, "compile_error"), 1, "{original}");
            // Without the error in front, the two are the same.
            let template = expanded.trim_start_matches('{').trim_start();
            assert!(original.ends_with(template), "{original}\n{expanded}");
        }
    }

    #[test]
    fn lazy_template_checks_are_outside_the_closure() {
        let expanded = expand_html_lazy(quote!(p.x { (name) })).to_string();
        let check = expanded.find("check_class").expect("a check");
        let closure = expanded.find("html_lazy_new").expect("the closure");
        assert!(check < closure, "{expanded}");
    }

    #[test]
    fn ids_expansion() {
        let expanded = expand_ids(quote! {
            /// The heading.
            page-title,
            composer
        })
        .to_string();
        assert!(
            expanded.contains(
                r#"# [doc = r" The heading."] # [doc = ""] # [doc = "`#page-title`"] pub (crate) const PAGE_TITLE : :: locksley :: Id < 'static > = :: locksley :: Id :: new ("page-title") ;"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains(
                r#"# [doc = "`#composer`"] pub (crate) const COMPOSER : :: locksley :: Id < 'static > = :: locksley :: Id :: new ("composer") ;"#
            ),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn ids_errors() {
        let expanded = expand_ids(quote!(a, a, Bad, "q", b)).to_string();
        assert_eq!(count(&expanded, "compile_error"), 3, "{expanded}");
        assert_eq!(count(&expanded, "pub (crate) const"), 2, "{expanded}");
    }

    #[test]
    fn families_in_an_element_id() {
        let expanded = expand_html(toks(
            "div #task-(task) .trow { a #user-(user.id)-access { } b #row-(level.key())-(1) { } }",
        ))
        .to_string();
        assert!(
            expanded.contains(
                "render_to ! (& (:: locksley :: macro_private :: family_id (id :: task__ (task)))"
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains("id :: user___access (user . id)"),
            "{expanded}"
        );
        assert!(
            expanded.contains("id :: row____ (level . key () , 1)"),
            "{expanded}"
        );
        // A family is not a constant: no `check_id`, and the template is dynamic.
        assert_eq!(count(&expanded, "check_id"), 0, "{expanded}");
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
        assert!(
            expanded.contains(r#"<div class=\"trow\" id=\""#),
            "{expanded}"
        );
    }

    #[test]
    fn families_in_id_references() {
        let expanded = expand_html(toks(
            "label for=#row-link-(task) { } p aria-describedby=(#hint #theme-desc-(key)) { }",
        ))
        .to_string();
        assert!(
            expanded.contains("render_to ! (& (:: locksley :: macro_private :: family_id (id :: row_link__ (task)))"),
            "{expanded}"
        );
        assert!(expanded.contains("id :: theme_desc__ (key)"), "{expanded}");
        // The fixed item of the list is still checked.
        assert_eq!(count(&expanded, "check_id"), 1, "{expanded}");
        assert!(
            expanded.contains(r#"check_id (id :: HINT , "hint")"#),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn the_family_call_is_spanned_at_the_first_fragment() {
        // The call resolves where the template is written, like the constants.
        let expanded = expand_html(toks("div #task-(a) { }")).to_string();
        assert!(expanded.contains("id :: task__ (a)"), "{expanded}");
    }

    #[test]
    fn element_id_splices_go_through_id_value() {
        let expanded = expand_html(toks("div #(some_id) { }")).to_string();
        assert!(
            expanded
                .contains("attr_text (& mut __locksley_output , :: locksley :: macro_private :: id_value (& (some_id))"),
            "{expanded}"
        );
        // The block form is unchanged.
        let expanded = expand_html(toks(r#"div #{ "x" (y) } { }"#)).to_string();
        assert_eq!(count(&expanded, "id_value"), 0, "{expanded}");
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn family_errors_expand_to_nothing_but_the_error() {
        let expanded = expand_html(toks("div #task-() { }")).to_string();
        assert_eq!(count(&expanded, "compile_error"), 1, "{expanded}");
        assert_eq!(count(&expanded, "task__"), 0, "{expanded}");
        let expanded = expand_html(toks(r#"div # "task"-(1) { }"#)).to_string();
        assert_eq!(count(&expanded, "compile_error"), 1, "{expanded}");
    }

    #[test]
    fn js_families() {
        let expanded = js("#user-(u)-access");
        assert!(
            expanded.contains(":: locksley :: js :: id (& (:: locksley :: macro_private :: family_id (id :: user___access (u))))"),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "check_id"), 0, "{expanded}");
        let expanded = js("@focusId(#row-(level)-(task))");
        assert!(
            expanded.contains("id :: row____ (level , task)"),
            "{expanded}"
        );
        assert_eq!(count(&js("#task-() == $a"), "compile_error"), 1);
    }

    #[test]
    fn ids_family_expansion() {
        let expanded = expand_ids(toks(
            "/// A task row.\n task-(i64), user-(i64)-access, row-(&'static str)-(i64), page-title",
        ))
        .to_string();
        assert!(
            expanded.contains(
                r#"# [doc = " A task row."] # [doc = ""] # [doc = "`#task-(i64)`"] # [allow (non_snake_case)] pub (crate) fn task__ (part0 : i64) -> :: locksley :: Id < 'static > { :: locksley :: macro_private :: id_family (& ["task-" , ""] , & [:: locksley :: IdPart :: id_part (& part0)]) }"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains(
                r#"pub (crate) fn user___access (part0 : i64) -> :: locksley :: Id < 'static > { :: locksley :: macro_private :: id_family (& ["user-" , "-access"] , & [:: locksley :: IdPart :: id_part (& part0)]) }"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains(r#"# [doc = "`#row-(&'static str)-(i64)`"]"#),
            "{expanded}"
        );
        assert!(
            expanded.contains(
                r#"pub (crate) fn row____ (part0 : & 'static str , part1 : i64) -> :: locksley :: Id < 'static > { :: locksley :: macro_private :: id_family (& ["row-" , "-" , ""] , & [:: locksley :: IdPart :: id_part (& part0) , :: locksley :: IdPart :: id_part (& part1)]) }"#
            ),
            "{expanded}"
        );
        assert!(
            expanded.contains("pub (crate) const PAGE_TITLE"),
            "{expanded}"
        );
        assert_eq!(count(&expanded, "compile_error"), 0, "{expanded}");
    }

    #[test]
    fn ids_family_errors() {
        let expanded = expand_ids(toks(
            "task-(), task-(i64), task-(u8), a-(i64)-(i64)-(i64)-(i64)-(i64)",
        ))
        .to_string();
        assert_eq!(count(&expanded, "compile_error"), 3, "{expanded}");
        assert_eq!(count(&expanded, "pub (crate) fn"), 1, "{expanded}");
    }

    #[test]
    fn id_macro() {
        let expanded = expand_id(toks("row-link-(row)")).to_string();
        assert_eq!(
            expanded,
            ":: locksley :: macro_private :: family_id (id :: row_link__ (row))"
        );
        let expanded = expand_id(toks("row-(level.key())-(task)")).to_string();
        assert_eq!(
            expanded,
            ":: locksley :: macro_private :: family_id (id :: row____ (level . key () , task))"
        );
    }

    #[test]
    fn id_macro_errors() {
        // A fixed id is its constant.
        let expanded = expand_id(toks("page-title")).to_string();
        assert_eq!(count(&expanded, "compile_error"), 1, "{expanded}");
        assert!(expanded.contains("write `id::PAGE_TITLE`"), "{expanded}");
        assert!(expanded.contains("id_error"), "{expanded}");
        for input in ["task-()", "# \"x\"", "task-(1) extra", "", "Task-(1)"] {
            let expanded = expand_id(toks(input)).to_string();
            assert!(
                count(&expanded, "compile_error") >= 1,
                "{input}: {expanded}"
            );
            assert!(expanded.contains("id_error"), "{input}: {expanded}");
        }
    }

    #[test]
    fn lazy_template_expands_to_a_closure() {
        let expanded = expand_html_lazy(quote!(p { (name) })).to_string();
        assert!(expanded.contains("html_lazy_new"), "{expanded}");
        assert!(expanded.contains("render_to"), "{expanded}");
    }

    /// The expansion of a standalone `js!`, whitespace as `TokenStream::to_string`
    /// writes it.
    fn js(source: &str) -> String {
        expand_js(toks(source)).to_string()
    }

    /// One expansion per grammar rule.
    #[test]
    fn js_expansion_per_rule() {
        let cases: Vec<(&str, String)> = vec![
            // A signal.
            ("$pop", ":: locksley :: js :: signal (& signal :: pop)".to_owned()),
            // A signal value.
            ("$(s)", ":: locksley :: js :: signal (& (s))".to_owned()),
            // A string literal: JSON, fixed text.
            (r#""x""#, r#":: locksley :: js :: lit_str ("x")"#.to_owned()),
            // Numbers, booleans, null: typed values, never text.
            ("1_000", ":: locksley :: js :: lit_int (1000)".to_owned()),
            ("1.5", ":: locksley :: js :: lit_float (1.5)".to_owned()),
            ("true", ":: locksley :: js :: lit_bool (true)".to_owned()),
            ("null", ":: locksley :: js :: null ()".to_owned()),
            // `==` and `!=`; the other comparisons.
            (
                "$a == b",
                ":: locksley :: js :: eq (:: locksley :: js :: signal (& signal :: a) , :: locksley :: js :: rust (& (b)))".to_owned(),
            ),
            ("$a != b", ":: locksley :: js :: ne (".to_owned()),
            ("$a < 1", ":: locksley :: js :: lt (".to_owned()),
            ("$a > 1", ":: locksley :: js :: gt (".to_owned()),
            ("$a <= 1", ":: locksley :: js :: le (".to_owned()),
            ("$a >= 1", ":: locksley :: js :: ge (".to_owned()),
            // `&&`, `||`, `!`.
            (
                "$a && !$b || $c",
                ":: locksley :: js :: or (:: locksley :: js :: and (:: locksley :: js :: signal (& signal :: a) , :: locksley :: js :: not (:: locksley :: js :: signal (& signal :: b))) , :: locksley :: js :: signal (& signal :: c))".to_owned(),
            ),
            // `? :`.
            (
                "$a ? b : c",
                ":: locksley :: js :: cond (:: locksley :: js :: signal (& signal :: a) , :: locksley :: js :: rust (& (b)) , :: locksley :: js :: rust (& (c)))".to_owned(),
            ),
            // Rust values: a chain and a splice.
            ("person.id.0", ":: locksley :: js :: rust (& (person . id . 0))".to_owned()),
            ("(a + 1)", ":: locksley :: js :: rust (& (a + 1))".to_owned()),
            // An assignment.
            (
                "$a = 1",
":: locksley :: js :: assign (& signal :: a , :: locksley :: js :: lit_int (1))".to_owned(),
            ),
            // Statements: `;`, a Rust value as a statement.
            (
                "x; $a = 1",
                ":: locksley :: js :: seq ([:: locksley :: js :: stmt (& (x)) , :: locksley :: js :: assign (".to_owned(),
            ),
            // `if` and `else`.
            (
                "if $a { x }",
                ":: locksley :: js :: if_ (:: locksley :: js :: signal (& signal :: a) , :: locksley :: js :: stmt (& (x)))".to_owned(),
            ),
            (
                "if $a { x } else if $b { y } else { z }",
                ":: locksley :: js :: if_else (:: locksley :: js :: signal (& signal :: a) , :: locksley :: js :: stmt (& (x)) , :: locksley :: js :: if_else (:: locksley :: js :: signal (& signal :: b) , :: locksley :: js :: stmt (& (y)) , :: locksley :: js :: stmt (& (z))))".to_owned(),
            ),
            // `evt` and `el` members: the runtime function of the member's name.
            ("evt.key", ":: locksley :: js :: evt :: key ()".to_owned()),
            (
                "evt.clientX",
                ":: locksley :: js :: evt :: clientX ()".to_owned(),
            ),
            (
                "evt.preventDefault()",
                ":: locksley :: js :: evt :: preventDefault ()".to_owned(),
            ),
            ("el.focus()", ":: locksley :: js :: el :: focus ()".to_owned()),
            // String members.
            ("$s.trim()", ":: locksley :: js :: string :: trim (:: locksley :: js :: signal (& signal :: s))".to_owned()),
            ("$s.length", ":: locksley :: js :: string :: length (".to_owned()),
            (
                r#"$s.startsWith("x")"#,
                r#":: locksley :: js :: string :: startsWith (:: locksley :: js :: signal (& signal :: s) , :: locksley :: js :: lit_str ("x"))"#.to_owned(),
            ),
            // Ids: a checked name and a splice.
            (
                "#notif-bell",
                r#"const _ : () = :: locksley :: macro_private :: check_id (id :: NOTIF_BELL , "notif-bell") ; :: locksley :: js :: lit_str ("notif-bell")"#.to_owned(),
            ),
            ("#(x)", ":: locksley :: js :: id (& (x))".to_owned()),
            // Backend actions.
            (
                "@post(TaskStatus { id })",
                r#":: locksley :: js :: backend (:: locksley :: js :: Action :: Post , :: locksley :: macro_private :: look_through (& (TaskStatus { id })) . route_or_written () , :: locksley :: js :: Options :: new (:: locksley :: js :: Send :: All))"#.to_owned(),
            ),
            (
                "@get(Panel, signals = none)",
                r#":: locksley :: js :: backend (:: locksley :: js :: Action :: Get , :: locksley :: macro_private :: look_through (& (Panel)) . route_or_written () , :: locksley :: js :: Options :: new (:: locksley :: js :: Send :: None))"#.to_owned(),
            ),
            (
                "@get(Panel, signals = [$a, $(x)])",
                ":: locksley :: js :: Send :: signals ([:: locksley :: js :: signal_name (& signal :: a) , :: locksley :: js :: signal_name (& (x))]))".to_owned(),
            ),
            (
                "@post(Panel, form, retry = never)",
                ":: locksley :: js :: Options :: new (:: locksley :: js :: Send :: Form (:: core :: option :: Option :: None)) . retry (:: locksley :: js :: Retry :: Never))".to_owned(),
            ),
            // One order, whatever the template's.
            (
                "@post(Panel, retryInterval = 5, retry = auto, requestCancellation = cleanup, openWhenHidden = $a)",
                ":: locksley :: js :: Send :: All) . open_when_hidden (:: locksley :: js :: signal (& signal :: a)) . request_cancellation (:: locksley :: js :: Cancellation :: Cleanup) . retry_interval (:: locksley :: js :: lit_int (5)))".to_owned(),
            ),
            (
                "@post(Panel, payload = { a: $a, \"b\": { c: 1 } }, headers = { \"X-A\": x })",
                r#":: locksley :: js :: Send :: Payload (:: locksley :: js :: object ([("a" , :: locksley :: js :: payload (:: locksley :: js :: signal (& signal :: a))) , ("b" , :: locksley :: js :: object ([("c" , :: locksley :: js :: payload (:: locksley :: js :: lit_int (1)))]))]))) . headers (:: locksley :: js :: object ([("X-A" , :: locksley :: js :: header (:: locksley :: js :: rust (& (x))))])))"#.to_owned(),
            ),
            (
                "@post(Panel, form = #(x))",
                ":: locksley :: js :: Send :: Form (:: core :: option :: Option :: Some (:: locksley :: js :: form_id (& (x))))".to_owned(),
            ),
            // App functions.
            (
                "@menuLeft($x)",
                ":: locksley :: js :: call (action :: menuLeft (:: locksley :: js :: signal (& signal :: x)))".to_owned(),
            ),
        ];
        for (source, expected) in cases {
            let expanded = js(source);
            assert!(
                expanded.contains(&expected),
                "{source}\n{expected}\n{expanded}"
            );
            assert_eq!(count(&expanded, "compile_error"), 0, "{source}: {expanded}");
        }
    }

    #[test]
    fn js_errors_expand_to_an_error_value() {
        let expanded = js("$a + 1");
        assert_eq!(count(&expanded, "compile_error"), 1, "{expanded}");
        assert!(
            expanded.contains(":: locksley :: js :: error ()"),
            "{expanded}"
        );
        let expanded = js("");
        assert!(expanded.contains("an empty `js!{}`"), "{expanded}");
    }

    #[test]
    fn js_in_html_uses_the_attribute_helper_and_mode() {
        let template = r#"
            button data-on:click=js!{ x } data-show=js!{ $a } data-text=js!{ $t }
                data-attr:title=js!{ $t } data-attr:aria-pressed=js!{ $a } { }
            input data-bind=$title;
        "#;
        let on = expand_html_with(toks(template), &DATASTAR).to_string();
        for expected in [
            // A Rust value in a statement attribute must be a statement.
            ":: locksley :: macro_private :: datastar_statement (& mut __locksley_output , & (:: locksley :: js :: stmt (& (x))))",
            ":: locksley :: macro_private :: datastar_condition (& mut __locksley_output , & (:: locksley :: js :: signal (& signal :: a)))",
            ":: locksley :: macro_private :: datastar_text_value (& mut __locksley_output , & (:: locksley :: js :: signal (& signal :: t)))",
            ":: locksley :: macro_private :: datastar_attr_value (& mut __locksley_output , & (:: locksley :: js :: signal (& signal :: t)))",
            ":: locksley :: macro_private :: datastar_aria (& mut __locksley_output , & (:: locksley :: js :: signal (& signal :: a)))",
            r#"const _ : () = :: locksley :: macro_private :: check_signal (& signal :: title , "title") ;"#,
            r#"<input data-bind=\"title\">"#,
        ] {
            assert!(on.contains(expected), "{expected}\n{on}");
        }
        assert_eq!(count(&on, "compile_error"), 0, "{on}");
        // Without the option: errors, and no code for the values.
        let off = expand_html_with(toks(template), &CheckOptions::default()).to_string();
        assert_eq!(count(&off, "compile_error"), 6, "{off}");
        assert!(!off.contains(":: locksley :: js ::"), "{off}");
    }
}
