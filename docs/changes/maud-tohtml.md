# With the feature `maud`, a splice renders Maud's `ToHtml` before `Display`

Status: decisions

Issue: #122. Builds on [0001](../decisions/0001-design-baseline.md) (the feature `maud` bridges
the two runtimes), [0011](../decisions/0011-value-checks.md) (attribute values are text) and
[0015](../decisions/0015-raw-text.md) (what goes into `script` and `style`). The later
change `locksley migrate` (#9) needs it.

## Summary

With the feature `maud`:

- `p { (badge) }`, where `badge` has Maud's `ToHtml` and `Display`, renders the markup of Maud's
  `ToHtml`, as it did in the Maud template. Today it renders the `Display` text, silently.
- A value with only Maud's `ToHtml` (also `maud::html_lazy!`) can be spliced. Today only
  `maud::Html` can.
- A Maud template takes Locksley's `html_lazy!`, not only `Html`.

With or without the feature: names of the app are found in a splice even if Locksley's runtime has a
hidden item of that name. `(Step::One)` compiles; a constant `URL_REJECTED` of the app is no longer
replaced by Locksley's.

## 1. What exists

- `macros/src/generate.rs`, `splice`: a splice in an element body becomes
  `::locksley::macro_private::render_to!(&(expr), &mut output)`.
- `render_to!` (`locksley/src/lib.rs`, `macro_private`), copied from Maud, picks `ToHtml` or
  `Display` by method resolution. It wraps the expression in a block with
  `use $crate::macro_private::*`, whose names shadow those of the app's module.
- `maud_support` in the same file: Locksley's `ToHtml` for `maud::Html`, Maud's for `Html`, `From`.
- Tests: `locksley/tests/maud.rs`. The error for a value with no trait is in
  `compile_fail/recovery-types.stderr` and `compile_fail/raw-text-values.stderr`.

## 2. Design

One trait `RenderSplice` with the method `render_splice`, implemented for
`&&Splice<T: ToHtml>`, `&Splice<T: maud::ToHtml>` (feature `maud`) and `Splice<T: Display>`.
`render_to!` calls it on `&&&Splice(value)`: method resolution takes the first impl whose bound
holds. `look_through` finds routes in the same way. The `use` in `render_to!` is
`use RenderSplice as _`, which brings no name into scope.

- What the compiler knows about the type decides, as in Maud: a generic value with only the bound
  `Display` renders its text, also if the concrete type has Maud's `ToHtml`.
- Maud's `ToHtml` writes to a `maud::Output`, which only Maud can make, in `to_html`. Its text is
  copied once, as for `maud::Html`. The macro passes a reference, whose `to_html` calls
  `append_html_to` of the type, as Maud's `html!` does, so an own `to_html` of the type does not count.

Each position of a value:

| Position | Goes through | Changes |
|---|---|---|
| element body, `(x)` | `render_to!` | yes |
| `srcdoc=(x)` | `render_to!`, then escaped once more | yes |
| other attributes, `.(x)`, `#(x)`, URL attributes | `Display` | no: 0011, neither `ToHtml` counts, since markup can hold quotes |
| directly in `script`, `style` | `RawTextValue`, a fixed list of types | no: 0015, such a type does not compile (nor does `maud::html_lazy!`, unlike `maud::Html`) |
| Datastar attributes, `js!` | their own traits | no |
| id references, id families | only an `Id`, which has Locksley's `ToHtml` | no |

The error for a value with no trait names `RenderSplice` and `Splice` instead of `ViaRender`,
`ViaDisplay` and `ChooseToHtmlOrDisplay`; with the feature `maud` it lists `maud::ToHtml` too.

## 3. Tests

- `locksley/tests/maud.rs`: the order of the three traits; references and `Box`; only `Display`; only
  Maud's trait; `dyn` (also unsized, `(*x)`), generic bounds, `impl Trait` as argument and result;
  a type with its own `to_html`; `srcdoc`; attributes stay `Display`; `html_lazy!` in a Maud
  template. Element ids and URL attributes only without `strict-values`. `just test` runs them with and without `strict-values`.
- `locksley/tests/app_names.rs`: `Step`, `Splice` and `URL_REJECTED` of the app.
- The two `.stderr` files, blessed.

## 4. Docs

- `book/src/reference/crates-and-features.md`, "The `maud` bridge": the order, and that attributes
  take `Display`; that the feature changes what a type with both renders, in every crate of the
  build; and the other direction: in a Maud template, a type with Locksley's `ToHtml` and `Display`
  renders its `Display` text, because Maud's macro decides there. Until the last Maud template is
  converted, such a type needs Maud's `ToHtml` too, or `(locksley::html! { (x) })`.
- `book/src/reference/syntax.md`: "Splices and text" and "Attribute values" name the order.
- [0011](../decisions/0011-value-checks.md) stays as it is. New record 0023: the order of the
  traits and why attributes differ.
- ARCHITECTURE.md, "Invariants": the order, and that `render_to!` brings no name into scope.


Not here: once an app removes the feature, a type of another crate with only Maud's `ToHtml` and
`Display` renders its `Display` text. The migration page of #9 says so.

## 5. Commits

1. `fix(maud)!: render Maud's ToHtml before Display`, with a `BREAKING CHANGE:` footer. Done
   when the tests of section 3 pass in `just check-all`.
2. `docs: decisions and docs for maud-tohtml`: section 4; deletes this plan.

## 6. Complexity

[0019](../decisions/0019-complexity.md), one "yes":

- **7 (something new to know)**: the feature `maud` changes what a type with Maud's `ToHtml` and
  `Display` renders, for the whole build, since Cargo unifies features. Without that the
  conversion of a template changes its HTML silently, which is the bug.

## 7. Risks

- An app that uses the feature today and relies on the `Display` text gets markup. That is what the
  breaking change is; `(x.to_string())` renders the text.
- `html_lazy! { .. }.to_html()` is ambiguous (E0034) where both `ToHtml` traits are in scope, as it is
  for `Html` today. Way out: `locksley::ToHtml::to_html(&lazy)`. The footer names it.

## 8. Questions

- Q1: Should an attribute try Maud's `ToHtml` before `Display`, as Maud does? Call: no. Locksley's
  own `ToHtml` does not count there either (0011): it may write unescaped quotes.
- Q2: Is Maud's `ToHtml` for `HtmlLazy` part of this change? Call: yes. It is the other half of the
  bridge, one impl, and the plan of `locksley migrate` expects it from this change.
- Q3: One trait, or a third pair of trait and tag as in Maud's code? Call: one trait, less
  code, the pattern of `look_through`. Only the internal names in an error change.

## Decision log

1. Complexity, 7: the feature `maud` changes what a type with Maud's `ToHtml` and `Display` renders.
   *A template author sees this.*
2. Q1: attributes stay `Display`, never a `ToHtml` (0011). *A template author sees this.*
3. Q2: Maud's `ToHtml` for `HtmlLazy` is part of the change. *A template author sees this.*
4. Q3: one trait `RenderSplice` instead of a third pair of trait and tag.
5. Review: the other direction (a type with Locksley's `ToHtml` and `Display` in a Maud template
   renders `Display`) cannot be fixed here, since Maud's macro decides. The book says so.
6. Review: `.to_html()` on an `HtmlLazy` becomes ambiguous with both traits in scope. Accepted.
   *An app sees this.*
7. Review, not done: `maud::html_lazy!` directly in `script` and `style`. No case needs it, and
   `maud::Html` works there. No test of the order without the feature `maud`: Locksley's tests
   always build with it, and the reviewer compared old and new output without it.
8. Final review: a wrapper type around the value, to skip its own `to_html`, is gone: the macro
   passes a reference, for which Maud does that already.
