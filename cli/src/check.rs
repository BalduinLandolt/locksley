//! `locksley check`.

use std::{
    ffi::OsString,
    fmt::Write as _,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use locksley_fmt::{FileError, Options};
use locksley_syntax::{
    check::CheckOptions,
    lint::{Level, REGISTRY},
};

use crate::{
    analyze::{Found, analyze},
    args::{Arg, Args, or_current_directory},
    argument_error,
    config::{Config, lint_name},
    files::{rust_files, write_atomically},
    fix::{Fixed, fix},
    print_help,
    report::{Format, Reporter},
};

const USAGE: &str = "\
usage: locksley check [--config FILE] [--datastar | --no-datastar] [--format text|json]
                      [--fix] [-W LINT] [-A LINT] [-D LINT] [-D warnings] [PATH...]

Reports what the macros reject and what the lints find in the templates, js! and ids! of
Rust files. A PATH is a file or a directory; directories are searched for .rs files
(skipping `target` and directories starting with `.`). Without a PATH the current
directory is checked.

  --config FILE    the configuration, instead of the nearest locksley.toml from the
                   current directory upwards
  --datastar       the app enables locksley's feature `datastar`
  --no-datastar    it does not (the default)
  --format FORMAT  text (the default), or json: one object per line
  --fix            apply the fixes of what is reported, format the changed templates as
                   `locksley fmt` does, and report the rest
  -W LINT          report the lint as a warning
  -A LINT          allow it: do not report it
  -D LINT          deny it: report it as an error
  -D warnings      report every warning as an error

A comment before an element, an attribute or a statement allows a lint there:
  // locksley: allow(lint_name) the reason

Exit status: 0 without errors, 1 with an error or a denied lint, 2 if the check could not
be done (bad arguments or configuration, unreadable files, files that do not lex as Rust).";

fn help() -> String {
    let width = REGISTRY.iter().map(|lint| lint.name.len()).max();
    let mut text = format!("{USAGE}\n\nLints:\n");
    for lint in REGISTRY {
        let _ = write!(
            text,
            "\n  {:width$}  {:5}  {}",
            lint.name,
            lint.default.as_str(),
            lint.summary,
            width = width.unwrap_or_default()
        );
    }
    text
}

/// The arguments of `locksley check`, with the configuration applied.
struct CheckArgs {
    options: CheckOptions,
    levels: Levels,
    format: Format,
    fix: bool,
    fmt: Options,
    paths: Vec<PathBuf>,
}

struct Levels {
    /// What the configuration and the flags set; the last one counts.
    set: Vec<(&'static str, Level)>,
    deny_warnings: bool,
}

impl Levels {
    /// The level of a lint; a compile error (`None`) is always denied.
    fn of(&self, lint: Option<&str>) -> Level {
        let Some(name) = lint else {
            return Level::Deny;
        };
        let set = self.set.iter().rev().find(|(set, _)| *set == name);
        let level = set.map(|(_, level)| *level).unwrap_or_else(|| {
            locksley_syntax::lint::find(name).map_or(Level::Warn, |lint| lint.default)
        });
        match level {
            Level::Warn if self.deny_warnings => Level::Deny,
            level => level,
        }
    }
}

fn parse_args(args: Vec<OsString>) -> Result<Option<CheckArgs>, String> {
    let mut args = Args::new(args);
    let mut config = None;
    let mut datastar = None;
    let mut format = Format::Text;
    let mut fix = false;
    let mut flags = Vec::new();
    let mut deny_warnings = false;
    let mut paths = Vec::new();
    while let Some(arg) = args.next()? {
        let name = match arg {
            Arg::Path(path) => {
                paths.push(path);
                continue;
            }
            Arg::Option(name) => name,
        };
        match name.as_str() {
            "-h" | "--help" => return Ok(None),
            "--config" => config = Some(PathBuf::from(args.value(&name)?)),
            "--fix" => fix = true,
            "--datastar" => datastar = Some(true),
            "--no-datastar" => datastar = Some(false),
            "--format" => {
                format = match args.text(&name)?.as_str() {
                    "text" => Format::Text,
                    "json" => Format::Json,
                    other => return Err(format!("--format is text or json, not `{other}`")),
                }
            }
            "-W" | "-A" | "-D" => {
                let level = match name.as_str() {
                    "-W" => Level::Warn,
                    "-A" => Level::Allow,
                    _ => Level::Deny,
                };
                match args.text(&name)?.as_str() {
                    "warnings" if level == Level::Deny => deny_warnings = true,
                    "warnings" => return Err("`warnings` goes only with -D".to_owned()),
                    lint => flags.push((lint_name(lint)?, level)),
                }
            }
            _ => return Err(format!("unknown option `{name}`")),
        }
    }
    let config = Config::load(config)?;
    let mut fmt = Options::default();
    if let Some(max_width) = config.max_width {
        fmt.max_width = max_width;
    }
    let mut set = config.lints;
    set.extend(flags);
    Ok(Some(CheckArgs {
        options: CheckOptions {
            datastar: datastar.unwrap_or(config.datastar),
        },
        levels: Levels { set, deny_warnings },
        format,
        fix,
        fmt,
        paths: or_current_directory(paths),
    }))
}

pub(crate) fn run(args: Vec<OsString>) -> ExitCode {
    let args = match parse_args(args) {
        Ok(Some(args)) => args,
        Ok(None) => return print_help(&help()),
        Err(message) => return argument_error(&message, "check"),
    };
    match check(&args) {
        Ok(status) => status,
        // The reader of the output is gone (`locksley check | head`).
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::from(2),
        Err(error) => {
            eprintln!("locksley: {error}");
            ExitCode::from(2)
        }
    }
}

/// Checks every file; the error is one of writing the output.
fn check(args: &CheckArgs) -> io::Result<ExitCode> {
    let (files, mut failed) = rust_files(&args.paths);
    let mut reporter = Reporter::new(args.format, args.fix);
    let mut unquoted = false;
    for path in files {
        let mut source = match fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("{}: {error}", path.display());
                failed = true;
                continue;
            }
        };
        let mut found = match analyze(&source, args.options) {
            Ok(found) => found,
            Err(error) => {
                failed = true;
                match &error {
                    FileError::Lex {
                        line: Some(line),
                        column: Some(column),
                        ..
                    } => eprintln!("{}:{line}:{column}: {error}", path.display()),
                    _ => eprintln!("{}: {error}", path.display()),
                }
                continue;
            }
        };
        if args.fix {
            match fix_file(&path, &source, &found, args) {
                Ok(None) => {}
                Ok(Some(fixed)) => {
                    let count = fixed.applied.len();
                    let word = if count == 1 { "fix" } else { "fixes" };
                    eprintln!("{}: {count} {word} applied", path.display());
                    unquoted |= fixed.applied.contains(&Some("quoted_checkable_name"));
                    source = fixed.source;
                    found = fixed.found;
                }
                Err(message) => {
                    eprintln!("{}: {message}", path.display());
                    failed = true;
                }
            }
        }
        let findings: Vec<_> = found
            .into_iter()
            .map(|found| {
                let level = args.levels.of(found.lint);
                (found, level)
            })
            .filter(|(_, level)| *level != Level::Allow)
            .collect();
        reporter.file(&path, &source, &findings)?;
    }
    if unquoted {
        eprintln!(
            "a name without quotes needs its constant (`class::PANEL`, `id::BOOKS`): compile \
             to see which are missing"
        );
    }
    reporter.finish()?;
    Ok(if failed {
        ExitCode::from(2)
    } else if reporter.errors > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

/// Applies the fixes of what is reported in a file and writes it; `None` if there are none.
fn fix_file(
    path: &Path,
    source: &str,
    found: &[Found],
    args: &CheckArgs,
) -> Result<Option<Fixed>, String> {
    let reported = |found: &Found| args.levels.of(found.lint) != Level::Allow;
    if !found
        .iter()
        .any(|found| found.fix.is_some() && reported(found))
    {
        return Ok(None);
    }
    // The formatter refuses these, and a fixed template has to be formatted.
    if source.starts_with('\u{feff}') {
        return Err(format!("{}; it is not fixed", FileError::ByteOrderMark));
    }
    if source.contains('\r') {
        return Err(format!("{}; it is not fixed", FileError::CarriageReturn));
    }
    let fixed = fix(source, found.to_vec(), reported, args.options, &args.fmt)
        .map_err(|error| error.to_string())?;
    if fixed.applied.is_empty() {
        return Ok(None);
    }
    write_atomically(path, &fixed.source).map_err(|error| error.to_string())?;
    Ok(Some(fixed))
}
