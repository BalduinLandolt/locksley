//! `derive(Signals)`: typed signal constants, `Display` as JSON, the `Signals` marker;
//! with `#[signals(patch)]` compile-time checks against the declared signals instead of
//! constants.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{quote, quote_spanned};
use syn::{
    Attribute, Data, DeriveInput, Error, Fields, Ident, Visibility, ext::IdentExt, spanned::Spanned,
};

/// The struct-level options.
#[derive(Default)]
struct Options {
    patch: bool,
    module: Option<Ident>,
}

/// One field: its name (without `r#`), the identifier, its type and whether only the
/// server reads it.
struct Field {
    name: String,
    ident: Ident,
    ty: syn::Type,
    server: bool,
}

pub(crate) fn derive(input: TokenStream) -> TokenStream {
    match syn::parse2::<DeriveInput>(input) {
        Ok(input) => expand(&input),
        Err(error) => error.to_compile_error(),
    }
}

/// Collects errors, so all of them are reported at once.
#[derive(Default)]
struct Errors(Option<Error>);

impl Errors {
    fn push(&mut self, error: Error) {
        match &mut self.0 {
            Some(errors) => errors.combine(error),
            None => self.0 = Some(error),
        }
    }
}

/// JavaScript's reserved words (and the literals): not signal names. Rust keywords are
/// only possible as raw identifiers (`r#type`), which are rejected as well.
const JS_RESERVED: &[&str] = &[
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

fn expand(input: &DeriveInput) -> TokenStream {
    let mut errors = Errors::default();
    let options = struct_options(&input.attrs, &mut errors);
    serde_shape(&input.attrs, &mut errors);

    if !input.generics.params.is_empty() {
        errors.push(Error::new(
            input.generics.span(),
            "`derive(Signals)` does not support generic structs\nhelp: use owned field types \
             (`String`) or `&'static str`",
        ));
    }

    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(named) => named
                .named
                .iter()
                .filter_map(|field| {
                    let ident = field.ident.clone()?;
                    let name = ident.unraw().to_string();
                    if ident.to_string().starts_with("r#") || JS_RESERVED.contains(&name.as_str()) {
                        errors.push(Error::new(
                            ident.span(),
                            format!(
                                "`{name}` is a reserved word and cannot be a signal name\n\
                                 help: rename the field (signal names are the field names, \
                                 written `${name}` in `js!`)"
                            ),
                        ));
                        return None;
                    }
                    serde_shape(&field.attrs, &mut errors);
                    let server = field_server(&field.attrs, &mut errors);
                    if server && options.patch {
                        errors.push(Error::new(
                            ident.span(),
                            "`#[signals(server)]` is for declaring structs, not patches",
                        ));
                    }
                    if server && name.starts_with('_') {
                        errors.push(Error::new(
                            ident.span(),
                            format!(
                                "`#[signals(server)]` on a local signal: Datastar never sends \
                                 `{name}` to the server\nhelp: remove `#[signals(server)]`, or \
                                 the leading `_` if the server reads it"
                            ),
                        ));
                    }
                    if name.contains("__") {
                        errors.push(Error::new(
                            ident.span(),
                            format!(
                                "signal names cannot contain `__`: `{name}`\nhelp: Datastar \
                                 reads `__` as the start of a modifier"
                            ),
                        ));
                    }
                    if name.starts_with(|c: char| c.is_ascii_digit()) {
                        errors.push(Error::new(
                            ident.span(),
                            format!("signal names cannot start with a digit: `{name}`"),
                        ));
                    }
                    Some(Field {
                        name,
                        ident,
                        ty: field.ty.clone(),
                        server,
                    })
                })
                .collect(),
            _ => {
                errors.push(Error::new(
                    input.ident.span(),
                    "`derive(Signals)` needs a struct with named fields: the field names are \
                     the signal names",
                ));
                Vec::new()
            }
        },
        _ => {
            errors.push(Error::new(
                input.ident.span(),
                "`derive(Signals)` needs a struct with named fields",
            ));
            Vec::new()
        }
    };

    if let Some(errors) = errors.0 {
        return errors.to_compile_error();
    }

    let ident = &input.ident;
    let display = display(ident, &fields);
    let marker = quote! {
        impl ::locksley::datastar::Signals for #ident {}
    };
    let declarations = if options.patch {
        patch_checks(&fields)
    } else {
        module(input, &options, &fields)
    };
    quote! {
        #declarations
        #display
        #marker
    }
}

