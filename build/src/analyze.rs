//! Parsing an action file and checking its exports; the entry module's imports.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, FormalParameter, Function, PropertyKey, Statement,
};
use oxc_parser::{Parser, ParserReturn};
use oxc_span::{GetSpan, SourceType, Span};

use crate::jsdoc::{self, Doc};
use crate::{Diagnostic, display_path};

/// A value kind of `locksley::js`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Bool,
    Num,
    Str,
    Stmts,
    Any,
}

impl Kind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Bool => "Bool",
            Kind::Num => "Num",
            Kind::Str => "Str",
            Kind::Stmts => "Stmts",
            Kind::Any => "Any",
        }
    }
}

/// An argument parameter of an action.
#[derive(Debug)]
pub(crate) struct Param {
    /// The JS name.
    pub(crate) name: String,
    /// The Rust parameter name (`r#type` for a Rust keyword).
    pub(crate) rust_name: String,
    pub(crate) kind: Kind,
}

/// An exported action function.
#[derive(Debug)]
pub(crate) struct Action {
    pub(crate) name: String,
    /// The file as messages show it.
    pub(crate) file: String,
    /// Line and column of the `export`.
    pub(crate) position: (usize, usize),
    /// The context parameter as the doc line shows it: `{ el, evt }` or `_`.
    pub(crate) context: String,
    pub(crate) params: Vec<Param>,
    pub(crate) returns: Kind,
    /// The first paragraph of the JSDoc description, as one line (empty for none).
    pub(crate) doc: String,
}

/// Names Datastar 1.0.5 (and Pro) already has as actions.
pub(crate) const DATASTAR_ACTIONS: &[&str] = &[
    "get",
    "post",
    "put",
    "patch",
    "delete",
    "peek",
    "setAll",
    "toggleAll",
    "clipboard",
    "fit",
    "intl",
];

/// The members of Datastar's action context (`apply({ el, evt, error, cleanups }, ..)`).
const CONTEXT_MEMBERS: &[&str] = &["el", "evt", "error", "cleanups"];

/// Rust's strict and reserved keywords (2024 edition), which cannot name a function.
const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "gen", "macro",
    "override", "priv", "try", "typeof", "unsized", "virtual", "yield",
];

/// Keywords that cannot be raw identifiers (`r#self` does not exist).
const NOT_RAW: &[&str] = &["self", "Self", "super", "crate"];

const ACTION_FORM: &str = "an action is `export function name({ el, evt }, a, b) { .. }`; helpers and constants stay unexported";

/// A source file with its display path, for positions.
pub(crate) struct Source<'s> {
    pub(crate) file: String,
    pub(crate) text: &'s str,
}

impl Source<'_> {
    /// 1-based line and column (in characters) of a byte offset.
    pub(crate) fn position(&self, offset: u32) -> (usize, usize) {
        let offset = (offset as usize).min(self.text.len());
        let before = &self.text[..offset];
        let line = before.matches('\n').count() + 1;
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        let column = before[line_start..].chars().count() + 1;
        (line, column)
    }

    pub(crate) fn error(&self, offset: u32, message: impl Into<String>) -> Diagnostic {
        Diagnostic::new(
            self.file.clone(),
            Some(self.position(offset)),
            message.into(),
        )
    }
}

/// Reads a file; an unreadable file is a diagnostic.
fn read(path: &Path, diagnostics: &mut Vec<Diagnostic>) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) => {
            diagnostics.push(Diagnostic::new(
                display_path(path),
                None,
                format!("cannot read the file: {error}"),
            ));
            None
        }
    }
}

/// Parses a module; syntax errors become diagnostics (`None`).
fn parse<'a>(
    allocator: &'a Allocator,
    source: &Source<'a>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ParserReturn<'a>> {
    let parsed = Parser::new(allocator, source.text, SourceType::mjs()).parse();
    if parsed.diagnostics.is_empty() && !parsed.panicked {
        return Some(parsed);
    }
    let errors = parsed.diagnostics.into_vec();
    if errors.is_empty() {
        diagnostics.push(Diagnostic::new(
            source.file.clone(),
            None,
            "syntax error: the parser stopped".to_owned(),
        ));
    }
    for error in errors {
        let position = error
            .labels
            .as_slice()
            .iter()
            .find(|label| label.primary())
            .or_else(|| error.labels.as_slice().first())
            .map(|label| source.position(label.offset()));
        let mut diagnostic = Diagnostic::new(
            source.file.clone(),
            position,
            format!("syntax error: {}", error.message),
        );
        if let Some(help) = &error.help {
            diagnostic = diagnostic.help(help.to_string());
        }
        diagnostics.push(diagnostic);
    }
    None
}

