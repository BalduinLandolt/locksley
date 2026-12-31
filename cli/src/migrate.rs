//! `locksley migrate`: templates written for Maud become Locksley's, one call at a time.

mod convert;
mod differences;
mod order;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::{self, Write},
    ops::Range,
    path::{Path, PathBuf},
    process::ExitCode,
};

use locksley_fmt::{FileError, Options};
use locksley_syntax::{check::CheckOptions, find::Library, lint::Level};

use self::{
    convert::{Converted, Outcome, Refusal, Settings, convert, format, obstacle},
    differences::{Differences, OfValue, differences},
};
use crate::{
    analyze::{Found, Lexed, analyze, on_large_stack},
    args::{Arg, Args},
    argument_error,
    calls::{Call, templates},
    check::Levels,
    config::Config,
    files::{complain, print_file_error, rust_files, write_atomically},
    print_help,
    report::{Format, Lines, Reporter},
};

const USAGE: &str = "\
usage: locksley migrate [--write] [--config FILE] [--datastar | --no-datastar]
                        PATH[:LINE]...

Converts templates written for Maud into Locksley's, each written `locksley::html!`, and
reports what is left to do and what renders differently.

  PATH             every template that is visibly Maud's (`maud::html!`, or a `use` of maud)
                   in this file or directory
  PATH:LINE        the templates that start in this line, also where it is not visible whose
                   `html!` it is
  --write          replace the templates in their files, instead of printing them to stdout
  --config FILE    the configuration, instead of the nearest locksley.toml from the
                   current directory upwards
  --datastar       the app enables locksley's feature `datastar`
  --no-datastar    it does not (the default)

A template nested in one that is converted is converted with it. A template with errors left
is converted too: `locksley check` and the compiler report the errors again.

Exit status: 0 without errors, 1 if an error is left or a template was not converted, 2 if
it could not be done (bad arguments or configuration, unreadable files, files that do not lex
as Rust).";

const DIFFERENCES: &str = "https://balduinlandolt.github.io/locksley/reference/coming-from-maud.html\
     #same-code-other-html";

struct MigrateArgs {
    write: bool,
    options: CheckOptions,
    levels: Levels,
    format: Options,
    targets: Vec<Target>,
}

/// A `PATH` or `PATH:LINE`.
struct Target {
    path: PathBuf,
    line: Option<usize>,
}

impl Target {
    fn parse(argument: PathBuf) -> Result<Self, String> {
        // A file can have a `:` in its name.
        if !argument.exists()
            && let Some((path, line)) = argument.to_str().and_then(|text| text.rsplit_once(':'))
            && !line.is_empty()
            && line.bytes().all(|byte| byte.is_ascii_digit())
        {
            let line = line.parse().ok().filter(|line| *line > 0);
            let Some(line) = line else {
                return Err(format!(
                    "`{}`: there is no such line, they count from 1",
                    argument.display()
                ));
            };
            let path = PathBuf::from(path);
            if !path.exists() && Self::parse(path.clone())?.line.is_some() {
                return Err(format!(
                    "`{}`: name the line without a column",
                    argument.display()
                ));
            }
            if path.is_dir() {
                return Err(format!(
                    "`{}`: a line needs a file, not a directory",
                    argument.display()
                ));
            }
            return Ok(Self {
                path,
                line: Some(line),
            });
        }
        Ok(Self {
            path: argument,
            line: None,
        })
    }
}

