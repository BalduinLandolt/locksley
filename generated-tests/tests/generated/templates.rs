//! Generated template sources.
//!
//! A template is a list of tokens and the gaps (whitespace and comments) between them.
//! Rust fragments and names of one word are one token each.

use std::ops::Range;

use proptest::{collection::vec, option, prelude::*, sample::select};

use crate::strings;

type Tokens = Vec<String>;
type Part = BoxedStrategy<Tokens>;

/// One of the parts, by weight.
macro_rules! either {
    ($($arms:tt)*) => {
        prop_oneof![$($arms)*].boxed()
    };
}

/// How deep blocks nest.
const DEPTH: u32 = 3;

/// The gaps between tokens.
#[derive(Debug, Clone, Copy)]
pub enum Gaps {
    /// Whitespace and comments of every kind.
    All,
    /// Those the formatter takes.
    Formatter,
}

/// A template without syntax errors.
pub fn valid(gaps: Gaps) -> impl Strategy<Value = String> {
    (markups(DEPTH, 1..6), vec(gap(gaps), 1..40)).prop_map(|(tokens, gaps)| join(&tokens, &gaps))
}

/// A valid template that rustc does not lex: one character of [`NOT_WHITESPACE`] between tokens.
pub fn not_whitespace() -> impl Strategy<Value = String> {
    (
        markups(DEPTH, 1..6),
        vec(gap(Gaps::Formatter), 1..40),
        any::<prop::sample::Index>(),
        select(NOT_WHITESPACE),
    )
        .prop_map(|(tokens, gaps, index, c)| {
            // `join` uses one gap more than there are tokens.
            let count = tokens.len() + 1;
            let mut gaps: Vec<_> = gaps.into_iter().cycle().take(count).collect();
            c.clone_into(&mut gaps[index.index(count)]);
            join(&tokens, &gaps)
        })
}

/// A valid template, a markup with leftover tokens in or after its Rust code, and a valid
/// template.
pub fn leftovers() -> impl Strategy<Value = [String; 3]> {
    let leftover = || pick(&["c", "c d", "\"text\""]);
    let direct = seq([pick(&["b", "b(1)", "0"]), leftover()]);
    let index = (pick(&["b", "b(1)", "0"]), leftover())
        .prop_map(|(index, leftover)| group("[", [index, leftover].concat(), "]"));
    let code = index.prop_recursive(2, 8, 1, |inner| {
        prop_oneof![
            inner
                .clone()
                .prop_map(|inner| group("[", [one("a"), inner].concat(), "]")),
            inner.prop_map(|inner| {
                group(
                    "[",
                    [one("f"), group("(", [one("a"), inner].concat(), ")")].concat(),
                    "]",
                )
            }),
        ]
    });
    let code = code.prop_map(|index| [one("a"), index].concat()).boxed();
    let block = || fixed(&["{", "}"]);
    let failed = either![
        seq([within("(", direct.clone(), ")"), pick(&[";"])]),
        seq([
            after(&["p", ".", "x"], within("[", direct.clone(), "]")),
            block()
        ]),
        seq([
            after(&["p", "title", "="], within("[", direct.clone(), "]")),
            block()
        ]),
        seq([
            after(&["p", "title", "="], within("(", direct, ")")),
            block()
        ]),
        seq([within("(", code.clone(), ")"), pick(&[";"])]),
        seq([
            after(&["p", ".", "x"], within("[", code.clone(), "]")),
            block()
        ]),
        seq([
            after(&["p", "title", "="], within("(", code.clone(), ")")),
            block()
        ]),
        seq([
            after(&["p", "#", "row", "-"], within("(", code.clone(), ")")),
            block()
        ]),
        seq([after(&["@", "if"], code.clone()), block()]),
        seq([after(&["@", "for", "x", "in"], code.clone()), block()]),
        seq([after(&["@", "let", "x", "="], code), pick(&[";"])]),
    ];
    (
        valid(Gaps::All),
        failed,
        vec(gap(Gaps::All), 1..40),
        valid(Gaps::All),
    )
        .prop_map(|(before, failed, gaps, after)| [before, join(&failed, &gaps), after])
}

