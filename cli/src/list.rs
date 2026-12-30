//! `locksley list`.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    io::{self, Write},
    ops::Range,
    path::{Path, PathBuf},
    process::ExitCode,
};

use locksley_fmt::FileError;
use locksley_syntax::{
    ast::{
        Attribute, AttributeType, Element, ElementId, HtmlName, HtmlNameOrMarkup, IdName,
        IdRefItem, IdRefValue, Template,
    },
    datastar::{DATASTAR, KeyKind, converted_key, lookup},
    find::{self, Invocation, Kind as Macro},
    ids::{IdKind, parse_ids},
    js::{
        self, JsArgs, JsBackendValue, JsBlock, JsCallArgs, JsData, JsElse, JsExpr, JsFilterValue,
        JsIf, JsSignal, JsSignalList, JsSignalTarget, JsStmt,
    },
    names, parse_str,
};
use proc_macro2::{TokenStream, TokenTree};
use serde::Serialize;

use crate::{
    analyze::{Lexed, on_large_stack},
    args::{Arg, Args, or_current_directory},
    argument_error,
    config::Config,
    elements::{attribute_start, walk},
    files::{print_file_error, rust_files},
    items::SignalKind,
    print_help,
    report::{Format, Lines},
};

const USAGE: &str = "\
usage: locksley list [classes] [ids] [signals] [datastar] [--format text|json]
                     [--config FILE] [--datastar | --no-datastar] [PATH...]

Lists the names in the templates, js! and ids! of Rust files, each with its uses and the
place of its declaration, or of its first use:

  classes   the literal classes
  ids       the ids and id families, and the entries of ids!
  signals   the signals, and the fields of structs that derive Signals, with their kind
  datastar  the Datastar attributes

Without one of these words all are listed. They come before the paths (`./ids` is a path). A
PATH is a file or a directory; directories are searched for .rs files (skipping `target` and
directories starting with `.`). Without a PATH the current directory is searched.

  --format FORMAT  text (the default), or json: one object per name, with every place
  --config FILE    the configuration, instead of the nearest locksley.toml from the
                   current directory upwards
  --datastar       the app enables locksley's feature `datastar`
  --no-datastar    it does not (the default): there are no signals and Datastar attributes

Only uses that the syntax shows are counted. Not counted are, for example, uses in Rust code
(`id::PAGE_TITLE`, `id!{ book-(id) }`), in `macro_rules!`, in strings (`href=\"#menu\"`) and in
the values of `class=..` and `id=..`, so a name without uses can be in use. The text output
says so at its end, json with `uses_complete`, which is false.

Exit status: 0, or 2 if the list is not complete (bad arguments or configuration, files that
cannot be read or do not lex as Rust, syntax errors in a template).";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Class,
    Id,
    Signal,
    Datastar,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Class, Self::Id, Self::Signal, Self::Datastar];

    fn argument(self) -> &'static str {
        match self {
            Self::Class => "classes",
            Self::Id => "ids",
            Self::Signal => "signals",
            Self::Datastar => "datastar",
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Id => "id",
            Self::Signal => "signal",
            Self::Datastar => "datastar",
        }
    }

    fn needs_datastar(self) -> bool {
        matches!(self, Self::Signal | Self::Datastar)
    }
}

struct ListArgs {
    kinds: BTreeSet<Kind>,
    datastar: bool,
    format: Format,
    paths: Vec<PathBuf>,
}

fn parse_args(args: Vec<OsString>) -> Result<Option<ListArgs>, String> {
    let mut args = Args::new(args);
    let mut kinds = BTreeSet::new();
    let mut config = None;
    let mut datastar = None;
    let mut format = Format::Text;
    let mut paths = Vec::new();
    while let Some(arg) = args.next()? {
        let name = match arg {
            Arg::Path(path) => {
                let kind = Kind::ALL
                    .into_iter()
                    .find(|kind| paths.is_empty() && path.as_os_str() == kind.argument());
                match kind {
                    Some(kind) => {
                        kinds.insert(kind);
                    }
                    None => paths.push(path),
                }
                continue;
            }
            Arg::Option(name) => name,
        };
        match name.as_str() {
            "-h" | "--help" => return Ok(None),
            "--config" => config = Some(PathBuf::from(args.value(&name)?)),
            "--datastar" => datastar = Some(true),
            "--no-datastar" => datastar = Some(false),
            "--format" => format = Format::parse(&args.text(&name)?)?,
            _ => return Err(format!("unknown option `{name}`")),
        }
    }
    let config = Config::load(config)?;
    let datastar = datastar.unwrap_or(config.datastar);
    if let Some(kind) = kinds.iter().find(|kind| kind.needs_datastar() && !datastar) {
        return Err(format!(
            "`{}` needs the feature `datastar`: set `datastar = true` in locksley.toml, or \
             pass --datastar",
            kind.argument()
        ));
    }
    if kinds.is_empty() {
        kinds.extend(
            Kind::ALL
                .into_iter()
                .filter(|kind| datastar || !kind.needs_datastar()),
        );
    }
    Ok(Some(ListArgs {
        kinds,
        datastar,
        format,
        paths: or_current_directory(paths),
    }))
}