fn parse_args(args: Vec<OsString>) -> Result<Option<MigrateArgs>, String> {
    let mut args = Args::new(args);
    let mut write = false;
    let mut config = None;
    let mut datastar = None;
    let mut targets = Vec::new();
    while let Some(arg) = args.next()? {
        let name = match arg {
            Arg::Path(path) => {
                targets.push(Target::parse(path)?);
                continue;
            }
            Arg::Option(name) => name,
        };
        match name.as_str() {
            "-h" | "--help" => return Ok(None),
            "--write" => write = true,
            "--config" => config = Some(PathBuf::from(args.value(&name)?)),
            "--datastar" => datastar = Some(true),
            "--no-datastar" => datastar = Some(false),
            _ => return Err(format!("unknown option `{name}`")),
        }
    }
    if targets.is_empty() {
        return Err("name a file, a directory or a line: `src/books.rs:12`".to_owned());
    }
    let config = Config::load(config)?;
    let mut format = Options::default();
    if let Some(max_width) = config.max_width {
        format.max_width = max_width;
    }
    Ok(Some(MigrateArgs {
        write,
        options: CheckOptions {
            datastar: datastar.unwrap_or(config.datastar),
        },
        levels: Levels {
            set: config.lints,
            deny_warnings: false,
        },
        format,
        targets,
    }))
}

pub(crate) fn run(args: Vec<OsString>) -> ExitCode {
    let args = match parse_args(args) {
        Ok(Some(args)) => args,
        Ok(None) => return print_help(USAGE),
        Err(message) => return argument_error(&message, "migrate"),
    };
    match migrate(&args) {
        Ok(status) => status,
        // The reader of the output is gone (`locksley migrate src | head`).
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::from(2),
        Err(error) => {
            complain(format_args!("locksley: {error}"));
            ExitCode::from(2)
        }
    }
}

#[derive(Default)]
struct Selection {
    /// Every template that is visibly Maud's.
    all: bool,
    lines: BTreeSet<usize>,
}

/// The files of `targets` in the order they are named, each once; and whether something could
/// not be read.
fn select(targets: &[Target]) -> (Vec<(PathBuf, Selection)>, bool) {
    let mut failed = false;
    let mut files: Vec<(PathBuf, Selection)> = Vec::new();
    let mut indexes = BTreeMap::new();
    for target in targets {
        let (paths, errors) = rust_files(std::slice::from_ref(&target.path));
        failed |= errors;
        for path in paths {
            let key = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            let index = *indexes.entry(key).or_insert_with(|| {
                files.push((path, Selection::default()));
                files.len() - 1
            });
            let selection = &mut files[index].1;
            match target.line {
                Some(line) => {
                    selection.lines.insert(line);
                }
                None => selection.all = true,
            }
        }
    }
    (files, failed)
}