/// A valid template with tokens removed, replaced or, before a bracket, inserted: mostly
/// syntax errors.
pub fn broken() -> impl Strategy<Value = String> {
    let edit = (any::<prop::sample::Index>(), option::of(select(LOOSE)));
    (
        markups(DEPTH, 1..6),
        vec(edit, 1..4),
        vec(gap(Gaps::All), 1..40),
    )
        .prop_map(|(mut tokens, edits, gaps)| {
            for (index, new) in edits {
                if tokens.is_empty() {
                    break;
                }
                let index = index.index(tokens.len());
                // The brackets stay balanced, so the source still lexes.
                if matches!(&*tokens[index], "{" | "}" | "(" | ")" | "[" | "]") {
                    if let Some(new) = new {
                        tokens.insert(index, new.to_owned());
                    }
                } else if let Some(new) = new {
                    new.clone_into(&mut tokens[index]);
                } else {
                    tokens.remove(index);
                }
            }
            join(&tokens, &gaps)
        })
}

/// Any tokens with balanced brackets.
pub fn tokens() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        3 => select(LOOSE).prop_map(one),
        1 => literal(),
    ];
    let trees = leaf.prop_recursive(4, 60, 8, |inner| {
        (
            vec(inner, 0..8),
            select(&[("{", "}"), ("(", ")"), ("[", "]")][..]),
        )
            .prop_map(|(trees, (open, close))| group(open, trees.concat(), close))
    });
    (vec(trees, 1..8), vec(gap(Gaps::All), 1..40))
        .prop_map(|(trees, gaps)| join(&trees.concat(), &gaps))
}

/// Tokens that stand anywhere in [`broken`] and [`tokens`].
const LOOSE: &[&str] = &[
    "p",
    "a",
    "if",
    "else",
    "for",
    "in",
    "let",
    "match",
    "while",
    "js",
    "data",
    "x__y",
    "r#type",
    "_",
    "true",
    "'a",
    "'c'",
    "1",
    "1.5",
    "300ms",
    "b\"x\"",
    "@",
    "#",
    ".",
    "$",
    "=",
    "=>",
    "==",
    "!",
    "?",
    ":",
    "::",
    "-",
    "|",
    "||",
    "&",
    "&&",
    "<",
    ">",
    "/",
    ";",
    ",",
    "\"x\"",
    "/// doc\n",
    "//! doc\n",
];

/// Joins the tokens with the gaps in turn. Where two tokens would lex as one, or as
/// something else, an empty gap is a space.
fn join(tokens: &[String], gaps: &[String]) -> String {
    let mut gaps = gaps.iter().cycle();
    let mut source = String::new();
    for token in tokens {
        let gap = gaps.next().map_or("", String::as_str);
        let touches = if gap.is_empty() {
            may_touch(&source, token)
        } else {
            !(source.ends_with('/') && gap.starts_with('/'))
        };
        if !touches {
            source.push(' ');
        }
        source.push_str(gap);
        source.push_str(token);
    }
    source.push_str(gaps.next().map_or("", String::as_str));
    source
}

/// Whether `token` can follow `source` without a space.
fn may_touch(source: &str, token: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let is_bracket = |c: char| "(){}[]".contains(c);
    let (Some(last), Some(first)) = (source.chars().last(), token.chars().next()) else {
        return true;
    };
    if is_bracket(last) || is_bracket(first) {
        return true;
    }
    match (is_word(last), is_word(first)) {
        (true, true) => false,
        // `x"`, `x#` and `x'` are reserved prefixes; `1.` is a float.
        (true, false) => {
            !matches!(first, '"' | '#' | '\'') && !(first == '.' && ends_in_number(source))
        }
        // `'x` is a lifetime, the `y` of `"x"y` a suffix.
        (false, true) => !matches!(last, '"' | '\'' | '#'),
        // Two marks can be one operator or start a comment.
        (false, false) => last.is_whitespace(),
    }
}