/// Checks one action file and collects its actions.
pub(crate) fn file(path: &Path, actions: &mut Vec<Action>, diagnostics: &mut Vec<Diagnostic>) {
    let Some(text) = read(path, diagnostics) else {
        return;
    };
    let source = Source {
        file: display_path(path),
        text: &text,
    };
    let allocator = Allocator::default();
    let Some(parsed) = parse(&allocator, &source, diagnostics) else {
        return;
    };
    let program = &parsed.program;
    for statement in &program.body {
        match statement {
            Statement::ExportNamedDeclaration(export) => match &export.declaration {
                Some(Declaration::FunctionDeclaration(function)) => {
                    let doc = jsdoc::before(&source, &program.comments, export.span.start);
                    if let Some(action) =
                        action(&source, function, export.span, doc.as_ref(), diagnostics)
                    {
                        actions.push(action);
                    }
                }
                Some(Declaration::VariableDeclaration(variable)) => {
                    let what = match variable.declarations.first().and_then(|d| d.init.as_ref()) {
                        Some(Expression::ArrowFunctionExpression(_)) => {
                            "an exported arrow function"
                        }
                        Some(Expression::FunctionExpression(_)) => {
                            "an exported function expression"
                        }
                        _ => "an exported variable",
                    };
                    diagnostics.push(rejected(&source, export.span, what));
                }
                Some(Declaration::ClassDeclaration(_)) => {
                    diagnostics.push(rejected(&source, export.span, "an exported class"));
                }
                Some(_) => diagnostics.push(rejected(&source, export.span, "this export")),
                None if export.source.is_some() => {
                    diagnostics.push(rejected(&source, export.span, "a re-export"));
                }
                None => diagnostics.push(rejected(
                    &source,
                    export.span,
                    "an export list (`export { .. }`)",
                )),
            },
            Statement::ExportDefaultDeclaration(export) => {
                diagnostics.push(rejected(&source, export.span, "a default export"));
            }
            Statement::ExportAllDeclaration(export) => {
                diagnostics.push(rejected(&source, export.span, "`export *`"));
            }
            _ => {}
        }
    }
}

fn rejected(source: &Source<'_>, span: Span, what: &str) -> Diagnostic {
    source
        .error(span.start, format!("{what} is not an action"))
        .help(ACTION_FORM)
}

/// Checks an exported function; `None` after reporting its errors.
fn action(
    source: &Source<'_>,
    function: &Function<'_>,
    export: Span,
    doc: Option<&Doc>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Action> {
    let before = diagnostics.len();
    let id = function.id.as_ref()?;
    let name = id.name.as_str().to_owned();
    name_rules(source, id.span, &name, diagnostics);
    if function.r#async {
        diagnostics.push(
            source
                .error(export.start, format!("the action `{name}` is async"))
                .help("Datastar does not await an action: a value position would get a Promise; start async work inside a plain function"),
        );
    }
    if function.generator {
        diagnostics.push(
            source
                .error(export.start, format!("the action `{name}` is a generator"))
                .help(
                    "an action is a plain function: `export function name({ el, evt }, a) { .. }`",
                ),
        );
    }
    let params = &function.params;
    if let Some(rest) = &params.rest {
        diagnostics.push(
            source
                .error(rest.span.start, format!("`{name}` has a rest parameter"))
                .help("a `js!` call has a fixed arity: name each parameter"),
        );
    }
    let mut items = params.items.iter();
    let context = match items.next() {
        Some(first) => context(source, &name, first, diagnostics),
        None => {
            diagnostics.push(
                source
                    .error(params.span.start, format!("`{name}` has no context parameter"))
                    .help("Datastar calls an action with its context first: write `{ el, evt }` (any of `el`, `evt`, `error`, `cleanups`) or `_`"),
            );
            String::new()
        }
    };

    let mut args = Vec::new();
    let mut seen = HashSet::new();
    for param in items {
        if let Some(arg) = argument(source, &name, param, diagnostics) {
            if !seen.insert(arg.clone()) {
                diagnostics
                    .push(source.error(param.span.start, format!("`{name}` names `{arg}` twice")));
            }
            args.push((arg, param.span));
        }
    }

    let returns_value = function
        .body
        .as_ref()
        .is_some_and(|body| body.statements.iter().any(returns_value));
    let (params, returns) = jsdoc::kinds(source, &name, doc, &args, returns_value, diagnostics);
    let params = params
        .into_iter()
        .zip(&args)
        .map(|(kind, (arg, _))| Param {
            name: arg.clone(),
            rust_name: rust_param(arg),
            kind,
        })
        .collect();

    if diagnostics.len() > before {
        return None;
    }
    Some(Action {
        name,
        file: source.file.clone(),
        position: source.position(export.start),
        context,
        params,
        returns,
        doc: doc.map(|doc| doc.summary.clone()).unwrap_or_default(),
    })
}

