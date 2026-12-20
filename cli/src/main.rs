//! The `locksley` command line tool. `fmt` formats templates; `check`, `list` and
//! `migrate` are not implemented yet.

use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use locksley_fmt::{FileError, Formatted, Options, format_file};

const USAGE: &str = "\
usage: locksley fmt [--check] [--max-width N] [PATH...]

Formats the Locksley templates (html! and html_lazy! bodies) in Rust files. A PATH is a
file or a directory; directories are searched for .rs files (skipping `target` and
directories starting with `.`). Without a PATH the current directory is formatted.

  --check          write nothing; list the files that would change
  --max-width N    maximum line width (default 100)

Exit status: 0 on success, 1 if --check found a file that would change, 2 on errors
(bad arguments, unreadable files, templates with syntax errors).

Not implemented yet: locksley check, locksley list, locksley migrate.";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_ref().and_then(|arg| arg.to_str()) {
        Some("fmt") => fmt(args.collect()),
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(command @ ("check" | "list" | "migrate")) => {
            eprintln!("locksley {command}: not implemented yet");
            ExitCode::from(2)
        }
        _ => usage_error(None),
    }
}

fn usage_error(message: Option<&str>) -> ExitCode {
    if let Some(message) = message {
        eprintln!("locksley: {message}");
    }
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// The arguments of `locksley fmt`.
struct FmtArgs {
    check: bool,
    options: Options,
    paths: Vec<PathBuf>,
}

fn parse_fmt_args(args: Vec<OsString>) -> Result<Option<FmtArgs>, String> {
    let mut parsed = FmtArgs {
        check: false,
        options: Options::default(),
        paths: Vec::new(),
    };
    let mut args = args.into_iter();
    let mut options_done = false;
    while let Some(arg) = args.next() {
        let text = arg.to_str().unwrap_or_default();
        if options_done || !text.starts_with('-') || text == "-" {
            parsed.paths.push(PathBuf::from(arg));
            continue;
        }
        match text {
            "--" => options_done = true,
            "--check" => parsed.check = true,
            "-h" | "--help" => return Ok(None),
            "--max-width" => {
                let value = args
                    .next()
                    .ok_or("--max-width needs a value")?
                    .to_string_lossy()
                    .into_owned();
                parsed.options.max_width = parse_width(&value)?;
            }
            _ => match text.strip_prefix("--max-width=") {
                Some(value) => parsed.options.max_width = parse_width(value)?,
                None => return Err(format!("unknown option `{text}`")),
            },
        }
    }
    if parsed.paths.is_empty() {
        parsed.paths.push(PathBuf::from("."));
    }
    Ok(Some(parsed))
}

fn parse_width(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(width) if width > 0 => Ok(width),
        _ => Err(format!(
            "--max-width needs a positive number, not `{value}`"
        )),
    }
}

fn fmt(args: Vec<OsString>) -> ExitCode {
    let args = match parse_fmt_args(args) {
        Ok(Some(args)) => args,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => return usage_error(Some(&message)),
    };

    let mut errors = false;
    let mut files = Vec::new();
    for path in &args.paths {
        collect(path, true, &mut files, &mut errors);
    }
    // A file reached twice (named twice, or through a symlink) is formatted once.
    let mut seen = std::collections::HashSet::new();
    files.retain(|path| seen.insert(fs::canonicalize(path).unwrap_or_else(|_| path.clone())));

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

/// Collects the `.rs` files under `path` in sorted order. A file named explicitly is
/// taken whatever its extension. An entry that cannot be read is reported with its own
/// path (and sets `errors`); the walk goes on.
fn collect(path: &Path, explicit: bool, files: &mut Vec<PathBuf>, errors: &mut bool) {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => return report_io(path, &error, errors),
    };
    if metadata.is_file() {
        if explicit || path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path.to_owned());
        }
        return;
    }
    if !metadata.is_dir() {
        if explicit {
            eprintln!("{}: not a file or directory", path.display());
            *errors = true;
        }
        return;
    }
    let mut entries = Vec::new();
    match fs::read_dir(path) {
        Ok(read) => {
            for entry in read {
                match entry {
                    Ok(entry) => entries.push(entry),
                    Err(error) => report_io(path, &error, errors),
                }
            }
        }
        Err(error) => return report_io(path, &error, errors),
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let entry_path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                report_io(&entry_path, &error, errors);
                continue;
            }
        };
        if file_type.is_dir() {
            if name != "target" && !name.starts_with('.') {
                collect(&entry_path, false, files, errors);
            }
        } else if (file_type.is_file() || file_type.is_symlink()) && name.ends_with(".rs") {
            // Symlinks to files are followed, symlinks to directories are not.
            if entry_path.is_file() {
                files.push(entry_path);
            }
        }
    }
}

fn report_io(path: &Path, error: &io::Error, errors: &mut bool) {
    eprintln!("{}: {error}", path.display());
    *errors = true;
}

/// What happened to one file.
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

/// Writes `contents` to a new temporary file (unpredictable name, created exclusively)
/// next to the file, syncs it and renames it over the file, so an interrupted run never
/// leaves a partial file. A symlink is resolved first, so its target is replaced and the
/// link stays. The file keeps its permissions; a read-only file is not written. The
/// rewritten file is a new inode, so hard links to the old one keep the old content.
fn write_atomically(path: &Path, contents: &str) -> io::Result<()> {
    let target = fs::canonicalize(path)?;
    let permissions = fs::metadata(&target)?.permissions();
    if permissions.readonly() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is read-only; it is left unchanged",
        ));
    }
    let directory = target.parent().unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::Builder::new()
        .prefix(".locksley-fmt-")
        .suffix(".tmp")
        .tempfile_in(directory)?;
    temporary.write_all(contents.as_bytes())?;
    temporary.as_file().sync_all()?;
    fs::set_permissions(temporary.path(), permissions)?;
    temporary.persist(&target).map_err(|error| error.error)?;
    Ok(())
}
