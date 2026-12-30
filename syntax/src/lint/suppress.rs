//! Suppression comments: `// locksley: allow(polling) the supplier has no stream`.

use proc_macro2::TokenStream;

use super::{
    Finding,
    registry::{find, suggest},
};
use crate::trivia::{comments_in, gaps};

/// The suppression comments of a file.
#[derive(Debug, Clone, Default)]
pub struct Suppressions {
    /// The lint, and where the thing starts that the comment stands in front of.
    allowed: Vec<(&'static str, usize)>,
    /// What is wrong with the comments themselves.
    pub findings: Vec<Finding>,
}

impl Suppressions {
    /// Whether a comment suppresses `finding`: it stands directly before one of the
    /// finding's anchors.
    pub fn covers(&self, finding: &Finding) -> bool {
        self.allowed
            .iter()
            .any(|(lint, target)| *lint == finding.lint && finding.anchors.contains(target))
    }
}

/// Reads the suppression comments of `source`, whose tokens are `tokens`.
///
/// A comment is `// locksley: allow(lint, ..) reason` on a line of its own. It covers what
/// starts right after it (more comments may stand between). Without a reason it has no
/// effect.
pub fn suppressions(source: &str, tokens: TokenStream) -> Suppressions {
    let mut result = Suppressions::default();
    for gap in gaps(source, tokens) {
        let text = &source[gap.clone()];
        for comment in comments_in(text) {
            let before = &text[..comment.start];
            let line = before.rfind('\n').map(|newline| &before[newline..]);
            // The rest of a line of code belongs to that line.
            let own_line = match line {
                Some(line) => line.trim().is_empty(),
                None => gap.start == 0 && before.trim().is_empty(),
            };
            if own_line
                && let Some(words) = text[comment.clone()].strip_prefix("//")
                && let Some(words) = words.trim_start().strip_prefix("locksley:")
            {
                let start = gap.start + comment.start;
                let end = start + text[comment].trim_end().len();
                result.comment(words.trim(), start..end, gap.end);
            }
        }
    }
    result
}

impl Suppressions {
    /// Reads what follows `locksley:` in a comment.
    fn comment(&mut self, text: &str, range: std::ops::Range<usize>, target: usize) {
        let Some((word, rest)) = text.split_once('(') else {
            // Prose about Locksley, or `allow` without a lint.
            if text.split_whitespace().next() == Some("allow") {
                self.findings.push(
                    Finding::new("unknown_lint", range, "this suppression names no lint")
                        .help("write `// locksley: allow(lint_name) reason`"),
                );
            }
            return;
        };
        if !["allow", "warn", "deny", "expect", "forbid"].contains(&word.trim()) {
            return;
        }
        let Some((names, reason)) = rest.split_once(')').filter(|_| word.trim() == "allow") else {
            self.findings.push(
                Finding::new(
                    "unknown_lint",
                    range,
                    format!("`{word}(..` is not a suppression"),
                )
                .help("write `// locksley: allow(lint_name) reason`"),
            );
            return;
        };
        let has_reason = reason.contains(char::is_alphanumeric);
        if !has_reason {
            self.findings.push(
                Finding::new(
                    "suppression_without_reason",
                    range.clone(),
                    "a suppression without a reason has no effect",
                )
                .help(format!(
                    "say why it is right here: `// locksley: allow({}) reason`",
                    names.trim()
                )),
            );
        }
        for name in names.split(',').map(str::trim) {
            match find(name) {
                Some(lint) if has_reason => self.allowed.push((lint.name, target)),
                Some(_) => {}
                None => {
                    let finding = Finding::new(
                        "unknown_lint",
                        range.clone(),
                        format!("there is no lint `{name}`"),
                    );
                    self.findings.push(match suggest(name) {
                        Some(suggestion) => finding.help(format!("did you mean `{suggestion}`?")),
                        None => finding.help("`locksley check --help` lists the lints"),
                    });
                }
            }
        }
    }
}
