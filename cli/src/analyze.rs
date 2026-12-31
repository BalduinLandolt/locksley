//! Everything `locksley check` finds in one file, before levels.

use std::ops::Range;

use locksley_fmt::FileError;
use locksley_syntax::{
    Diagnostic, Fix,
    check::{CheckOptions, check},
    find::{self, Invocation, Kind, Library, MAX_DEPTH, STACK_SIZE},
    ids::parse_ids,
    js::{self, JsMode},
    lint::{self, Finding, Scope, Suppressions},
    parse_maud, parse_str,
};
use proc_macro2::{Span, TokenStream};

use crate::{calls::subtree, html, items::Items};

/// A compile error or the finding of a lint. Offsets are bytes of the file.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    pub(crate) range: Range<usize>,
    /// The lint; `None` for a compile error.
    pub(crate) lint: Option<&'static str>,
    pub(crate) message: String,
    pub(crate) help: Vec<String>,
    pub(crate) fix: Option<Fix>,
}

/// Runs `work` on a file's text on a thread of its own with a large stack, which also drops
/// `proc-macro2`'s source map when it ends.
pub(crate) fn on_large_stack<T: Send>(
    work: impl FnOnce() -> Result<T, FileError> + Send,
) -> Result<T, FileError> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("locksley-file".into())
            .stack_size(STACK_SIZE)
            .spawn_scoped(scope, work)
            .map_err(|error| FileError::Internal(format!("cannot start a thread: {error}")))?
            .join()
            .map_err(|_| FileError::Internal("reading the file panicked".into()))?
    })
}

pub(crate) struct Lexed<'s> {
    /// The source without a byte order mark, which the lexer leaves out of its offsets.
    pub(crate) text: &'s str,
    /// The length of the byte order mark.
    pub(crate) mark: usize,
    pub(crate) tokens: TokenStream,
    pub(crate) invocations: Vec<Invocation>,
    /// `None` for a file that `syn` cannot parse, or that is too deep for it.
    pub(crate) items: Option<Items>,
}

impl<'s> Lexed<'s> {
    /// Call it [`on_large_stack`].
    pub(crate) fn new(source: &'s str) -> Result<Self, FileError> {
        let text = source.strip_prefix('\u{feff}').unwrap_or(source);
        let tokens: TokenStream = text.parse().map_err(|error| FileError::lex(&error, text))?;
        let invocations = find::find(text).map_err(|error| FileError::lex(&error, text))?;
        let items = if find::depth(tokens.clone()) > MAX_DEPTH {
            None
        } else {
            syn::parse2(tokens.clone())
                .ok()
                .map(|file| Items::read(&file))
        };
        Ok(Self {
            text,
            mark: source.len() - text.len(),
            tokens,
            invocations,
            items,
        })
    }
}

/// Analyses the text of a file, in source order.
pub(crate) fn analyze(source: &str, options: CheckOptions) -> Result<Vec<Found>, FileError> {
    on_large_stack(|| analyze_here(source, options))
}

/// How the templates that `locksley migrate` converts are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reading {
    Maud,
    Locksley,
}

/// Analyses the template that starts at `start` and those nested in it, without those of
/// Locksley's. The fixes that write unchecked names are kept.
pub(crate) fn analyze_call(
    source: &str,
    options: CheckOptions,
    start: usize,
    reading: Reading,
) -> Result<Vec<Found>, FileError> {
    on_large_stack(|| {
        let Lexed { tokens, items, .. } = Lexed::new(source)?;
        let items = items.unwrap_or_default();
        let mut analysis = Analysis {
            options,
            migrating: Some(reading),
            comments: lint::suppressions(source, tokens),
            found: Vec::new(),
        };
        if let Some(call) = subtree(source, start)?.first() {
            analysis.invocation(
                &source[call.base..],
                call.base,
                &call.invocation,
                &items.scope(call.open()),
                items.anchors(call.open()),
            );
        }
        analysis
            .found
            .sort_by_key(|found| (found.range.start, found.range.end));
        Ok(analysis.found)
    })
}

fn analyze_here(source: &str, options: CheckOptions) -> Result<Vec<Found>, FileError> {
    let Lexed {
        text,
        mark,
        tokens,
        invocations,
        items,
    } = Lexed::new(source)?;
    let items = items.unwrap_or_default();

    let mut analysis = Analysis {
        options,
        migrating: None,
        comments: lint::suppressions(text, tokens),
        found: Vec::new(),
    };
    for finding in items.findings.clone() {
        analysis.finding(0, finding, &[]);
    }
    for finding in std::mem::take(&mut analysis.comments.findings) {
        analysis.finding(0, finding, &[]);
    }
    for invocation in &invocations {
        analysis.invocation(
            text,
            0,
            invocation,
            &items.scope(invocation.open),
            items.anchors(invocation.open),
        );
    }

    let mut found = analysis.found;
    for found in &mut found {
        shift(&mut found.range, mark);
        if let Some(fix) = &mut found.fix {
            shift(&mut fix.range, mark);
        }
    }
    found.sort_by_key(|found| (found.range.start, found.range.end));
    Ok(found)
}

fn shift(range: &mut Range<usize>, by: usize) {
    range.start += by;
    range.end += by;
}