/// Whether the last word of `source` starts with a digit.
fn ends_in_number(source: &str) -> bool {
    source
        .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .is_some_and(|word| word.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whitespace to `proc-macro2` but not to rustc.
const NOT_WHITESPACE: &[&str] = &["\u{a0}", "\u{3000}"];

/// The line comments of [`gap`].
pub const LINE_COMMENTS: &[&str] = &["// a", "// b", "// c", "// é \" { */ /*"];

fn gap(gaps: Gaps) -> impl Strategy<Value = String> {
    const COMMON: &[&str] = &[
        "\n",
        "\n\n\n",
        "\n        ",
        " \n  \n",
        "\u{b}",
        "\u{c}",
        "\u{85}",
        "\u{200e}",
        "\u{200f}",
        "\u{2028}",
        "\u{2029}",
        "/* c */",
        " /* c */ ",
        "/**/",
        "\n/* c\n     d */\n",
        "/* a /* b */ c */",
        "/* } \" ' é */",
        " // c\n",
        "\n    // é \" { */ /*\n",
        "// a\n// b\n\n",
    ];
    // The formatter reports these.
    const NOT_FORMATTED: &[&str] = &["\t", "\r\n", "/* \t */", "// c\r\n"];
    let unusual = match gaps {
        Gaps::All => [COMMON, NOT_FORMATTED, NOT_WHITESPACE].concat(),
        Gaps::Formatter => COMMON.to_vec(),
    };
    prop_oneof![6 => Just(""), 6 => Just(" "), 5 => select(unusual)].prop_map(str::to_owned)
}

fn one(token: &str) -> Tokens {
    vec![token.to_owned()]
}

fn group(open: &str, inner: Tokens, close: &str) -> Tokens {
    [one(open), inner, one(close)].concat()
}

/// A token from `pool`.
fn pick(pool: &'static [&'static str]) -> Part {
    select(pool).prop_map(one).boxed()
}

/// The tokens as they are.
fn fixed(tokens: &'static [&'static str]) -> Part {
    after(tokens, Just(Tokens::new()).boxed())
}

/// The part several times.
fn repeat(part: Part, times: Range<usize>) -> Part {
    vec(part, times).prop_map(|parts| parts.concat()).boxed()
}

/// `prefix`, then the tokens.
fn after(prefix: &'static [&'static str], tokens: Part) -> Part {
    tokens
        .prop_map(move |tokens| {
            prefix
                .iter()
                .map(|&token| token.to_owned())
                .chain(tokens)
                .collect()
        })
        .boxed()
}

/// The tokens in brackets.
fn within(open: &'static str, tokens: Part, close: &'static str) -> Part {
    tokens
        .prop_map(move |tokens| group(open, tokens, close))
        .boxed()
}

/// The parts one after the other.
fn seq<const N: usize>(parts: [Part; N]) -> Part {
    parts.prop_map(|parts| parts.concat()).boxed()
}

/// The tokens or nothing.
fn maybe(tokens: Part) -> Part {
    option::of(tokens)
        .prop_map(Option::unwrap_or_default)
        .boxed()
}

/// A string literal, escaped or raw.
fn literal() -> Part {
    either![
        3 => pick(&["\"text\"", "\"\"", "\"a longer text, to fill a line\"", "\"é \\\"q\\\"\""]),
        1 => pick(&["r\"raw\"", "r#\"a \"raw\" one\"#", "\"two\nlines\"", "\"a \\\n      b\""]),
        1 => strings::text().prop_map(|text| vec![format!("{text:?}")]),
    ]
}

