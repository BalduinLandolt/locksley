//! The templates of a file, Maud's and Locksley's, with those nested in them.

use locksley_fmt::FileError;
use locksley_syntax::{
    Parsed,
    find::{self, Invocation, Kind, Library},
    parse_maud, parse_str,
};
use proc_macro2::LexError;

pub(crate) struct Call {
    /// What the offsets of `invocation` count from: the start of the file, or of the body of the
    /// template around it.
    pub(crate) base: usize,
    pub(crate) invocation: Invocation,
    /// The index of the template around it.
    pub(crate) parent: Option<usize>,
}

impl Call {
    pub(crate) fn start(&self) -> usize {
        self.base + self.invocation.start
    }

    pub(crate) fn name(&self) -> usize {
        self.base + self.invocation.name
    }

    pub(crate) fn open(&self) -> usize {
        self.base + self.invocation.open
    }

    /// The offset after the closing delimiter.
    pub(crate) fn end(&self) -> usize {
        self.base + self.invocation.close + 1
    }

    /// Parses its body in `text`, the file.
    pub(crate) fn parse(&self, text: &str) -> Result<Parsed, LexError> {
        let body = &text[self.open() + 1..self.end() - 1];
        match self.invocation.library {
            Library::Locksley => parse_str(body),
            Library::Maud | Library::Unknown => parse_maud(body),
        }
    }
}

/// Every template of `text`, each before those nested in it. Call it
/// [`on_large_stack`](crate::analyze::on_large_stack).
pub(crate) fn templates(text: &str) -> Result<Vec<Call>, FileError> {
    read(text, None)
}

/// The template that starts at `start` in `text` and those nested in it, itself first. Call it
/// [`on_large_stack`](crate::analyze::on_large_stack).
pub(crate) fn subtree(text: &str, start: usize) -> Result<Vec<Call>, FileError> {
    let mut calls = read(text, Some(start))?;
    let end = calls
        .iter()
        .find(|call| call.start() == start)
        .map(Call::end)
        .ok_or_else(|| FileError::Internal("a template is gone".into()))?;
    calls.retain(|call| (start..end).contains(&call.start()));
    Ok(calls)
}

/// With `only`, the templates outside of the one that starts there are not parsed.
fn read(text: &str, only: Option<usize>) -> Result<Vec<Call>, FileError> {
    let found = find::find_with_maud(text).map_err(|error| FileError::lex(&error, text))?;
    let mut calls = Vec::new();
    for invocation in found {
        add(text, 0, invocation, None, only, &mut calls);
    }
    Ok(calls)
}

fn add(
    text: &str,
    base: usize,
    invocation: Invocation,
    parent: Option<usize>,
    only: Option<usize>,
    calls: &mut Vec<Call>,
) {
    if invocation.kind != Kind::Template {
        return;
    }
    let index = calls.len();
    let call = Call {
        base,
        invocation,
        parent,
    };
    let wanted = only.is_none_or(|start| (call.start()..call.end()).contains(&start));
    // Everything in the wanted one is wanted.
    let only = only.filter(|start| *start != call.start());
    let parsed = if wanted && call.invocation.oversized().is_none() {
        call.parse(text).ok()
    } else {
        None
    };
    let nested = parsed.map(|parsed| find::nested(&parsed.template, &call.invocation));
    let base = call.open() + 1;
    calls.push(call);
    for invocation in nested.into_iter().flatten() {
        add(text, base, invocation, Some(index), only, calls);
    }
}