/// The action's name: a valid Datastar action name (`@([A-Za-z_$][\w$]*)\(`) and Rust
/// function name, not one of Datastar's.
fn name_rules(source: &Source<'_>, span: Span, name: &str, diagnostics: &mut Vec<Diagnostic>) {
    let error = |message: String, help: &str| source.error(span.start, message).help(help);
    if DATASTAR_ACTIONS.contains(&name) {
        diagnostics.push(error(
            format!("`{name}` is one of Datastar's actions"),
            "rename the function: `@get`, `@post`, `@put`, `@patch`, `@delete`, `@peek`, `@setAll`, `@toggleAll`, `@clipboard`, `@fit` and `@intl` are Datastar's",
        ));
    } else if !is_ascii_identifier(name) {
        diagnostics.push(error(
            format!("`{name}` is not a valid action name"),
            "an action name is also a Rust function: ASCII letters, digits and `_`, no `$`",
        ));
    } else if name == "_" || RUST_KEYWORDS.contains(&name) {
        diagnostics.push(error(
            format!("`{name}` is a Rust keyword"),
            "an action name is also a Rust function (`action::name`): rename it",
        ));
    }
}

/// ASCII letters, digits and `_`, not starting with a digit.
fn is_ascii_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The Rust parameter name: the JS name, raw for a keyword.
fn rust_param(name: &str) -> String {
    if RUST_KEYWORDS.contains(&name) {
        format!("r#{name}")
    } else {
        name.to_owned()
    }
}

/// The context parameter: an identifier, or `{ .. }` with shorthand members of the
/// context.
fn context(
    source: &Source<'_>,
    name: &str,
    param: &FormalParameter<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> String {
    let help = "the first parameter is Datastar's context: write `{ el, evt }` (any of `el`, `evt`, `error`, `cleanups`) or `_`";
    if param.initializer.is_some() {
        diagnostics.push(
            source
                .error(
                    param.span.start,
                    format!("the context parameter of `{name}` has a default value"),
                )
                .help(help),
        );
        return String::new();
    }
    match &param.pattern {
        BindingPattern::BindingIdentifier(id) => id.name.as_str().to_owned(),
        BindingPattern::ObjectPattern(object) => {
            let mut members = Vec::new();
            for property in &object.properties {
                let member = match &property.key {
                    PropertyKey::StaticIdentifier(key) if !property.computed => {
                        Some(key.name.as_str())
                    }
                    _ => None,
                };
                let shorthand_plain = property.shorthand
                    && matches!(property.value, BindingPattern::BindingIdentifier(_));
                match member {
                    Some(member) if CONTEXT_MEMBERS.contains(&member) && shorthand_plain => {
                        members.push(member.to_owned());
                    }
                    Some(member) if CONTEXT_MEMBERS.contains(&member) => diagnostics.push(
                        source
                            .error(property.span.start, format!("write the context member `{member}` without renaming or a default"))
                            .help(help),
                    ),
                    _ => diagnostics.push(
                        source
                            .error(property.span.start, format!("`{}` is not a member of Datastar's action context", { let key = property.key.span(); &source.text[key.start as usize..key.end as usize] }))
                            .help(help),
                    ),
                }
            }
            if let Some(rest) = &object.rest {
                diagnostics.push(
                    source
                        .error(rest.span.start, "the context takes no rest element")
                        .help(help),
                );
            }
            if members.is_empty() {
                "{}".to_owned()
            } else {
                format!("{{ {} }}", members.join(", "))
            }
        }
        _ => {
            diagnostics.push(
                source
                    .error(
                        param.span.start,
                        format!("the context parameter of `{name}` is not `{{ .. }}` or a name"),
                    )
                    .help(help),
            );
            String::new()
        }
    }
}

/// An argument parameter: a plain name, no default, no destructuring.
fn argument(
    source: &Source<'_>,
    name: &str,
    param: &FormalParameter<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<String> {
    if param.initializer.is_some() || matches!(param.pattern, BindingPattern::AssignmentPattern(_))
    {
        diagnostics.push(
            source
                .error(
                    param.span.start,
                    format!("a parameter of `{name}` has a default value"),
                )
                .help("a `js!` call passes every argument: drop the default"),
        );
        return None;
    }
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        diagnostics.push(
            source
                .error(param.span.start, format!("a parameter of `{name}` is destructured"))
                .help("only the first parameter (the context) is destructured; arguments are names, and `js!` passes values"),
        );
        return None;
    };
    let arg = id.name.as_str();
    if !is_ascii_identifier(arg) || arg == "_" || NOT_RAW.contains(&arg) {
        diagnostics.push(
            source
                .error(param.span.start, format!("the parameter `{arg}` of `{name}` cannot be a Rust parameter name"))
                .help("rename it: ASCII letters, digits and `_`, no `$`, not `_`, `self`, `Self`, `super` or `crate`"),
        );
        return None;
    }
    Some(arg.to_owned())
}

/// Whether a statement (outside nested functions and classes) returns a value.
fn returns_value(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(ret) => ret.argument.is_some(),
        Statement::BlockStatement(block) => block.body.iter().any(returns_value),
        Statement::IfStatement(stmt) => {
            returns_value(&stmt.consequent) || stmt.alternate.as_ref().is_some_and(returns_value)
        }
        Statement::ForStatement(stmt) => returns_value(&stmt.body),
        Statement::ForInStatement(stmt) => returns_value(&stmt.body),
        Statement::ForOfStatement(stmt) => returns_value(&stmt.body),
        Statement::WhileStatement(stmt) => returns_value(&stmt.body),
        Statement::DoWhileStatement(stmt) => returns_value(&stmt.body),
        Statement::LabeledStatement(stmt) => returns_value(&stmt.body),
        Statement::WithStatement(stmt) => returns_value(&stmt.body),
        Statement::TryStatement(stmt) => {
            stmt.block.body.iter().any(returns_value)
                || stmt
                    .handler
                    .as_ref()
                    .is_some_and(|handler| handler.body.body.iter().any(returns_value))
                || stmt
                    .finalizer
                    .as_ref()
                    .is_some_and(|finalizer| finalizer.body.iter().any(returns_value))
        }
        Statement::SwitchStatement(stmt) => stmt
            .cases
            .iter()
            .any(|case| case.consequent.iter().any(returns_value)),
        _ => false,
    }
}