/// A Rust expression, also as a condition or before a block.
fn expr() -> Part {
    pick(&[
        "x",
        "user.name",
        "t.0",
        "f(a, b)",
        "f(a /* c */, b)",
        "f(\n        a,\n        b,\n    )",
        "a + b",
        "!done",
        "xs.iter().map(|x| x * 2).sum::<u32>()",
        "\"a \\\" }\"",
        "'\"'",
        "format!(\"{a}\")",
        "&[1, 2]",
        "r#type",
        "html! { p { (x) } }",
    ])
}

fn pattern() -> Part {
    pick(&[
        "x",
        "_",
        "Some(x)",
        "(i, x)",
        "Kind::A | Kind::B",
        "Point { x, .. }",
        "&[a, ..]",
    ])
}

/// A name's parts, joined by `-` or `:`.
fn name() -> Part {
    either![
        6 => pick(&["p", "div", "li", "h1", "type", "script", "style", "r#for", "wide", "x__y"]),
        1 => fixed(&["my", "-", "tag"]),
        1 => fixed(&["xml", ":", "lang"]),
        1 => fixed(&["a", "-", "-", "b", "-", "2"]),
        1 => fixed(&["x__y", "-", "-", "z_2"]),
        1 => fixed(&["a", "-", "\"b c\""]),
    ]
}

/// The id after a `#`: a first part and up to two more after `-`, each a word or a hole.
fn id_name() -> Part {
    let part = either![pick(&["row", "b", "2"]), within("(", expr(), ")")];
    (
        pick(&["row", "title", "\"a b\""]),
        vec(after(&["-"], part), 0..3),
    )
        .prop_map(|(first, parts)| [first, parts.concat()].concat())
        .boxed()
}

fn id_ref() -> Part {
    after(&["#"], id_name())
}

/// `[cond]`.
fn toggler() -> Part {
    within("[", expr(), "]")
}

fn splice() -> Part {
    within("(", expr(), ")")
}

/// `count` markups; `depth` is how deep they nest.
fn markups(depth: u32, count: Range<usize>) -> Part {
    let leaf = either![4 => literal(), 4 => splice(), 1 => pick(&[";"])];
    if depth == 0 {
        return repeat(leaf, count);
    }
    let inner = markups(depth - 1, 0..5);
    let block = within("{", inner, "}");
    let markup = either![
        3 => leaf,
        4 => element(&block),
        1 => block.clone(),
        2 => control_flow(&block, element(&block)),
        1 => pick(&["let x = 1;", "let (a, b) = f(x);", "let Some(y) = x else { return };"])
            .prop_map(|local| [one("@"), local].concat()),
    ];
    repeat(markup, count)
}

/// A block that holds text, or control flow, for attribute values, classes and ids.
fn text_block() -> Part {
    let text = either![literal(), splice()];
    let block = within("{", repeat(text, 0..4), "}");
    let control_flow = control_flow(&block, pick(&[";"]));
    either![2 => block, 1 => control_flow.clone(), 1 => within("{", control_flow, "}")]
}

fn element(block: &Part) -> Part {
    let head = either![
        4 => name(),
        2 => seq([name(), id()]),
        1 => seq([name(), class(), id()]),
        1 => id(),
        1 => class(),
        1 => seq([class(), id()]),
    ];
    seq([
        head,
        repeat(class(), 0..3),
        repeat(attribute(), 0..4),
        either![1 => pick(&[";"]), 3 => block.clone()],
    ])
}

fn class() -> Part {
    let class = either![4 => name(), 1 => pick(&["\"a b\""]), 1 => splice(), 1 => text_block()];
    seq([after(&["."], class), maybe(toggler())])
}

fn id() -> Part {
    either![4 => id_ref(), 1 => after(&["#"], splice()), 1 => after(&["#"], text_block())]
}

