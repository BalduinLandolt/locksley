//! The book's ```` ```js ```` blocks and the files its `js_stubs!` doctests check.
//!
//! Each block starts with a comment naming its path (`// static/js/actions/menu.js`,
//! `// static/js/app.js`): the rest of an action file's block is the file of that path
//! under `book/src/`, which the chapters' `js_stubs!` doctests check (rustdoc resolves
//! their `../static/..` against the chapter's file). A chapter's entry module imports
//! each action file the chapter shows. A block starting with `// wrong` is not an action
//! the scan of `js_stubs!` finds.

use std::{
    fs,
    path::{Path, PathBuf},
};

use locksley::js::export_arity;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every chapter of `SUMMARY.md` as `(path under book/src, text)`.
fn chapters() -> Vec<(String, String)> {
    let summary = fs::read_to_string(root().join("book/src/SUMMARY.md")).unwrap();
    summary
        .lines()
        .filter_map(|line| {
            let start = line.find("](")? + 2;
            let end = start + line[start..].find(')')?;
            Some(line[start..end].to_owned())
        })
        .map(|path| {
            let text = fs::read_to_string(root().join("book/src").join(&path)).unwrap();
            (path, text)
        })
        .collect()
}

/// The ```` ```js ```` blocks of `text`, as their lines.
fn js_blocks(text: &str) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    // The open block: whether it is a `js` block, and its lines.
    let mut current: Option<(bool, Vec<String>)> = None;
    for line in text.lines() {
        if let Some(info) = line.trim().strip_prefix("```") {
            match current.take() {
                Some((true, block)) => blocks.push(block),
                Some((false, _)) => {}
                None => current = Some((info == "js", Vec::new())),
            }
        } else if let Some((_, block)) = current.as_mut() {
            block.push(line.to_owned());
        }
    }
    blocks
}

/// Lines with trailing whitespace trimmed, leading and trailing blank lines dropped.
fn normalised<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> Vec<String> {
    let lines: Vec<String> = lines
        .into_iter()
        .map(|line| line.as_ref().trim_end().to_owned())
        .collect();
    let start = lines.iter().position(|line| !line.is_empty()).unwrap_or(0);
    let end = lines
        .iter()
        .rposition(|line| !line.is_empty())
        .map_or(0, |i| i + 1);
    lines[start..end.max(start)].to_vec()
}

#[test]
fn js_blocks_are_the_files() {
    let mut apps = 0;
    for (name, text) in chapters() {
        let blocks = js_blocks(&text);
        if blocks.is_empty() {
            continue;
        }
        let mut actions = Vec::new();
        let mut entries = Vec::new();
        let mut wrong = 0;
        for block in &blocks {
            let first = block.first().map(String::as_str).unwrap_or_default();
            if first.starts_with("// wrong") {
                let source = block.join("\n");
                for word in source.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
                    assert_eq!(
                        export_arity(&source, word),
                        None,
                        "{name}: the scan finds `{word}` in a `// wrong` block"
                    );
                }
                wrong += 1;
                continue;
            }
            let path = first.strip_prefix("// ").unwrap_or_else(|| {
                panic!(
                    "{name}: a ```js block does not name its path:\n{}",
                    block.join("\n")
                )
            });
            if path.starts_with("static/js/actions/") {
                let file = root().join("book/src").join(path);
                let content = fs::read_to_string(&file)
                    .unwrap_or_else(|e| panic!("{name}: {}: {e}", file.display()));
                assert_eq!(
                    normalised(&block[1..]),
                    normalised(content.lines()),
                    "{name}: the block of {path} differs from book/src/{path}"
                );
                actions.push(path.to_owned());
            } else {
                assert_eq!(path, "static/js/app.js", "{name}: an unexpected path");
                entries.push(block.join("\n"));
            }
        }
        assert_eq!(entries.len(), 1, "{name} shows one entry module");
        for action in &actions {
            let import = format!("\"./{}\"", action.trim_start_matches("static/js/"));
            assert!(
                entries[0].contains(&import),
                "{name}: the entry module does not import {import}"
            );
        }
        if name == "how-to/js-actions.md" {
            assert!(wrong > 0, "{name} shows a wrong action file");
        }
        apps += 1;
    }
    assert_eq!(apps, 2, "the tutorial and the how-to each show an app's JS");
}

/// The files the doctests check against: each action the book shows is found.
#[test]
fn the_files_have_the_actions() {
    let menu = include_str!("../../book/src/static/js/actions/menu.js");
    assert_eq!(export_arity(menu, "menuLeft"), Some(1));
    let page = include_str!("../../book/src/static/js/actions/page.js");
    assert_eq!(export_arity(page, "focusId"), Some(1));
}
