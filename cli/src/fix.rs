//! Applying the fixes of findings to the text of a file, for `locksley check --fix` and
//! `locksley migrate`.

use locksley_fmt::{FileError, Options, format_changed};
use locksley_syntax::{Fix, check::CheckOptions};

use crate::analyze::{Found, analyze};

/// The most steps over a file, far more than nested templates can need; without a limit, two
/// fixes that undo each other would not end.
pub(crate) const MAX_STEPS: usize = 1000;

pub(crate) struct Fixed {
    pub(crate) source: String,
    /// What is left to report in it.
    pub(crate) found: Vec<Found>,
    /// The lint (`None` for a compile error) of each fix that was applied.
    pub(crate) applied: Vec<Option<&'static str>>,
}

/// Applies the fixes of the `found` in `source` that `reported` accepts, until none is left,
/// and formats the templates that they changed. Fixes that would add a compile error are not
/// applied.
pub(crate) fn fix(
    source: &str,
    found: Vec<Found>,
    reported: impl Fn(&Found) -> bool,
    options: CheckOptions,
    format: &Options,
) -> Result<Fixed, FileError> {
    let mut fixed = Fixed {
        source: source.to_owned(),
        found,
        applied: Vec::new(),
    };
    for _ in 0..MAX_STEPS {
        if fixed.apply(&reported, options)? {
            continue;
        }
        if fixed.applied.is_empty() {
            return Ok(fixed);
        }
        // Formatting separates glued attributes, which can show another finding.
        let formatted = format_changed(&fixed.source, source, format)?.output;
        if formatted == fixed.source {
            return Ok(fixed);
        }
        fixed.found = analyze(&formatted, options)?;
        fixed.source = formatted;
    }
    Err(FileError::Internal("the fixes do not settle".into()))
}

impl Fixed {
    /// Applies the fixes that do not overlap; false if there are none, or if they would add
    /// a compile error.
    fn apply(
        &mut self,
        reported: impl Fn(&Found) -> bool,
        options: CheckOptions,
    ) -> Result<bool, FileError> {
        let analyze = |source: &str| analyze(source, options);
        let Some(step) = apply(&self.source, &self.found, reported, analyze)? else {
            return Ok(false);
        };
        self.source = step.source;
        self.found = step.found;
        self.applied.extend(step.applied);
        Ok(true)
    }
}

/// The text of a file after one round of fixes.
pub(crate) struct Step {
    pub(crate) source: String,
    pub(crate) found: Vec<Found>,
    /// The lint (`None` for a compile error) of each fix.
    pub(crate) applied: Vec<Option<&'static str>>,
}

/// Applies the fixes of the `found` in `source` that `reported` accepts and that do not
/// overlap; `None` if there are none, or if they would add a compile error.
pub(crate) fn apply(
    source: &str,
    found: &[Found],
    reported: impl Fn(&Found) -> bool,
    analyze: impl Fn(&str) -> Result<Vec<Found>, FileError>,
) -> Result<Option<Step>, FileError> {
    let fixes = separate(found.iter().filter(|found| reported(found)));
    if fixes.is_empty() {
        return Ok(None);
    }
    let mut fixed = source.to_owned();
    for (_, fix) in fixes.iter().rev() {
        fixed.replace_range(fix.range.clone(), &fix.replacement);
    }
    let after = analyze(&fixed)?;
    if errors(&after) > errors(found) {
        return Ok(None);
    }
    Ok(Some(Step {
        source: fixed,
        found: after,
        applied: fixes.iter().map(|(lint, _)| *lint).collect(),
    }))
}

type LintFix<'f> = (Option<&'static str>, &'f Fix);

/// The fixes to apply together, in source order: they neither overlap nor touch. Fixes of
/// compile errors go first, since the fix of a lint in a misplaced head can make the
/// intended order unclear (`aria-labelledby=(id::X) #y` becomes `aria-labelledby=#x #y`).
fn separate<'f>(found: impl Iterator<Item = &'f Found>) -> Vec<LintFix<'f>> {
    let mut fixes: Vec<LintFix<'f>> = found
        .filter_map(|found| Some((found.lint, found.fix.as_ref()?)))
        .collect();
    if fixes.iter().any(|(lint, _)| lint.is_none()) {
        fixes.retain(|(lint, _)| lint.is_none());
    }
    fixes.sort_by_key(|(_, fix)| fix.range.start);
    let mut end = None;
    fixes.retain(|(_, fix)| {
        let free = end.is_none_or(|end| fix.range.start > end);
        if free {
            end = Some(fix.range.end);
        }
        free
    });
    fixes
}

fn errors(found: &[Found]) -> usize {
    found.iter().filter(|found| found.lint.is_none()).count()
}