/// `impl Display`: the JSON object, field by field.
fn display(ident: &Ident, fields: &[Field]) -> TokenStream {
    let writes = fields.iter().enumerate().map(|(index, field)| {
        let prefix = format!("{}\"{}\":", if index == 0 { "{" } else { "," }, field.name);
        let field_ident = &field.ident;
        quote! {
            (&::locksley::js::FieldValue(&self.#field_ident)).write_field(f, #prefix)?;
        }
    });
    let end = if fields.is_empty() { "{}" } else { "}" };
    quote! {
        /// The signals as a JSON object (strings with `;` as `\u003b`), for
        /// `data-signals` and SSE patches.
        impl ::core::fmt::Display for #ident {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                #[allow(unused_imports)]
                use ::locksley::js::{WriteField as _, WriteNothing as _};
                #(#writes)*
                f.write_str(#end)
            }
        }
    }
}

/// The module of typed constants.
fn module(input: &DeriveInput, options: &Options, fields: &[Field]) -> TokenStream {
    let ident = &input.ident;
    let module = options
        .module
        .clone()
        .unwrap_or_else(|| Ident::new(&snake_case(&ident.to_string()), ident.span()));
    let (module_vis, item_vis) = visibilities(&input.vis);
    let doc = format!("The signals of `{ident}` (`derive(Signals)`), for `js!`.");
    let helpers = local_helpers(fields);
    let constants = fields.iter().zip(&helpers).map(|(field, helper)| {
        let name_span = field.ident.span();
        let constant = Ident::new(&field.name, name_span);
        let name = &field.name;
        let ty = &field.ty;
        let ty_span = ty.span();
        let kind = quote_spanned!(ty_span=> <#ty as ::locksley::js::SignalType>::Kind);
        let allow = field.server.then(|| quote!(#[allow(dead_code)]));
        let doc = format!("`${name}`");
        // rustc does not report unused items whose names start with `_`, but still
        // computes their liveness: the helper, used only by the constant, is reported
        // when the constant is unused. Pinned by `signals-unused-local.rs`.
        let (helper_item, value) = match helper {
            Some(helper) => {
                let helper = Ident::new(helper, name_span);
                let helper_doc = format!("The name of `${name}`: unused when the signal is.");
                (
                    Some(quote_spanned! {name_span=>
                        #[doc = #helper_doc]
                        const #helper: &::core::primitive::str = #name;
                    }),
                    quote!(#helper),
                )
            }
            None => (None, quote!(#name)),
        };
        quote_spanned! {ty_span=>
            #helper_item
            #[doc = #doc]
            #allow
            #item_vis const #constant: ::locksley::js::Signal<#kind> =
                ::locksley::js::Signal::new(#value);
        }
    });
    quote! {
        #[doc = #doc]
        #[allow(non_upper_case_globals)]
        #module_vis mod #module {
            #[allow(unused_imports)]
            use super::*;

            #(#constants)*
        }
    }
}

/// The name of each local field's helper constant (`_menu_x` -> `local_signal_menu_x`),
/// `None` for the other fields. A name another field's constant or an earlier helper
/// already has gets `_` appended until it is free.
fn local_helpers(fields: &[Field]) -> Vec<Option<String>> {
    let mut taken: Vec<String> = fields.iter().map(|field| field.name.clone()).collect();
    fields
        .iter()
        .map(|field| {
            let rest = field.name.strip_prefix('_')?;
            let mut helper = format!("local_signal_{rest}");
            while taken.contains(&helper) {
                helper.push('_');
            }
            taken.push(helper.clone());
            Some(helper)
        })
        .collect()
}

/// The checks of a patch struct: each field against `signal::<field>`.
fn patch_checks(fields: &[Field]) -> TokenStream {
    let checks = fields.iter().map(|field| {
        let name_span = field.ident.span();
        let module = Ident::new("signal", name_span);
        let constant = Ident::new(&field.name, name_span);
        let ty = &field.ty;
        let ty_span = ty.span();
        let ty = quote_spanned!(ty_span=> #ty);
        quote_spanned! {ty_span=>
            ::locksley::js::patch_field::<#ty, _>(&#module::#constant);
        }
    });
    quote! {
        const _: () = {
            #(#checks)*
        };
    }
}

/// The visibility of the module and of its constants: the module gets the struct's;
/// its items reach as far (one level more of `super`).
fn visibilities(vis: &Visibility) -> (TokenStream, TokenStream) {
    match vis {
        Visibility::Public(_) => (quote!(pub), quote!(pub)),
        Visibility::Inherited => (quote!(), quote!(pub(super))),
        Visibility::Restricted(restricted) => {
            let path = &restricted.path;
            let first = path
                .segments
                .first()
                .map(|segment| segment.ident.to_string());
            match first.as_deref() {
                Some("crate") => (quote!(#vis), quote!(#vis)),
                Some("self") if path.segments.len() == 1 => (quote!(), quote!(pub(super))),
                _ => (quote!(#vis), quote!(pub(in super::#path))),
            }
        }
    }
}

/// `ListSignals` -> `list_signals`.
fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let previous = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1);
            let boundary = previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
                || (previous.is_some_and(|p| p.is_ascii_uppercase())
                    && next.is_some_and(char::is_ascii_lowercase));
            if boundary {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// `#[signals(patch)]`, `#[signals(module = name)]`.
fn struct_options(attrs: &[Attribute], errors: &mut Errors) -> Options {
    let mut options = Options::default();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("signals")) {
        let result = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("patch") {
                options.patch = true;
                Ok(())
            } else if meta.path.is_ident("module") {
                let value = meta.value()?;
                options.module = Some(value.call(Ident::parse_any)?);
                Ok(())
            } else if meta.path.is_ident("server") {
                Err(meta.error("`#[signals(server)]` goes on a field"))
            } else {
                Err(meta.error(
                    "unknown option: `derive(Signals)` takes `#[signals(patch)]` and \
                     `#[signals(module = name)]` on the struct, `#[signals(server)]` on a field",
                ))
            }
        });
        if let Err(error) = result {
            errors.push(error);
        }
    }
    if options.patch && options.module.is_some() {
        errors.push(Error::new(
            Span::call_site(),
            "a patch declares no module: drop `module = ..`",
        ));
    }
    options
}

/// `#[signals(server)]` on a field.
fn field_server(attrs: &[Attribute], errors: &mut Errors) -> bool {
    let mut server = false;
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("signals")) {
        let result = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("server") {
                server = true;
                Ok(())
            } else {
                Err(meta.error(
                    "unknown option: a field takes `#[signals(server)]` (only the server reads it)",
                ))
            }
        });
        if let Err(error) = result {
            errors.push(error);
        }
    }
    server
}

/// `#[serde(rename ..)]` and the other serde options that change the serialised shape
/// (`skip`, `flatten`, `with`, ...): the signals sent would differ from the declared ones.
fn serde_shape(attrs: &[Attribute], errors: &mut Errors) {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let Ok(list) = attr.meta.require_list() else {
            continue;
        };
        for tree in list.tokens.clone() {
            let TokenTree::Ident(ident) = tree else {
                continue;
            };
            let message = match ident.to_string().as_str() {
                "rename" | "rename_all" | "rename_all_fields" => format!(
                    "`derive(Signals)`: `#[serde({ident} ..)]` would make the signal name \
                     differ from the field name\nhelp: signal names are the field names; \
                     rename the field instead"
                ),
                // `default` and the deserialising options do not change what is sent.
                "skip"
                | "skip_serializing"
                | "skip_serializing_if"
                | "flatten"
                | "with"
                | "serialize_with"
                | "getter"
                | "into"
                | "transparent"
                | "tag"
                | "untagged"
                | "content" => format!(
                    "`derive(Signals)`: `#[serde({ident} ..)]` would make the serialised \
                     signals differ from the declared ones (`Display` writes every field as \
                     it is)\nhelp: keep the signals struct plain: one field per signal, \
                     serialised as it is"
                ),
                _ => continue,
            };
            errors.push(Error::new(ident.span(), message));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_case_names() {
        assert_eq!(snake_case("ListSignals"), "list_signals");
        assert_eq!(snake_case("ThemeSignals"), "theme_signals");
        assert_eq!(snake_case("HTTPSignals"), "http_signals");
        assert_eq!(snake_case("Page2Signals"), "page2_signals");
        assert_eq!(snake_case("A"), "a");
    }

    #[test]
    fn expansion() {
        let expanded = derive(quote! {
            pub(crate) struct ListSignals {
                #[signals(server)]
                pub(crate) page_list: i64,
                pub(crate) pop: String,
            }
        })
        .to_string();
        for expected in [
            "pub (crate) mod list_signals",
            "# [allow (dead_code)] pub (crate) const page_list : :: locksley :: js :: Signal < < i64 as :: locksley :: js :: SignalType > :: Kind > = :: locksley :: js :: Signal :: new (\"page_list\") ;",
            "pub (crate) const pop : :: locksley :: js :: Signal < < String as :: locksley :: js :: SignalType > :: Kind > = :: locksley :: js :: Signal :: new (\"pop\") ;",
            "(& :: locksley :: js :: FieldValue (& self . page_list)) . write_field (f , \"{\\\"page_list\\\":\") ?",
            "(& :: locksley :: js :: FieldValue (& self . pop)) . write_field (f , \",\\\"pop\\\":\") ?",
            "impl :: locksley :: datastar :: Signals for ListSignals { }",
        ] {
            assert!(expanded.contains(expected), "{expected}\n{expanded}");
        }
        assert_eq!(
            expanded.matches("allow (dead_code)").count(),
            1,
            "{expanded}"
        );
    }

    #[test]
    fn local_signal_helpers() {
        let expanded = derive(quote! {
            pub(crate) struct S {
                _menu_x: i64,
                local_signal_menu_x: i64,
                _menu_x_: i64,
            }
        })
        .to_string();
        for expected in [
            "# [doc = \"The name of `$_menu_x`: unused when the signal is.\"] const local_signal_menu_x_ : & :: core :: primitive :: str = \"_menu_x\" ;",
            "Signal :: new (local_signal_menu_x_) ;",
            "# [doc = \"The name of `$_menu_x_`: unused when the signal is.\"] const local_signal_menu_x__ : & :: core :: primitive :: str = \"_menu_x_\" ;",
            "Signal :: new (local_signal_menu_x__) ;",
            "Signal :: new (\"local_signal_menu_x\") ;",
        ] {
            assert!(expanded.contains(expected), "{expected}\n{expanded}");
        }
    }

    #[test]
    fn patch_expansion() {
        let expanded = derive(quote! {
            #[signals(patch)]
            struct PopPatch {
                pop: &'static str,
            }
        })
        .to_string();
        assert!(
            expanded.contains(
                "const _ : () = { :: locksley :: js :: patch_field :: < & 'static str , _ > (& signal :: pop) ; } ;"
            ),
            "{expanded}"
        );
        assert!(!expanded.contains("mod "), "{expanded}");
    }

    #[test]
    fn private_struct_constants_reach_the_parent() {
        let expanded = derive(quote!(
            struct S {
                a: bool,
            }
        ))
        .to_string();
        assert!(expanded.contains("mod s {"), "{expanded}");
        assert!(expanded.contains("pub (super) const a"), "{expanded}");
    }

    #[test]
    fn local_signal_helpers_in_private_and_renamed_modules() {
        for input in [
            quote!(
                struct S {
                    _a: bool,
                }
            ),
            quote!(
                #[signals(module = page)]
                pub(crate) struct S {
                    _a: bool,
                }
            ),
        ] {
            let expanded = derive(input).to_string();
            assert!(
                expanded.contains(
                    "\"] const local_signal_a : & :: core :: primitive :: str = \"_a\" ;"
                ),
                "{expanded}"
            );
            assert!(
                expanded.contains("Signal :: new (local_signal_a) ;"),
                "{expanded}"
            );
        }
    }

    #[test]
    fn errors() {
        for (input, expected) in [
            (
                quote!(
                    struct S(bool);
                ),
                "needs a struct with named fields",
            ),
            (
                quote!(
                    struct S<T> {
                        a: T,
                    }
                ),
                "does not support generic structs",
            ),
            (
                quote!(
                    #[serde(rename_all = "camelCase")]
                    struct S {
                        a: bool,
                    }
                ),
                "`#[serde(rename_all ..)]`",
            ),
            (
                quote!(
                    struct S {
                        #[serde(rename = "b")]
                        a: bool,
                    }
                ),
                "`#[serde(rename ..)]`",
            ),
            (
                quote!(
                    struct S {
                        a__b: bool,
                    }
                ),
                "signal names cannot contain `__`: `a__b`",
            ),
            (
                quote!(
                    #[signals(patch)]
                    struct S {
                        #[signals(server)]
                        a: bool,
                    }
                ),
                "not patches",
            ),
            (
                quote!(
                    struct S {
                        #[signals(server)]
                        _a: bool,
                    }
                ),
                "`#[signals(server)]` on a local signal",
            ),
            (
                quote!(
                    #[signals(foo)]
                    struct S {
                        a: bool,
                    }
                ),
                "unknown option",
            ),
            (
                quote!(
                    struct S {
                        r#type: bool,
                    }
                ),
                "`type` is a reserved word",
            ),
            (
                quote!(
                    struct S {
                        new: bool,
                    }
                ),
                "`new` is a reserved word",
            ),
            (
                quote!(
                    struct S {
                        #[serde(skip_serializing_if = "x")]
                        a: bool,
                    }
                ),
                "`#[serde(skip_serializing_if ..)]` would make the serialised signals differ",
            ),
            (
                quote!(
                    struct S {
                        #[serde(default)]
                        a: bool,
                        b: bool,
                    }
                ),
                "impl",
            ),
        ] {
            let expanded = derive(input).to_string();
            assert!(expanded.contains(expected), "{expected}\n{expanded}");
        }
    }
}