pub(crate) fn run(args: Vec<OsString>) -> ExitCode {
    let args = match parse_args(args) {
        Ok(Some(args)) => args,
        Ok(None) => return print_help(USAGE),
        Err(message) => return argument_error(&message, "list"),
    };
    let (files, mut failed) = rust_files(&args.paths);
    let mut names = Names::default();
    for path in files {
        match read_file(&path, args.datastar) {
            Ok(found) => {
                failed |= report_gaps(&path, &found, &args.kinds);
                names.add(&path, found);
            }
            Err(()) => failed = true,
        }
    }
    let entries: Vec<Entry> = names
        .entries()
        .into_iter()
        .filter(|entry| args.kinds.contains(&entry.kind))
        .collect();
    let written = match args.format {
        Format::Text => write_text(&entries),
        Format::Json => write_json(&entries),
    };
    match written {
        Ok(()) if failed => ExitCode::from(2),
        Ok(()) => ExitCode::SUCCESS,
        // The reader of the output is gone (`locksley list | head`).
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::from(2),
        Err(error) => {
            eprintln!("locksley: {error}");
            ExitCode::from(2)
        }
    }
}

/// Prints what hides names of the `kinds` in a file; true if there is something.
fn report_gaps(path: &Path, found: &InFile, kinds: &BTreeSet<Kind>) -> bool {
    let mut any = false;
    for gap in &found.gaps {
        if gap.hides.iter().any(|kind| kinds.contains(kind)) {
            let (line, column) = gap.position;
            eprintln!("{}:{line}:{column}: {}", path.display(), gap.message);
            any = true;
        }
    }
    any
}

/// Reads the names of a file; errors go to stderr.
fn read_file(path: &Path, datastar: bool) -> Result<InFile, ()> {
    let source = fs::read_to_string(path).map_err(|error| {
        eprintln!("{}: {error}", path.display());
    })?;
    let mut found = on_large_stack(|| Collector::file(&source, datastar))
        .map_err(|error| print_file_error(path, &error))?;
    let lines = Lines::new(&source);
    for gap in &mut found.gaps {
        gap.position = lines.position(gap.at);
    }
    found.positions = found
        .names
        .iter()
        .map(|name| lines.position(name.at))
        .collect();
    Ok(found)
}

struct Name {
    kind: Kind,
    /// The name; of an id family its shape, `book-(..)`.
    name: String,
    /// Offset in the file.
    at: usize,
    role: Role,
}

enum Role {
    Use,
    Id(IdDeclaration),
    Signal(SignalDeclaration),
}

struct IdDeclaration {
    /// The entry as its tokens print, so that spacing does not tell two entries apart.
    tokens: String,
    /// The entry as written, on one line without comments.
    written: String,
}

#[derive(Clone, Serialize)]
struct SignalDeclaration {
    #[serde(rename = "struct")]
    owner: String,
    #[serde(rename = "type")]
    ty: String,
    signal_kind: SignalKind,
    server: bool,
    local: bool,
}

#[derive(Default)]
struct InFile {
    names: Vec<Name>,
    /// Line and column of each name.
    positions: Vec<(usize, usize)>,
    gaps: Vec<Gap>,
}

/// Code that could not be read.
struct Gap {
    /// Offset in the file.
    at: usize,
    /// Line and column.
    position: (usize, usize),
    hides: &'static [Kind],
    message: String,
}

struct Collector {
    datastar: bool,
    found: InFile,
}

