//! `locksley fmt`.

use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use locksley_fmt::{FileError, Formatted, Options, format_file};

use crate::{
    args::{Arg, Args, or_current_directory},
    argument_error,
    config::Config,
    files::{rust_files, write_atomically},
    print_help,
};

const USAGE: &str = "\
usage: locksley fmt [--check] [--max-width N] [--config FILE] [PATH...]

Formats the Locksley templates (html! and html_lazy! bodies) in Rust files. A PATH is a
file or a directory; directories are searched for .rs files (skipping `target` and
directories starting with `.`). Without a PATH the current directory is formatted.

  --check          write nothing; list the files that would change
  --max-width N    maximum line width (default: `max_width` in locksley.toml, or 100)
  --config FILE    the configuration, instead of the nearest locksley.toml from the
                   current directory upwards

Exit status: 0 on success, 1 if --check found a file that would change, 2 on errors
(bad arguments or configuration, unreadable files, templates with syntax errors).";

struct FmtArgs {
    check: bool,
    options: Options,
    paths: Vec<PathBuf>,
}

fn parse_args(args: Vec<OsString>) -> Result<Option<FmtArgs>, String> {
    let mut args = Args::new(args);
    let mut check = false;
    let mut max_width = None;
    let mut config = None;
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
            "--check" => check = true,
            "-h" | "--help" => return Ok(None),
            "--max-width" => max_width = Some(parse_width(&args.text(&name)?)?),
            "--config" => config = Some(PathBuf::from(args.value(&name)?)),
            _ => return Err(format!("unknown option `{name}`")),
        }
    }
    let config = Config::load(config)?;
    let mut options = Options::default();
    if let Some(max_width) = max_width.or(config.max_width) {
        options.max_width = max_width;
    }
    Ok(Some(FmtArgs {
        check,
        options,
        paths: or_current_directory(paths),
    }))
}

fn parse_width(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(width) if width > 0 => Ok(width),
        _ => Err(format!(
            "--max-width needs a positive number, not `{value}`"
        )),
    }
}

pub(crate) fn run(args: Vec<OsString>) -> ExitCode {
    let args = match parse_args(args) {
        Ok(Some(args)) => args,
        Ok(None) => return print_help(USAGE),
        Err(message) => return argument_error(&message, "fmt"),
    };

    let (files, mut errors) = rust_files(&args.paths);
    let mut would_change = false;
    let stdout = io::stdout();
    for path in files {
        let outcome = fmt_file(&path, &args);
        if outcome.changed && args.check {
            would_change = true;
            let _ = writeln!(stdout.lock(), "{}", path.display());
        }
        errors |= outcome.errors;
    }

    if errors {
        ExitCode::from(2)
    } else if would_change {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

struct Outcome {
    /// The file changed (in `--check` mode: would change).
    changed: bool,
    /// An error or problem was printed to stderr.
    errors: bool,
}

const FAILED: Outcome = Outcome {
    changed: false,
    errors: true,
};

/// Formats one file; problems and errors go to stderr.
fn fmt_file(path: &Path, args: &FmtArgs) -> Outcome {
    let report = |message: &dyn std::fmt::Display| eprintln!("{}: {message}", path.display());
    let source = match fs::read_to_string(path) {
        Ok(source) => source,
        Err(error) => {
            report(&error);
            return FAILED;
        }
    };

    // `format_file` runs on its own thread with a large stack and turns a panic (a bug)
    // into an error, so one file cannot stop the run.
    let Formatted { output, problems } = match format_file(&source, &args.options) {
        Ok(formatted) => formatted,
        Err(FileError::Lex {
            line: Some(line),
            column: Some(column),
            message,
        }) => {
            eprintln!(
                "{}:{line}:{column}: the file does not lex as Rust: {message}",
                path.display()
            );
            return FAILED;
        }
        Err(error) => {
            report(&error);
            return FAILED;
        }
    };

    let changed = output != source;
    if changed
        && !args.check
        && let Err(error) = write_atomically(path, &output)
    {
        report(&error);
        return FAILED;
    }
    for problem in &problems {
        eprintln!("{}:{problem}", path.display());
    }
    Outcome {
        changed,
        errors: !problems.is_empty(),
    }
}