fn attribute() -> Part {
    let name = either![
        3 => name(),
        1 => pick(&["\"data-quoted\""]),
        1 => fixed(&["data", "-", "on", ":", "click__debounce", ".", "300ms", ".", "leading"]),
        1 => fixed(&["data", "-", "bind", ":", "form", ".", "title"]),
        1 => fixed(&["data", "-", "bind__prop", ".", "value", "-", "as", "-", "number"]),
        1 => fixed(&["data", "-", "bind__prop", ".", "\"href\""]),
        1 => fixed(&["data", "-", "bind", ":", "title", "-", "2__prop", ".", "\"href\""]),
    ];
    let items = either![3 => id_ref(), 1 => after(&["#"], splice())];
    let value = either![
        2 => Just(Tokens::new()),
        1 => toggler(),
        4 => after(&["="], either![literal(), splice(), text_block()]),
        1 => after(&["="], toggler()),
        1 => after(&["="], id_ref()),
        1 => after(&["="], within("(", repeat(items, 1..4), ")")),
        1 => after(&["=", "$"], pick(&["title", "_open"])),
        2 => after(&["=", "js", "!"], within("{", js_block(2), "}")),
    ];
    let question = either![9 => fixed(&[]), 1 => pick(&["?"])];
    seq([name, question, value])
}

/// `block` is the body; a match arm is one of `arm_bodies` too.
fn control_flow(block: &Part, arm_bodies: Part) -> Part {
    let block = block.clone();
    let cond = || either![3 => expr(), 1 => pick(&["let Some(x) = y", "a == b && c"])];
    let else_if = seq([after(&["@", "else", "if"], cond()), block.clone()]);
    let if_chain = seq([
        after(&["@", "if"], cond()),
        block.clone(),
        repeat(else_if, 0..3),
        maybe(after(&["@", "else"], block.clone())),
    ]);
    let for_loop = seq([
        after(&["@", "for"], pattern()),
        after(&["in"], expr()),
        block.clone(),
    ]);
    let while_loop = seq([after(&["@", "while"], cond()), block.clone()]);
    let arm = seq([
        pattern(),
        maybe(after(&["if"], expr())),
        after(
            &["=>"],
            either![
                2 => literal(),
                2 => splice(),
                2 => block,
                1 => if_chain.clone(),
                1 => for_loop.clone(),
                1 => while_loop.clone(),
                1 => fixed(&["@", "match", "y", "{", "_", "=>", "{", "}", "}"]),
                1 => fixed(&["@", "let", "x", "=", "y", ";"]),
                1 => arm_bodies,
            ],
        ),
        maybe(pick(&[","])),
    ]);
    let arms = repeat(arm, 0..4);
    let match_block = seq([after(&["@", "match"], expr()), within("{", arms, "}")]);
    either![3 => if_chain, 2 => for_loop, 1 => while_loop, 2 => match_block]
}