impl Collector {
    fn file(source: &str, datastar: bool) -> Result<InFile, FileError> {
        let lexed = Lexed::new(source)?;
        let mut collector = Self {
            datastar,
            found: InFile::default(),
        };
        match lexed.items {
            Some(items) => {
                for field in items.signals {
                    collector.found.names.push(Name {
                        kind: Kind::Signal,
                        at: field.at,
                        role: Role::Signal(SignalDeclaration {
                            owner: field.owner,
                            ty: field.ty,
                            signal_kind: field.kind,
                            server: field.server,
                            local: field.name.starts_with('_'),
                        }),
                        name: field.name,
                    });
                }
            }
            None if datastar => collector.gap(
                0,
                &[Kind::Signal],
                "the file does not parse as Rust, or is nested too deeply; the signals it \
                 declares are not listed",
            ),
            None => {}
        }
        for invocation in &lexed.invocations {
            collector.invocation(lexed.text, 0, invocation);
        }
        let mut found = collector.found;
        for name in &mut found.names {
            name.at += lexed.mark;
        }
        for gap in &mut found.gaps {
            gap.at += lexed.mark;
        }
        Ok(found)
    }

    fn gap(&mut self, at: usize, hides: &'static [Kind], message: impl Into<String>) {
        self.found.gaps.push(Gap {
            at,
            position: (0, 0),
            hides,
            message: message.into(),
        });
    }

    fn name(&mut self, kind: Kind, at: usize, name: impl Into<String>) {
        self.found.names.push(Name {
            kind,
            name: name.into(),
            at,
            role: Role::Use,
        });
    }

    /// Reads the `invocation` found in `text`, which starts at `base` in the file.
    fn invocation(&mut self, text: &str, base: usize, invocation: &Invocation) {
        if invocation.kind == Macro::Js && !self.datastar {
            // The macro does not exist without the feature: this is another crate's.
            return;
        }
        let open = base + invocation.open;
        let hides: &[Kind] = match invocation.kind {
            Macro::Ids => &[Kind::Id],
            Macro::Template | Macro::Js => &Kind::ALL,
        };
        if let Some(reason) = invocation.oversized() {
            return self.gap(
                open,
                hides,
                format!("the macro's body {reason}; its names are not listed"),
            );
        }
        let body: Range<usize> = invocation.body();
        let base = base + body.start;
        let body = &text[body];
        let has_errors = match invocation.kind {
            Macro::Template => match parse_str(body) {
                Ok(parsed) => {
                    self.template(&parsed.template, base);
                    for nested in find::nested(&parsed.template, invocation) {
                        self.invocation(body, base, &nested);
                    }
                    !parsed.diagnostics.is_empty()
                }
                Err(_) => true,
            },
            Macro::Js => match body.parse::<TokenStream>() {
                Ok(tokens) => {
                    let parsed = js::parse_tokens(tokens);
                    self.block(&parsed.block, base);
                    !parsed.diagnostics.is_empty()
                }
                Err(_) => true,
            },
            Macro::Ids => match body.parse::<TokenStream>() {
                Ok(tokens) => self.ids(tokens, body, base),
                Err(_) => true,
            },
        };
        if has_errors {
            self.gap(
                open,
                hides,
                "the macro's body has errors, and names in it can be missing; `locksley check` \
                 reports them",
            );
        }
    }

    /// Reads the input of `ids!`, the `tokens` of `body`; true if it has errors.
    fn ids(&mut self, tokens: TokenStream, body: &str, base: usize) -> bool {
        let (entries, errors) = parse_ids(tokens);
        for entry in entries {
            let span = entry.span.byte_range().start..entry.end_span.byte_range().end;
            let written = &body[span.clone()];
            let (shape, written) = match &entry.kind {
                IdKind::Family(family) => (family.pieces.join("(..)"), one_line(written)),
                IdKind::Fixed { .. } => (entry.name.clone(), entry.name.clone()),
            };
            self.found.names.push(Name {
                kind: Kind::Id,
                name: shape,
                at: base + span.start,
                role: Role::Id(IdDeclaration {
                    tokens: entry.name,
                    written,
                }),
            });
        }
        !errors.is_empty()
    }

    fn template(&mut self, template: &Template, base: usize) {
        walk(&template.markups, (), &mut |element, ()| {
            self.element(element, base);
        });
    }

