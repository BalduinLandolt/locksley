//! The output of `locksley check`.

use std::{
    collections::HashSet,
    fmt::Write as _,
    io::{self, Write},
    path::Path,
};

use locksley_syntax::lint::{self, Level};
use serde::Serialize;

use crate::analyze::Found;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// Blocks in the shape of rustc's messages, and a summary.
    Text,
    /// One JSON object per line.
    Json,
}

impl Format {
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "text" => Ok(Self::Text),
            "json" => Ok(Self::Json),
            other => Err(format!("--format is text or json, not `{other}`")),
        }
    }
}

/// Writes findings to stdout and counts them.
pub(crate) struct Reporter {
    format: Format,
    /// Whether fixes were applied: one that is left could not be.
    fixed: bool,
    /// The lints whose default level is explained already.
    explained: HashSet<&'static str>,
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
}

#[derive(Serialize)]
struct Record<'a> {
    file: &'a str,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    level: &'static str,
    /// `null` for a compile error.
    lint: Option<&'static str>,
    message: &'a str,
    help: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    fix: Option<RecordFix<'a>>,
}

/// Byte offsets into the file.
#[derive(Serialize)]
struct RecordFix<'a> {
    start: usize,
    end: usize,
    replacement: &'a str,
}

impl Reporter {
    pub(crate) fn new(format: Format, fixed: bool) -> Self {
        Self {
            format,
            fixed,
            explained: HashSet::new(),
            errors: 0,
            warnings: 0,
        }
    }

    pub(crate) fn file(
        &mut self,
        path: &Path,
        source: &str,
        findings: &[(Found, Level)],
    ) -> io::Result<()> {
        let lines = Lines::new(source);
        let path = path.display().to_string();
        let mut stdout = io::stdout().lock();
        for (found, level) in findings {
            let word = match level {
                Level::Deny => {
                    self.errors += 1;
                    "error"
                }
                _ => {
                    self.warnings += 1;
                    "warning"
                }
            };
            let start = lines.position(found.range.start);
            match self.format {
                Format::Text => {
                    let text = self.text(&path, start, word, found);
                    stdout.write_all(text.as_bytes())?;
                }
                Format::Json => {
                    let end = lines.position(found.range.end);
                    let record = Record {
                        file: &path,
                        line: start.0,
                        column: start.1,
                        end_line: end.0,
                        end_column: end.1,
                        level: word,
                        lint: found.lint,
                        message: &found.message,
                        help: &found.help,
                        fix: found.fix.as_ref().map(|fix| RecordFix {
                            start: fix.range.start,
                            end: fix.range.end,
                            replacement: &fix.replacement,
                        }),
                    };
                    serde_json::to_writer(&mut stdout, &record)?;
                    stdout.write_all(b"\n")?;
                }
            }
        }
        Ok(())
    }

    fn text(
        &mut self,
        path: &str,
        (line, column): (usize, usize),
        level: &str,
        found: &Found,
    ) -> String {
        let mut text = level.to_owned();
        if let Some(lint) = found.lint {
            let _ = write!(text, "[{lint}]");
        }
        let _ = writeln!(text, ": {}", found.message);
        let _ = writeln!(text, "  --> {path}:{line}:{column}");
        for help in &found.help {
            // A help can quote source of several lines.
            let help: Vec<&str> = help.lines().collect();
            let _ = writeln!(text, "   = help: {}", help.join("\n           "));
        }
        if found.fix.is_some() {
            text.push_str(if self.fixed {
                "   = note: its fix could not be applied\n"
            } else {
                "   = note: fixable with `locksley check --fix`\n"
            });
        }
        if let Some(lint) = found.lint.and_then(lint::find)
            && self.explained.insert(lint.name)
        {
            let _ = writeln!(
                text,
                "   = note: `{}` is {} by default; set it in locksley.toml, [lints]",
                lint.name,
                lint.default.as_str()
            );
        }
        text.push('\n');
        text
    }

    /// Writes the summary line of the text output, if there is something to sum up.
    pub(crate) fn finish(&self) -> io::Result<()> {
        let counts: Vec<String> = [(self.errors, "error"), (self.warnings, "warning")]
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, word)| format!("{count} {word}{}", if count == 1 { "" } else { "s" }))
            .collect();
        if self.format == Format::Text && !counts.is_empty() {
            writeln!(io::stdout().lock(), "{}", counts.join(", "))?;
        }
        Ok(())
    }
}

pub(crate) struct Lines<'s> {
    source: &'s str,
    starts: Vec<usize>,
}

impl<'s> Lines<'s> {
    pub(crate) fn new(source: &'s str) -> Self {
        let newlines = source.match_indices('\n').map(|(index, _)| index + 1);
        Self {
            source,
            starts: std::iter::once(0).chain(newlines).collect(),
        }
    }

    /// The 1-based line and column (in chars) of a byte offset.
    pub(crate) fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.starts.partition_point(|start| *start <= offset);
        let start = self.starts[line - 1];
        let before = self.source.get(start..offset).unwrap_or_default();
        // An editor does not count a byte order mark.
        let column = before.trim_start_matches('\u{feff}').chars().count();
        (line, column + 1)
    }
}