/// The statements of a `js!` block.
fn js_block(depth: u32) -> Part {
    let value = js_value(2);
    let assign = seq([
        after(&["$"], pick(&["title", "_open"])),
        after(&["="], value.clone()),
    ]);
    let field_name = pick(&["title", "type", "\"a b\""]);
    let fields = |value: Part| {
        let field = seq([field_name.clone(), after(&[":"], value)]);
        let fields = (vec(field, 0..3), any::<bool>()).prop_map(|(fields, trailing)| {
            let mut fields = fields.join(&",".to_owned());
            if trailing && !fields.is_empty() {
                fields.push(",".to_owned());
            }
            fields
        });
        within("{", fields.boxed(), "}")
    };
    let object = fields(either![3 => value.clone(), 1 => fields(value.clone())]);
    let option = either![
        fixed(&[
            "signals", "=", "[", "$", "title", ",", "$", "(", "count", ")", "]"
        ]),
        fixed(&["signals", "=", "none"]),
        fixed(&["signals", "=", "all"]),
        fixed(&["retry", "=", "never"]),
        fixed(&["requestCancellation", "=", "cleanup"]),
        after(&["retryMaxCount", "="], value.clone()),
        after(&["payload", "="], either![value.clone(), object.clone()]),
        after(&["headers", "="], object),
        pick(&["form"]),
        after(&["form", "="], id_ref()),
        after(&["form", "=", "#"], splice()),
    ];
    let route = seq([
        either![pick(&["Books", "Book { id: 1 }"]), splice()],
        repeat(after(&[","], option), 0..3),
    ]);
    let call = either![
        after(&["@", "focusId"], js_arguments(&value)),
        after(&["@", "get"], within("(", route.clone(), ")")),
        after(&["@", "post"], within("(", route, ")")),
    ];
    let simple = either![2 => assign, 2 => call, 1 => value.clone()];
    let statement = if depth == 0 {
        simple
    } else {
        let block = within("{", js_block(depth - 1), "}");
        let if_statement = seq([
            after(&["if"], js_value(1)),
            block.clone(),
            maybe(either![
                after(&["else"], block.clone()),
                seq([after(&["else", "if"], js_value(1)), block]),
            ]),
        ]);
        either![3 => simple, 1 => if_statement]
    };
    let list = fixed(&["[", "$", "title", ",", "$", "(", "count", ")", ",", "]"]);
    let pattern = either![literal(), splice(), pick(&["PATTERN", "x.as_str()"])];
    let part = after(&["="], either![list, pattern]);
    let filter = seq([
        after(&["include"], part.clone()),
        maybe(after(&[",", "exclude"], part)),
        maybe(pick(&[",", ";", ", ;"])),
    ]);
    let statements = (vec(statement, 0..4), any::<bool>())
        .prop_map(|(statements, last)| {
            let mut block = statements.join(&";".to_owned());
            if last && !block.is_empty() {
                block.push(";".to_owned());
            }
            block
        })
        .boxed();
    either![9 => statements, 1 => filter]
}

fn js_arguments(value: &Part) -> Part {
    let arguments = (vec(value.clone(), 0..3), any::<bool>()).prop_map(|(values, trailing)| {
        let mut arguments = values.join(&",".to_owned());
        if trailing && !arguments.is_empty() {
            arguments.push(",".to_owned());
        }
        arguments
    });
    within("(", arguments.boxed(), ")")
}

fn js_value(depth: u32) -> Part {
    let primary = either![
        3 => after(&["$"], pick(&["title", "_open"])),
        1 => after(&["$"], splice()),
        1 => id_ref(),
        1 => after(&["#"], splice()),
        2 => literal(),
        2 => pick(&["1", "1.5", "true", "null", "x", "POP", "a::B", "user.id.0", "date.to_string()", "f(x)"]),
        1 => splice(),
        1 => either![fixed(&["evt", ".", "key"]), fixed(&["el", ".", "focus", "(", ")"])],
    ];
    if depth == 0 {
        return primary;
    }
    let inner = js_value(depth - 1);
    let member = either![
        2 => fixed(&["$", "title", ".", "trim", "(", ")"]),
        1 => fixed(&["$", "title", ".", "length"]),
        1 => after(&["$", "title", ".", "startsWith"], js_arguments(&inner)),
        1 => after(&["@", "shortDate"], js_arguments(&inner)),
    ];
    let unary = seq([
        repeat(pick(&["!"]), 0..2),
        either![3 => primary, 1 => member],
    ]);
    let compare = seq([
        unary.clone(),
        maybe(seq([pick(&["==", "!=", "<", ">", "<=", ">="]), unary])),
    ]);
    let logic = seq([
        compare.clone(),
        repeat(seq([pick(&["&&", "||"]), compare]), 0..3),
    ]);
    let choice = seq([
        logic.clone(),
        after(&["?"], inner.clone()),
        after(&[":"], inner),
    ]);
    either![4 => logic, 1 => choice]
}