    fn element(&mut self, element: &Element, base: usize) {
        for attribute in &element.attrs {
            let at = base + attribute_start(attribute);
            match attribute {
                Attribute::Class {
                    name: HtmlNameOrMarkup::HtmlName(name),
                    ..
                } => {
                    // A quoted name can hold several classes.
                    for class in name.to_string().split_ascii_whitespace() {
                        self.name(Kind::Class, at, class);
                    }
                }
                Attribute::Id {
                    id: ElementId::Value(IdRefValue::Name(name)),
                    ..
                } => self.id(name, at),
                Attribute::Named {
                    name, attr_type, ..
                } => {
                    if self.datastar {
                        self.datastar_attribute(name, at);
                    }
                    self.value(attr_type, base);
                }
                Attribute::Class { .. } | Attribute::Id { .. } => {}
            }
        }
    }

    fn datastar_attribute(&mut self, name: &HtmlName, at: usize) {
        let text = name.to_string();
        let Some(found) = lookup(&DATASTAR, &text) else {
            return;
        };
        let Some(spec) = found.spec else {
            return;
        };
        self.name(Kind::Datastar, at, text.as_str());
        let kind = match spec.key_kind {
            KeyKind::Signal => Kind::Signal,
            KeyKind::Class => Kind::Class,
            _ => return,
        };
        if let Some(key) = converted_key(&found) {
            self.name(kind, at, key);
        }
    }

    fn value(&mut self, value: &AttributeType, base: usize) {
        match value {
            AttributeType::IdRef { item, .. } => self.id_item(item, base),
            AttributeType::IdRefList { items, .. } => {
                for item in items {
                    self.id_item(item, base);
                }
            }
            AttributeType::Js { js, .. } => self.block(&js.block, base),
            AttributeType::Signal { dollar, name, .. } => {
                let at = base + dollar.token.span.byte_range().start;
                self.name(Kind::Signal, at, name.token.to_string());
            }
            AttributeType::Normal { .. }
            | AttributeType::Optional { .. }
            | AttributeType::Empty(_) => {}
        }
    }

    fn id(&mut self, name: &IdName, at: usize) {
        let shape = match names::family_segments(name) {
            Ok(segments) if name.has_holes() => names::family_shape(&segments, &[]),
            _ => name.to_string(),
        };
        self.name(Kind::Id, at, shape);
    }

    fn id_item(&mut self, item: &IdRefItem, base: usize) {
        if let IdRefValue::Name(name) = &item.value {
            self.id(name, base + item.pound.token.span.byte_range().start);
        }
    }

    fn block(&mut self, block: &JsBlock, base: usize) {
        for item in &block.stmts {
            match &item.stmt {
                JsStmt::If(if_stmt) => self.js_if(if_stmt, base),
                JsStmt::Assign { target, value, .. } => {
                    self.signal(target, base);
                    self.expr(value, base);
                }
                JsStmt::Expr(expr) => self.expr(expr, base),
                JsStmt::Filter(filter) => {
                    for part in &filter.parts {
                        match &part.value {
                            JsFilterValue::Signals(list) => self.signals(list, base),
                            JsFilterValue::Pattern(pattern) => self.expr(pattern, base),
                        }
                    }
                }
                JsStmt::Error(_) => {}
            }
        }
    }

    fn js_if(&mut self, if_stmt: &JsIf, base: usize) {
        self.expr(&if_stmt.cond, base);
        self.block(&if_stmt.then_branch.block, base);
        match if_stmt.else_branch.as_ref().map(|(_, branch)| &**branch) {
            Some(JsElse::If(if_stmt)) => self.js_if(if_stmt, base),
            Some(JsElse::Block(braced)) => self.block(&braced.block, base),
            None => {}
        }
    }

    fn signal(&mut self, signal: &JsSignal, base: usize) {
        if let JsSignalTarget::Name(name) = &signal.target {
            let at = base + signal.dollar.token.span.byte_range().start;
            self.name(Kind::Signal, at, name.token.to_string());
        }
    }

    fn signals(&mut self, list: &JsSignalList, base: usize) {
        for signal in &list.signals {
            self.signal(signal, base);
        }
    }

