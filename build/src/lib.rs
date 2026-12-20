//! Locksley's build step for an app's JS functions: checks the action files and writes
//! one Rust stub per export, which `js!` calls for `@name(..)`.
//!
//! The action-file rules and the JSDoc kinds:
//! <https://balduinlandolt.github.io/locksley/how-to/js-actions.html>.
//!
//! ```no_run
//! // build.rs
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
//!     locksley_build::actions("static/js/actions")
//!         .entry("static/js/app.js")
//!         .write(out_dir.join("actions.rs"))?;
//!     Ok(())
//! }
//! ```
//!
//! ```ignore
//! // src/lib.rs: `js!` resolves `@name(..)` to `action::name`.
//! mod action {
//!     include!(concat!(env!("OUT_DIR"), "/actions.rs"));
//! }
//! ```

mod analyze;
mod jsdoc;

use std::fmt::{self, Write as _};
use std::fs;
use std::path::{Path, PathBuf};

use analyze::Action;

/// The JS action files in `dir`: every `*.js` file directly inside it.
///
/// A relative path is resolved against the current directory, which in a build script is
/// the package's root.
pub fn actions(dir: impl Into<PathBuf>) -> Actions {
    Actions {
        dir: dir.into(),
        entry: None,
    }
}

/// The build step's configuration, from [`actions`].
#[derive(Debug, Clone)]
pub struct Actions {
    dir: PathBuf,
    entry: Option<PathBuf>,
}

impl Actions {
    /// Also checks that the entry module (`static/js/app.js`, the one script the page
    /// loads, which registers the actions with Datastar) imports every action file with a
    /// relative specifier (`import * as menu from "./actions/menu.js"`). A file it does
    /// not import would compile and fail at run time with Datastar's `UndefinedAction`.
    #[must_use]
    pub fn entry(mut self, path: impl Into<PathBuf>) -> Self {
        self.entry = Some(path.into());
        self
    }

    /// The generated Rust code (the stubs), without writing anything or printing
    /// `cargo:` lines.
    ///
    /// # Errors
    ///
    /// Every problem in the directory, the action files and the entry module, as one
    /// [`Error`].
    pub fn generate(&self) -> Result<String, Error> {
        self.run().1
    }

    /// For `build.rs`: prints `cargo:rerun-if-changed` for the directory, each action
    /// file and the entry module, generates the stubs and writes them to `out` (only when
    /// the content changed).
    ///
    /// # Errors
    ///
    /// Every problem in the input as one [`Error`] (its `Display` and `Debug` are the
    /// build error message), or a failed write.
    pub fn write(&self, out: impl AsRef<Path>) -> Result<(), Error> {
        let (inputs, result) = self.run();
        for input in &inputs {
            println!("cargo:rerun-if-changed={}", input.display());
        }
        let code = result?;
        let out = out.as_ref();
        if fs::read_to_string(out).ok().as_deref() == Some(code.as_str()) {
            return Ok(());
        }
        fs::write(out, code).map_err(|error| {
            Error::one(Diagnostic::new(
                display_path(out),
                None,
                format!("cannot write the generated stubs: {error}"),
            ))
        })
    }