/// Checks that the entry module imports every action file.
pub(crate) fn entry(path: &Path, files: &[PathBuf], diagnostics: &mut Vec<Diagnostic>) {
    let Some(text) = read(path, diagnostics) else {
        return;
    };
    let source = Source {
        file: display_path(path),
        text: &text,
    };
    let allocator = Allocator::default();
    let Some(parsed) = parse(&allocator, &source, diagnostics) else {
        return;
    };
    let base = path.parent().unwrap_or(Path::new(""));
    let mut imported = HashSet::new();
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifier = import.source.value.as_str();
        if !(specifier.starts_with("./") || specifier.starts_with("../")) {
            continue;
        }
        if let Some(cut) = specifier.find(['?', '#']) {
            let plain = &specifier[..cut];
            diagnostics.push(
                source
                    .error(import.source.span.start, format!("the import `{specifier}` has a query string or fragment"))
                    .help(format!("the build step resolves imports as file paths, and the import map already gives content-hashed URLs: import `{plain}`")),
            );
            if let Ok(target) = fs::canonicalize(base.join(plain)) {
                imported.insert(target);
            }
            continue;
        }
        match fs::canonicalize(base.join(specifier)) {
            Ok(target) => {
                imported.insert(target);
            }
            Err(_) => diagnostics.push(
                source
                    .error(import.source.span.start, format!("the import `{specifier}` does not resolve to a file"))
                    .help("a relative import names the file with its extension, relative to the entry module: `./actions/menu.js`"),
            ),
        }
    }
    let base_canonical = fs::canonicalize(base).ok();
    for file in files {
        let Ok(canonical) = fs::canonicalize(file) else {
            continue;
        };
        if imported.contains(&canonical) {
            continue;
        }
        let relative = base_canonical
            .as_ref()
            .and_then(|base| canonical.strip_prefix(base).ok())
            .map_or_else(
                || display_path(file),
                |relative| format!("./{}", display_path(relative)),
            );
        let namespace = js_identifier(
            &file
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        diagnostics.push(
            Diagnostic::new(
                source.file.clone(),
                None,
                format!("the entry module does not import the action file `{}`", display_path(file)),
            )
            .help(format!(
                "add `import * as {namespace} from \"{relative}\";` and register its exports with `action({{ name, apply }})`; without it the page fails with Datastar's `UndefinedAction`"
            )),
        );
    }
}

/// JavaScript's reserved words, which cannot name an import namespace.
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
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// A JavaScript identifier for a file stem, for the import the help suggests:
/// other characters become `_`, a leading digit or a reserved word gets a `_`.
fn js_identifier(stem: &str) -> String {
    let mut name: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    if JS_RESERVED.contains(&name.as_str()) {
        name.push('_');
    }
    name
}