    fn expr(&mut self, expr: &JsExpr, base: usize) {
        match expr {
            JsExpr::Ternary(ternary) => {
                self.expr(&ternary.cond, base);
                self.expr(&ternary.then, base);
                self.expr(&ternary.otherwise, base);
            }
            JsExpr::Binary(binary) => {
                self.expr(&binary.left, base);
                self.expr(&binary.right, base);
            }
            JsExpr::Not { expr, .. } => self.expr(expr, base),
            JsExpr::Member(member) => {
                self.expr(&member.receiver, base);
                if let Some(JsArgs { args, .. }) = &member.args {
                    args.iter().for_each(|arg| self.expr(arg, base));
                }
            }
            JsExpr::Signal(signal) => self.signal(signal, base),
            JsExpr::Id(item) => self.id_item(item, base),
            JsExpr::Call(call) => match &call.args {
                JsCallArgs::Backend { options, .. } => {
                    for option in options {
                        match &option.value {
                            Some((_, JsBackendValue::Data(data))) => self.data(data, base),
                            Some((_, JsBackendValue::Signals(list))) => self.signals(list, base),
                            None => {}
                        }
                    }
                }
                JsCallArgs::Function(args) => args.iter().for_each(|arg| self.expr(arg, base)),
            },
            JsExpr::Lit(_)
            | JsExpr::Null(_)
            | JsExpr::Object(_)
            | JsExpr::Splice { .. }
            | JsExpr::Rust(_) => {}
        }
    }

    fn data(&mut self, data: &JsData, base: usize) {
        match data {
            JsData::Value(value) => self.expr(value, base),
            JsData::Object(object) => {
                for field in &object.fields {
                    self.data(&field.value, base);
                }
            }
        }
    }
}

#[derive(Clone, Serialize)]
struct Place {
    file: String,
    line: usize,
    column: usize,
}

#[derive(Serialize)]
struct Declaration {
    #[serde(flatten)]
    place: Place,
    #[serde(flatten)]
    signal: Option<SignalDeclaration>,
}

#[derive(Default)]
struct Known {
    ids: Vec<(IdDeclaration, Declaration)>,
    signals: Vec<Declaration>,
    uses: Vec<Place>,
}

#[derive(Default)]
struct Names(BTreeMap<(Kind, String), Known>);

#[derive(Serialize)]
struct Entry {
    kind: Kind,
    name: String,
    #[serde(flatten)]
    attribute: Option<DatastarName>,
    /// `None` for the kinds without declarations that `list` can see.
    #[serde(skip_serializing_if = "Option::is_none")]
    declared: Option<Vec<Declaration>>,
    uses: Vec<Place>,
    /// Always false: see [`NOT_COUNTED`].
    uses_complete: bool,
}

const NOT_COUNTED: &str = "\
Not counted are, for example, uses in Rust code (`id::X`, `id!{ .. }`), in `macro_rules!`, in
strings and in the values of `class=..` and `id=..`. A name with 0 uses can be in use.";

#[derive(Serialize)]
struct DatastarName {
    plugin: String,
    key: Option<String>,
    /// Each with its tags: `debounce.300ms`.
    modifiers: Vec<String>,
}

impl DatastarName {
    fn of(name: &str) -> Option<Self> {
        let parts = lookup(&DATASTAR, name)?.parts;
        Some(Self {
            plugin: parts.plugin.text.to_owned(),
            key: parts.key.map(|key| key.text.to_owned()),
            modifiers: parts
                .modifiers
                .iter()
                .map(|modifier| {
                    let tags = modifier.tags.iter().map(|tag| tag.text);
                    let words: Vec<&str> = [modifier.name.text].into_iter().chain(tags).collect();
                    words.join(".")
                })
                .collect(),
        })
    }
}

impl Names {
    fn add(&mut self, path: &Path, found: InFile) {
        let file = path.display().to_string();
        for (name, (line, column)) in found.names.into_iter().zip(found.positions) {
            let place = Place {
                file: file.clone(),
                line,
                column,
            };
            let known = self.0.entry((name.kind, name.name.clone())).or_default();
            match name.role {
                Role::Use => known.uses.push(place),
                Role::Id(id) => known.ids.push((
                    id,
                    Declaration {
                        place,
                        signal: None,
                    },
                )),
                Role::Signal(signal) => known.signals.push(Declaration {
                    place,
                    signal: Some(signal),
                }),
            }
        }
    }