    /// The files to watch, and the code or the errors.
    fn run(&self) -> (Vec<PathBuf>, Result<String, Error>) {
        let mut inputs = vec![self.dir.clone()];
        inputs.extend(self.entry.iter().cloned());
        let files = match action_files(&self.dir) {
            Ok(files) => files,
            Err(diagnostic) => return (inputs, Err(Error::one(diagnostic))),
        };
        inputs.extend(files.iter().cloned());

        let mut diagnostics = Vec::new();
        // The directory and the file names are written into the generated Rust (the
        // header and each stub's doc line), so they must not carry a line break or
        // anything else that could end the comment.
        let dir = display_path(&self.dir);
        if dir.chars().any(char::is_control) {
            diagnostics.push(
                Diagnostic::new(
                    dir.escape_debug().to_string(),
                    None,
                    "the JS action directory's path contains a control character".to_owned(),
                )
                .help("the path appears in the generated Rust comments: rename the directory"),
            );
        }
        let mut actions: Vec<Action> = Vec::new();
        // Files rejected for their name are left out of the entry check too.
        let mut accepted = Vec::new();
        for file in &files {
            if let Some(name) = unsafe_file_name(file) {
                diagnostics.push(
                    Diagnostic::new(
                        format!("{}/{}", dir.escape_debug(), name),
                        None,
                        "an action file name has characters other than ASCII letters, digits, `.`, `_` and `-`".to_owned(),
                    )
                    .help("the name appears in the generated Rust doc comments: rename the file"),
                );
                continue;
            }
            analyze::file(file, &mut actions, &mut diagnostics);
            accepted.push(file.clone());
        }
        duplicates(&actions, &mut diagnostics);
        if let Some(entry) = &self.entry {
            analyze::entry(entry, &accepted, &mut diagnostics);
        }
        if diagnostics.is_empty() {
            (inputs, Ok(emit(&self.dir, &actions)))
        } else {
            (inputs, Err(Error { diagnostics }))
        }
    }
}

/// The `*.js` files directly in `dir`, sorted by name.
fn action_files(dir: &Path) -> Result<Vec<PathBuf>, Diagnostic> {
    let entries = fs::read_dir(dir).map_err(|error| {
        Diagnostic::new(
            display_path(dir),
            None,
            format!("cannot read the JS action directory: {error}"),
        )
    })?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            Diagnostic::new(
                display_path(dir),
                None,
                format!("cannot read the JS action directory: {error}"),
            )
        })?;
        let path = entry.path();
        if path.is_file() && path.extension().is_some_and(|extension| extension == "js") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// The file name, escaped for a message, if it has characters outside
/// `[A-Za-z0-9._-]` (or is not UTF-8).
fn unsafe_file_name(file: &Path) -> Option<String> {
    let name = file.file_name()?;
    match name.to_str() {
        Some(name)
            if name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) =>
        {
            None
        }
        Some(name) => Some(name.escape_debug().to_string()),
        None => Some(name.to_string_lossy().escape_debug().to_string()),
    }
}

/// A name exported twice (in one file or across files) is an error at each later export.
fn duplicates(actions: &[Action], diagnostics: &mut Vec<Diagnostic>) {
    for (index, action) in actions.iter().enumerate() {
        if let Some(first) = actions[..index].iter().find(|a| a.name == action.name) {
            diagnostics.push(
                Diagnostic::new(
                    action.file.clone(),
                    Some(action.position),
                    format!("the action `{}` is exported twice", action.name),
                )
                .help(format!(
                    "the first export is at {}:{}:{}; Datastar keeps one action per name, so rename one",
                    first.file, first.position.0, first.position.1
                )),
            );
        }
    }
}

/// The generated file: a header and one stub per action, in file order and, within a
/// file, in source order.
fn emit(dir: &Path, actions: &[Action]) -> String {
    let mut out = format!(
        "// Generated by locksley-build from the JS action files in `{}`. Do not edit.\n",
        display_path(dir)
    );
    for action in actions {
        out.push('\n');
        stub(&mut out, action);
    }
    out
}

const JS: &str = "::locksley::js";

