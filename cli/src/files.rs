//! Finding and writing Rust files.

use std::{
    collections::HashSet,
    fmt, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use locksley_fmt::FileError;

/// The Rust files under `paths`, each once (a file can be named twice, or reached through a
/// symlink), and whether something could not be read (reported on stderr).
pub(crate) fn rust_files(paths: &[PathBuf]) -> (Vec<PathBuf>, bool) {
    let mut errors = false;
    let mut files = Vec::new();
    for path in paths {
        collect(path, true, &mut files, &mut errors);
    }
    let mut seen = HashSet::new();
    files.retain(|path| seen.insert(fs::canonicalize(path).unwrap_or_else(|_| path.clone())));
    (files, errors)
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
            complain(format_args!("{}: not a file or directory", path.display()));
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
    complain(format_args!("{}: {error}", path.display()));
    *errors = true;
}

/// Writes a line to stderr. Unlike with `eprintln!`, the work goes on when nobody reads it.
pub(crate) fn complain(message: fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "{message}");
}

pub(crate) fn print_file_error(path: &Path, error: &FileError) {
    match error {
        FileError::Lex {
            line: Some(line),
            column: Some(column),
            ..
        } => complain(format_args!("{}:{line}:{column}: {error}", path.display())),
        _ => complain(format_args!("{}: {error}", path.display())),
    }
}

/// Writes `contents` to a new temporary file (unpredictable name, created exclusively)
/// next to the file, syncs it and renames it over the file, so an interrupted run never
/// leaves a partial file. A symlink is resolved first, so its target is replaced and the
/// link stays. The file keeps its permissions; a read-only file is not written. The
/// rewritten file is a new inode, so hard links to the old one keep the old content.
pub(crate) fn write_atomically(path: &Path, contents: &str) -> io::Result<()> {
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
        .prefix(".locksley-")
        .suffix(".tmp")
        .tempfile_in(directory)?;
    temporary.write_all(contents.as_bytes())?;
    temporary.as_file().sync_all()?;
    fs::set_permissions(temporary.path(), permissions)?;
    temporary.persist(&target).map_err(|error| error.error)?;
    Ok(())
}