    fn entries(self) -> Vec<Entry> {
        let mut entries = Vec::new();
        for ((kind, name), known) in self.0 {
            // A family declared with other types is another entry, with the same uses.
            let mut by_tokens: BTreeMap<String, (String, Vec<Declaration>)> = BTreeMap::new();
            for (id, declaration) in known.ids {
                let (_, declared) = by_tokens
                    .entry(id.tokens)
                    .or_insert((id.written, Vec::new()));
                declared.push(declaration);
            }
            if by_tokens.is_empty() {
                by_tokens.insert(String::new(), (name, known.signals));
            }
            for (name, declared) in by_tokens.into_values() {
                entries.push(Entry {
                    kind,
                    attribute: (kind == Kind::Datastar)
                        .then(|| DatastarName::of(&name))
                        .flatten(),
                    declared: matches!(kind, Kind::Id | Kind::Signal).then_some(declared),
                    name,
                    uses: known.uses.clone(),
                    uses_complete: false,
                });
            }
        }
        entries.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
        entries
    }
}

impl Entry {
    fn label(&self) -> String {
        if self.kind != Kind::Signal {
            return self.name.clone();
        }
        let declarations: BTreeSet<String> = self
            .declared
            .iter()
            .flatten()
            .filter_map(|declaration| declaration.signal.as_ref())
            .map(SignalDeclaration::label)
            .collect();
        let declarations: Vec<String> = declarations.into_iter().collect();
        if declarations.is_empty() {
            format!("${}", self.name)
        } else {
            format!("${}: {}", self.name, declarations.join(" | "))
        }
    }

    fn place(&self) -> String {
        let declared = self.declared.iter().flatten().next();
        match (declared, self.uses.first()) {
            (Some(declaration), _) => format!("declared {}", declaration.place.text()),
            (None, Some(place)) => place.text(),
            (None, None) => String::new(),
        }
    }
}

impl Place {
    fn text(&self) -> String {
        format!("{}:{}:{}", self.file, self.line, self.column)
    }
}

impl SignalDeclaration {
    fn label(&self) -> String {
        let mut text = match self.signal_kind {
            SignalKind::Bool => "Bool".to_owned(),
            SignalKind::Num => "Num".to_owned(),
            SignalKind::Str => "Str".to_owned(),
            SignalKind::Unknown => format!("unknown ({})", one_line(&self.ty)),
        };
        if self.server {
            text.push_str(", server");
        }
        if self.local {
            text.push_str(", local");
        }
        text
    }
}

/// Rust code on one line, without comments: a space where there is something between two tokens,
/// except inside a delimiter.
fn one_line(code: &str) -> String {
    fn write(tokens: TokenStream, code: &str, end: &mut usize, text: &mut String) {
        for (index, token) in tokens.into_iter().enumerate() {
            let range = token.span().byte_range();
            if index > 0 && range.start > *end {
                text.push(' ');
            }
            if let TokenTree::Group(group) = &token {
                let (open, close) = (group.span_open(), group.span_close());
                text.push_str(&code[open.byte_range()]);
                write(group.stream(), code, end, text);
                text.push_str(&code[close.byte_range()]);
            } else {
                text.push_str(&code[range.clone()]);
            }
            *end = range.end;
        }
    }
    let Ok(tokens) = code.parse::<TokenStream>() else {
        return code.to_owned();
    };
    let mut text = String::new();
    write(tokens, code, &mut 0, &mut text);
    text
}

fn write_text(entries: &[Entry]) -> io::Result<()> {
    let rows: Vec<(&str, String, String, String)> = entries
        .iter()
        .map(|entry| {
            let count = entry.uses.len();
            let word = if count == 1 { "use" } else { "uses" };
            (
                entry.kind.as_str(),
                entry.label(),
                format!("{count} {word}"),
                entry.place(),
            )
        })
        .collect();
    let width = |of: fn(&(&str, String, String, String)) -> usize| {
        rows.iter().map(of).max().unwrap_or_default()
    };
    let kinds = width(|row| row.0.len());
    let labels = width(|row| row.1.chars().count());
    let counts = width(|row| row.2.len());
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for (kind, label, count, place) in &rows {
        writeln!(
            stdout,
            "{kind:kinds$}  {label:labels$}  {count:counts$}  {place}"
        )?;
    }
    if !rows.is_empty() {
        writeln!(stdout, "\n{NOT_COUNTED}")?;
    }
    stdout.flush()
}

fn write_json(entries: &[Entry]) -> io::Result<()> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for entry in entries {
        serde_json::to_writer(&mut stdout, entry)?;
        stdout.write_all(b"\n")?;
    }
    stdout.flush()
}