/// One stub, formatted as rustfmt formats it (parameters always break: with one
/// parameter the signature line already exceeds rustfmt's width of 100).
fn stub(out: &mut String, action: &Action) {
    let mut signature = format!("{}({}", action.name, action.context);
    for param in &action.params {
        let _ = write!(signature, ", {}", param.name);
    }
    signature.push(')');
    let _ = writeln!(
        out,
        "/// `{signature}`, `{}:{}`.",
        action.file, action.position.0
    );
    if !action.doc.is_empty() {
        let _ = writeln!(out, "///\n/// {}", action.doc);
    }
    out.push_str("#[allow(non_snake_case, reason = \"the JS function's name\")]\n");
    out.push_str("#[allow(clippy::too_many_arguments, reason = \"one per JS argument\")]\n");
    let ret = format!("{JS}::Call<{JS}::{}>", action.returns.name());
    if action.params.is_empty() {
        // rustfmt keeps the signature on one line up to 100 columns, then moves the `{`
        // to its own line (while the rest fits in 101, as rustfmt measures it), then
        // the return type.
        let head = format!("pub(crate) fn {}() -> {ret}", action.name);
        if head.len() + 2 <= 100 {
            let _ = writeln!(out, "{head} {{");
        } else if head.len() <= 101 {
            let _ = writeln!(out, "{head}\n{{");
        } else {
            let _ = writeln!(out, "pub(crate) fn {}()\n-> {ret} {{", action.name);
        }
    } else {
        let _ = writeln!(out, "pub(crate) fn {}(", action.name);
        for param in &action.params {
            let _ = writeln!(
                out,
                "    {}: impl {JS}::Arg<{JS}::{}>,",
                param.rust_name,
                param.kind.name()
            );
        }
        let _ = writeln!(out, ") -> {ret} {{");
    }
    let args: Vec<String> = action
        .params
        .iter()
        .map(|param| format!("{}.into_arg()", param.rust_name))
        .collect();
    // rustfmt's default heuristics: a call's arguments and an array's items stay on one
    // line up to 60 characters (`fn_call_width`, `array_width`).
    let items = args.join(", ");
    let call_args = format!("\"{}\", [{items}]", action.name);
    if call_args.len() <= 60 {
        let _ = writeln!(out, "    {JS}::Call::new({call_args})");
    } else {
        let _ = writeln!(out, "    {JS}::Call::new(");
        let _ = writeln!(out, "        \"{}\",", action.name);
        if items.len() <= 60 {
            let _ = writeln!(out, "        [{items}],");
        } else {
            out.push_str("        [\n");
            for arg in &args {
                let _ = writeln!(out, "            {arg},");
            }
            out.push_str("        ],\n");
        }
        out.push_str("    )\n");
    }
    out.push_str("}\n");
}

/// A path as messages and the generated doc comments show it (with `/`).
fn display_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// The build step failed: every problem found, each with its file and position.
///
/// `Display` and `Debug` print the same build error message, so a `build.rs` that returns
/// `Result<(), Box<dyn Error>>` shows it as is.
pub struct Error {
    diagnostics: Vec<Diagnostic>,
}

impl Error {
    fn one(diagnostic: Diagnostic) -> Self {
        Self {
            diagnostics: vec![diagnostic],
        }
    }

    /// The problems, in file order.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.diagnostics.len();
        writeln!(
            f,
            "locksley-build: {count} error{} in the JS action files\n",
            if count == 1 { "" } else { "s" }
        )?;
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            if index > 0 {
                writeln!(f)?;
            }
            write!(f, "{diagnostic}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Error {}

/// One problem: a message at a file (and a line and column when it has one), with help.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    file: String,
    position: Option<(usize, usize)>,
    message: String,
    help: Vec<String>,
}

impl Diagnostic {
    fn new(file: String, position: Option<(usize, usize)>, message: String) -> Self {
        Self {
            file,
            position,
            message,
            help: Vec::new(),
        }
    }

    fn help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
        self
    }

    /// The file, as given to [`actions`] or [`Actions::entry`].
    pub fn file(&self) -> &str {
        &self.file
    }

    /// The 1-based line and column (in characters), if the problem has a position.
    pub fn position(&self) -> Option<(usize, usize)> {
        self.position
    }

    /// The message, without position and help.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "error: {}", self.message)?;
        match self.position {
            Some((line, column)) => writeln!(f, "  --> {}:{line}:{column}", self.file)?,
            None => writeln!(f, "  --> {}", self.file)?,
        }
        for help in &self.help {
            writeln!(f, "   = help: {help}")?;
        }
        Ok(())
    }
}
