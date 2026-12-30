//! Suppression comments: `// locksley: allow(polling) the supplier has no stream`.

use proc_macro2::TokenStream;

use super::{
    Finding,
    registry::{find, suggest},
};
use crate::trivia::gaps;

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
        // How many block comments are open; they nest.
        let mut depth = 0;
        let mut start = gap.start;
        for line in text.split_inclusive('\n') {
            let comment = line.trim_start();
            let offset = start + (line.len() - comment.len());
            // The rest of a line of code belongs to that line.
            let own_line = start > gap.start || gap.start == 0;
            if own_line
                && depth == 0
                && let Some(text) = comment.strip_prefix("//")
                && let Some(text) = text.trim_start().strip_prefix("locksley:")
            {
                let range = offset..offset + comment.trim_end().len();
                result.comment(text.trim(), range, gap.end);
            }
            depth = open_block_comments(line, depth);
            start += line.len();
        }
    }
    result
}

/// How many block comments are open after `line`, with `depth` open before it.
fn open_block_comments(line: &str, mut depth: usize) -> usize {
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let length = if rest.starts_with("/*") {
            depth += 1;
            2
        } else if depth > 0 && rest.starts_with("*/") {
            depth -= 1;
            2
        } else if depth == 0 && rest.starts_with("//") {
            break;
        } else {
            c.len_utf8()
        };
        rest = &rest[length..];
    }
    depth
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