/// Converts the templates of every file; the error is one of writing the output.
fn migrate(args: &MigrateArgs) -> io::Result<ExitCode> {
    let (files, mut failed) = select(&args.targets);
    let mut report = Report {
        reporter: Reporter::new(Format::Text, false, Box::new(io::stderr())),
        converted: 0,
        refused: 0,
        differs: false,
        dotted: BTreeMap::new(),
        of_values: BTreeMap::new(),
        quoted: BTreeMap::new(),
        moved: BTreeMap::new(),
        macros: BTreeMap::new(),
    };
    let mut printed = Vec::new();
    // Every file is converted, also when nobody reads the report.
    let mut reported = Ok(());
    for (path, selection) in files {
        match migrate_file(&path, &selection, args) {
            Ok(file) => {
                reported = reported.and_then(|()| report.file(&path, &file, args));
                if !args.write {
                    let templates = file.templates.iter();
                    printed.extend(templates.map(|template| {
                        let text = &file.text[template.call.clone()];
                        (location(&path, template.line), text.to_owned())
                    }));
                }
            }
            Err(message) => {
                failed = true;
                message.print(&path);
            }
        }
    }
    let printed = print(&printed);
    reported.and_then(|()| report.finish())?;
    printed?;
    Ok(if failed {
        ExitCode::from(2)
    } else if report.reporter.errors > 0 || report.refused > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn print(templates: &[(String, String)]) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    for (location, text) in templates {
        if templates.len() > 1 {
            writeln!(stdout, "// {location}")?;
        }
        writeln!(stdout, "{text}")?;
    }
    Ok(())
}

fn location(path: &Path, line: usize) -> String {
    format!("{}:{line}", path.display())
}

enum Failure {
    Io(io::Error),
    File(FileError),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<FileError> for Failure {
    fn from(error: FileError) -> Self {
        Self::File(error)
    }
}

impl Failure {
    fn print(&self, path: &Path) {
        match self {
            Self::Io(error) => complain(format_args!("{}: {error}", path.display())),
            Self::File(error) => print_file_error(path, error),
        }
    }
}

struct Migrated {
    text: String,
    /// In source order.
    templates: Vec<Template>,
    /// The lines of what was not converted, with the reasons.
    refused: Vec<(usize, String)>,
    /// What `locksley check` finds in `text`.
    found: Vec<Found>,
}

struct Template {
    /// The line of the call in the file as it was read.
    line: usize,
    /// The call in the new text.
    call: Range<usize>,
    conversion: Converted,
    differences: Differences,
    /// Why it could not be formatted.
    unformatted: Option<String>,
}

fn migrate_file(
    path: &Path,
    selection: &Selection,
    args: &MigrateArgs,
) -> Result<Migrated, Failure> {
    let source = fs::read_to_string(path)?;
    if source.starts_with('\u{feff}') {
        return Err(FileError::ByteOrderMark.into());
    }
    if source.contains('\r') {
        return Err(FileError::CarriageReturn.into());
    }
    let lines = Lines::new(&source);
    let line_of = |offset| lines.position(offset).0;
    let Targets {
        calls,
        bodies,
        chosen,
        mut refused,
        missing,
    } = targets(&source, selection, &line_of)?;

    let reported = |found: &Found| args.levels.of(found.lint) != Level::Allow;
    let settings = Settings {
        options: args.options,
        reported: &reported,
    };
    let mut text = String::new();
    let mut copied = 0;
    let mut done = Vec::new();
    for call in chosen {
        match convert(&source, call.clone(), &bodies, &settings)? {
            Outcome::Converted(conversion) => {
                text.push_str(&source[copied..call.start]);
                let start = text.len();
                text.push_str(&conversion.text);
                copied = call.end;
                done.push((call.start, start, conversion));
            }
            Outcome::Refused(refusal) => refused.push(refusal),
        }
    }
    text.push_str(&source[copied..]);

    let mut templates = Vec::new();
    let mut found = Vec::new();
    // With `--write`, the lines are those of the new text.
    let mut new_calls = calls.clone();
    if !done.is_empty() {
        let starts: Vec<usize> = done.iter().map(|(_, start, _)| *start).collect();
        let (formatted, problems) = format(&text, &starts, &args.format)?;
        let mut unformatted: Vec<Option<String>> = vec![None; done.len()];
        let assembled = Lines::new(&text);
        for problem in problems {
            let at = (problem.line, problem.column);
            let index = starts.partition_point(|start| assembled.position(*start) <= at);
            unformatted[index - 1].get_or_insert(problem.message);
        }
        text = formatted;
        let converted: Vec<(usize, &Converted)> = done
            .iter()
            .map(|(old, _, conversion)| {
                let index = calls.partition_point(|call| call < old);
                (index, conversion)
            })
            .collect();
        let after = on_large_stack(|| after(&text, calls.len(), &converted))?;
        new_calls = after.calls;
        for (index, conversion) in &converted {
            // The nested calls can change their order, so they get the place of the outer one.
            let start = new_calls[*index];
            new_calls[*index..index + conversion.converted.len()].fill(start);
        }
        let templates_after = after.templates.into_iter().zip(unformatted);
        for ((old, _, conversion), ((call, differences), unformatted)) in
            done.into_iter().zip(templates_after)
        {
            templates.push(Template {
                line: line_of(old),
                call,
                conversion,
                differences,
                unformatted,
            });
        }
        found = analyze(&text, args.options)?;
        found.retain(|found| {
            let at = found.range.start;
            // The innermost call decides: a template of Locksley's stays as it was.
            let around = after.marked.iter().rfind(|(call, _)| call.contains(&at));
            reported(found) && around.is_some_and(|(_, converted)| *converted)
        });
    }

    let new_lines = Lines::new(&text);
    let line_after = |refusal: &Refusal| match calls.binary_search(&refusal.call) {
        Ok(index) if args.write => {
            let offset = new_calls[index] + refusal.offset - refusal.call;
            new_lines.position(offset).0
        }
        _ => line_of(refusal.offset),
    };
    let refused = refused
        .into_iter()
        .map(|refusal| (line_after(&refusal), refusal.reason));
    let mut refused: Vec<(usize, String)> = missing.into_iter().chain(refused).collect();
    refused.sort();
    if args.write && !templates.is_empty() {
        write_atomically(path, &text)?;
    }
    Ok(Migrated {
        text,
        templates,
        refused,
        found,
    })
}

struct After {
    /// Where every template starts.
    calls: Vec<usize>,
    /// The converted templates and those nested in them, with whether each was converted.
    marked: Vec<(Range<usize>, bool)>,
    /// Each converted template that was named, with its differences.
    templates: Vec<(Range<usize>, Differences)>,
}

/// Reads the new `text`, which has `count` templates as the old one. `converted` has the index of
/// each converted template, with [`Converted::converted`].
fn after(text: &str, count: usize, converted: &[(usize, &Converted)]) -> Result<After, FileError> {
    let calls = templates(text)?;
    if calls.len() != count {
        return Err(FileError::Internal(
            "the number of templates changed".into(),
        ));
    }
    let place = |call: &Call| call.start()..call.end();
    let mut marked = Vec::new();
    let mut templates = Vec::new();
    for (index, conversion) in converted {
        let flags = &conversion.converted;
        let calls = &calls[*index..index + flags.len()];
        marked.extend(calls.iter().map(place).zip(flags.iter().copied()));
        let differences = differences(text, calls, flags, &conversion.heads)?;
        templates.push((place(&calls[0]), differences));
    }
    Ok(After {
        calls: calls.iter().map(Call::start).collect(),
        marked,
        templates,
    })
}

struct Targets {
    /// Where every template of the file starts, in source order.
    calls: Vec<usize>,
    /// The bodies of the functions and of the templates, in source order.
    bodies: Vec<Range<usize>>,
    /// The calls to convert, in source order; none is nested in another one.
    chosen: Vec<Range<usize>>,
    /// The calls that are named and cannot be converted.
    refused: Vec<Refusal>,
    /// The named lines without a call, with that as the reason.
    missing: Vec<(usize, String)>,
}

fn targets(
    source: &str,
    selection: &Selection,
    line_of: &(dyn Fn(usize) -> usize + Sync),
) -> Result<Targets, FileError> {
    on_large_stack(|| {
        let calls = templates(source)?;
        let functions = Lexed::new(source)?.items.unwrap_or_default().functions;
        let mut bodies: Vec<Range<usize>> = calls
            .iter()
            .map(|call| call.open() + 1..call.end() - 1)
            .chain(functions)
            .collect();
        bodies.sort_by_key(|body| body.start);
        let mut chosen = BTreeSet::new();
        let mut refused = Vec::new();
        let mut missing = Vec::new();
        for line in &selection.lines {
            let in_line = calls.iter().filter(|call| line_of(call.start()) == *line);
            let (locksley, others): (Vec<_>, Vec<_>) =
                in_line.partition(|call| call.invocation.library == Library::Locksley);
            if !others.is_empty() {
                chosen.extend(others.iter().map(|call| call.start()));
            } else if let Some(call) = locksley.first() {
                refused.push(Refusal {
                    call: call.start(),
                    offset: call.start(),
                    reason: "this `html!` is Locksley's already".to_owned(),
                });
            } else {
                missing.push((
                    *line,
                    "found no `html!` that starts in this line".to_owned(),
                ));
            }
        }
        if selection.all {
            for call in &calls {
                let around = call.parent.map(|parent| calls[parent].invocation.library);
                match call.invocation.library {
                    Library::Maud => {
                        chosen.insert(call.start());
                    }
                    // In a template, it is taken for the library of that one.
                    Library::Unknown if around.is_none() && !chosen.contains(&call.start()) => {
                        let reason = obstacle(source, call).unwrap_or_else(|| {
                            "it is not visible here whose `html!` this is: name its line to \
                             convert it"
                                .to_owned()
                        });
                        refused.push(Refusal {
                            call: call.start(),
                            offset: call.start(),
                            reason,
                        });
                    }
                    Library::Unknown | Library::Locksley => {}
                }
            }
        }
        // The nested ones are converted with the one around them.
        let mut end = 0;
        let mut outermost = Vec::new();
        for call in calls.iter().filter(|call| chosen.contains(&call.start())) {
            if call.start() >= end {
                outermost.push(call.start()..call.end());
                end = call.end();
            }
        }
        Ok(Targets {
            calls: calls.iter().map(Call::start).collect(),
            bodies,
            chosen: outermost,
            refused,
            missing,
        })
    })
}

/// Writes to stderr what is left to do and what renders differently.
struct Report {
    reporter: Reporter,
    converted: usize,
    refused: usize,
    /// Whether a warning about a difference was written.
    differs: bool,
    /// The places of what the notes at the end are about.
    dotted: BTreeMap<(String, String), Places>,
    of_values: BTreeMap<OfValue, Places>,
    quoted: BTreeMap<String, Places>,
    moved: BTreeMap<String, Places>,
    macros: BTreeMap<String, Places>,
}

#[derive(Default)]
struct Places(BTreeMap<PathBuf, BTreeSet<usize>>);

impl Places {
    fn add(&mut self, path: &Path, line: usize) {
        self.0.entry(path.to_owned()).or_default().insert(line);
    }

    fn first(&self) -> Option<String> {
        let (path, lines) = self.0.first_key_value()?;
        Some(location(path, *lines.first()?))
    }

    /// `src/books.rs:14, 22`, one line for each file.
    fn text(&self) -> String {
        let mut text = String::new();
        for (path, lines) in &self.0 {
            let lines: Vec<String> = lines.iter().map(ToString::to_string).collect();
            let _ = write!(text, "\n      {}:{}", path.display(), lines.join(", "));
        }
        text
    }
}

impl Report {
    fn file(&mut self, path: &Path, file: &Migrated, args: &MigrateArgs) -> io::Result<()> {
        let lines = Lines::new(&file.text);
        // Without `--write` the new text is nowhere, so the line of the old call is named.
        let position = |template: &Template, offset: usize| {
            if args.write {
                let (line, column) = lines.position(offset);
                (line, Some(column))
            } else {
                (template.line, None)
            }
        };
        let place = |template: &Template, offset: usize| match position(template, offset) {
            (line, Some(column)) => format!("{}:{column}", location(path, line)),
            (line, None) => location(path, line),
        };
        self.converted += file.templates.len();
        self.refused += file.refused.len();
        for (line, reason) in &file.refused {
            writeln!(
                io::stderr(),
                "not converted: {reason}\n  --> {}\n",
                location(path, *line)
            )?;
        }
        for template in &file.templates {
            let call = &template.call;
            for found in &file.found {
                if call.contains(&found.range.start) {
                    let level = args.levels.of(found.lint);
                    let place = place(template, found.range.start);
                    self.reporter.finding(&place, found, level)?;
                }
            }
            for word in &template.conversion.glued {
                let found = Found {
                    range: call.clone(),
                    lint: None,
                    message: format!(
                        "renders differently: Maud drops `{word}`, which is glued to a string"
                    ),
                    help: vec![format!("check that `{word}` belongs there")],
                    fix: None,
                };
                self.difference(&place(template, template.call.start), &found)?;
            }
            for found in &template.differences.warnings {
                self.difference(&place(template, found.range.start), found)?;
            }
            if let Some(reason) = &template.unformatted
                && !file.found.iter().any(|found| found.message == *reason)
            {
                let place = place(template, template.call.start);
                writeln!(
                    io::stderr(),
                    "note: not formatted: {reason}\n  --> {place}\n"
                )?;
            }
            let line = |offset| position(template, offset).0;
            for dotted in &template.conversion.dotted {
                let key = (dotted.class.clone(), dotted.attribute.clone());
                let places = self.dotted.entry(key).or_default();
                places.add(path, line(template.call.start));
            }
            for (kind, offset) in &template.differences.of_values {
                self.of_values
                    .entry(*kind)
                    .or_default()
                    .add(path, line(*offset));
            }
            let mut quoted: HashMap<&str, usize> = HashMap::new();
            for (name, _) in &template.differences.quoted {
                *quoted.entry(name).or_default() += 1;
            }
            for (name, offset) in &template.differences.quoted {
                let before = template.conversion.quoted.get(name).copied();
                if quoted[name.as_str()] > before.unwrap_or(0) {
                    self.quoted
                        .entry(name.clone())
                        .or_default()
                        .add(path, line(*offset));
                }
            }
            for moved in &template.differences.moved {
                let sigil = if moved.block == "id" { '#' } else { '.' };
                let before: Vec<String> = moved
                    .before
                    .iter()
                    .map(|name| format!("`{name}`"))
                    .collect();
                self.moved
                    .entry(format!("`{sigil}{{ .. }}` before {}", before.join(", ")))
                    .or_default()
                    .add(path, line(moved.at));
            }
            for (name, offset) in &template.differences.macros {
                self.macros
                    .entry(name.clone())
                    .or_default()
                    .add(path, line(*offset));
            }
        }
        Ok(())
    }

    /// Writes a warning that something renders differently; the first one links the book.
    fn difference(&mut self, place: &str, found: &Found) -> io::Result<()> {
        let mut found = found.clone();
        if !self.differs {
            found.help.push(format!("see {DIFFERENCES}"));
        }
        self.differs = true;
        self.reporter.finding(place, &found, Level::Warn)
    }

    fn finish(&self) -> io::Result<()> {
        let mut text = String::new();
        for ((class, attribute), places) in &self.dotted {
            let _ = writeln!(
                text,
                "note: `.{class}` after `{attribute}` is a class in Maud, and is written as one:{}",
                places.text()
            );
        }
        if !self.of_values.is_empty() {
            let _ = writeln!(
                text,
                "note: renders differently for some values, see {DIFFERENCES}"
            );
            for (kind, places) in &self.of_values {
                let _ = writeln!(text, "    {}:{}", kind.text(), places.text());
            }
        }
        if !self.moved.is_empty() {
            let _ = writeln!(
                text,
                "note: the code in a moved block runs earlier, which renders differently if it and \
                 the\n      attributes it passes use the same changing state, such as a counter, \
                 see {DIFFERENCES}"
            );
            for (moved, places) in &self.moved {
                let _ = writeln!(text, "    {moved}:{}", places.text());
            }
        }
        if !self.quoted.is_empty() {
            text.push_str("note: quoted names, which nothing checks:\n");
            for (name, places) in &self.quoted {
                if let Some(place) = places.first() {
                    let _ = writeln!(text, "    `{name}` {place}");
                }
            }
        }
        for (name, places) in &self.macros {
            let _ = writeln!(
                text,
                "note: the call is an argument of `{name}!`, which may tell `html!` and \
                 `locksley::html!` apart:{}",
                places.text()
            );
        }
        if !text.is_empty() {
            text.push('\n');
        }
        let plural = |count: usize, word: &str| {
            format!("{count} {word}{}", if count == 1 { "" } else { "s" })
        };
        let _ = writeln!(
            text,
            "{} converted, {} not; {}, {}",
            plural(self.converted, "template"),
            self.refused,
            plural(self.reporter.errors, "error"),
            plural(self.reporter.warnings, "warning"),
        );
        if self.converted > 0 {
            text.push_str(
                "note: this needs Maud 0.28 and locksley's feature `maud`: without them a type \
                 that has\n      Maud's `ToHtml` and `Display` renders its `Display` text, \
                 without an error\n",
            );
        }
        io::stderr().write_all(text.as_bytes())
    }
}