struct Analysis {
    options: CheckOptions,
    migrating: Option<Reading>,
    comments: Suppressions,
    found: Vec<Found>,
}

impl Analysis {
    /// Checks the `invocation` found in `text`, which starts at `base` in the file. The
    /// `anchors` (offsets of the file) are where a comment covers all of it.
    fn invocation(
        &mut self,
        text: &str,
        base: usize,
        invocation: &Invocation,
        scope: &Scope,
        anchors: &[usize],
    ) {
        if self.migrating.is_some() && invocation.kind != Kind::Template {
            return;
        }
        if invocation.kind == Kind::Js && !self.options.datastar {
            // The macro does not exist without the feature: this is another crate's.
            return;
        }
        if let Some(reason) = invocation.oversized() {
            let open = base + invocation.open;
            self.error(
                open..open + 1,
                format!("the macro's body {reason}; it is not checked"),
            );
            return;
        }
        let body = &text[invocation.body()];
        let base = base + invocation.body().start;
        match invocation.kind {
            Kind::Template => self.template(invocation, body, base, scope),
            Kind::Js => self.js(body, base, scope, anchors),
            Kind::Ids => self.ids(body, base),
        }
    }

    fn template(&mut self, invocation: &Invocation, body: &str, base: usize, scope: &Scope) {
        let stays = self.migrating.is_some() && invocation.library != Library::Maud;
        let parsed = match self.migrating {
            Some(Reading::Maud) if !stays => parse_maud(body),
            _ => parse_str(body),
        };
        let parsed = match parsed {
            Ok(parsed) => parsed,
            Err(error) => {
                let at = base + error.span().byte_range().start;
                return self.error(at..at, format!("the template does not lex: {error}"));
            }
        };
        if !stays {
            self.diagnostics(base, &parsed.diagnostics);
            self.diagnostics(base, &check(&parsed.template, &self.options));
        }
        // What the parser recovered from an error says nothing about the author's code.
        if !stays && parsed.diagnostics.is_empty() {
            let findings = lint::lint(body, &parsed.template, &self.options, scope);
            for finding in findings.into_iter().chain(html::lint(&parsed.template)) {
                self.finding(base, finding, &[]);
            }
        }
        for nested in find::nested(&parsed.template, invocation) {
            self.invocation(body, base, &nested, &Scope::default(), &[]);
        }
    }

    fn js(&mut self, body: &str, base: usize, scope: &Scope, anchors: &[usize]) {
        let Ok(tokens) = body.parse::<TokenStream>() else {
            return;
        };
        let parsed = js::parse_tokens(tokens);
        self.diagnostics(base, &parsed.diagnostics);
        if !parsed.diagnostics.is_empty() {
            return;
        }
        if parsed.block.stmts.is_empty() {
            let empty = js::empty_block(Span::call_site());
            self.found.push(Found {
                range: base - 1..base + body.len() + 1,
                lint: None,
                message: empty.message,
                help: empty.help,
                fix: None,
            });
            return;
        }
        self.diagnostics(base, &js::check(&parsed.block, JsMode::Standalone, "js!"));
        for finding in lint::lint_js(body, &parsed.block, scope) {
            self.finding(base, finding, anchors);
        }
    }

    fn ids(&mut self, body: &str, base: usize) {
        let Ok(tokens) = body.parse::<TokenStream>() else {
            return;
        };
        let (entries, diagnostics) = parse_ids(tokens);
        self.diagnostics(base, &diagnostics);
        for finding in lint::lint_ids(&entries) {
            self.finding(base, finding, &[]);
        }
    }

    /// Adds errors with offsets from `base`.
    fn diagnostics(&mut self, base: usize, diagnostics: &[Diagnostic]) {
        for diagnostic in diagnostics {
            let start = diagnostic.span.byte_range().start;
            let mut range = start..diagnostic.end_span.byte_range().end.max(start);
            shift(&mut range, base);
            let fix = diagnostic.fix.clone();
            let fix = fix.filter(|fix| !fix.unchecked || self.migrating.is_some());
            let fix = fix.map(|mut fix| {
                shift(&mut fix.range, base);
                fix
            });
            self.found.push(Found {
                range,
                lint: None,
                message: diagnostic.message.clone(),
                help: diagnostic.help.clone(),
                fix,
            });
        }
    }

    /// Adds a finding with offsets from `base`, unless a comment suppresses it. `anchors`
    /// are further places (offsets of the file) where a comment covers it.
    fn finding(&mut self, base: usize, mut finding: Finding, anchors: &[usize]) {
        for anchor in &mut finding.anchors {
            *anchor += base;
        }
        finding.anchors.extend(anchors);
        if self.comments.covers(&finding) {
            return;
        }
        shift(&mut finding.range, base);
        if let Some(fix) = &mut finding.fix {
            shift(&mut fix.range, base);
        }
        self.found.push(Found {
            range: finding.range,
            lint: Some(finding.lint),
            message: finding.message,
            help: finding.help,
            fix: finding.fix,
        });
    }

    fn error(&mut self, range: Range<usize>, message: String) {
        self.found.push(Found {
            range,
            lint: None,
            message,
            help: Vec::new(),
            fix: None,
        });
    }
}
