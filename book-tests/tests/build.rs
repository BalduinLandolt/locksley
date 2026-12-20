//! The book's `locksley-build` examples: the build script compiles here, and the
//! ```` ```js ```` blocks go through the build step.
//!
//! Each ```` ```js ```` block starts with a comment naming its path
//! (`// static/js/actions/menu.js`, `// static/js/app.js`); a chapter's action files and
//! entry module together must generate stubs, and each block starting with `// wrong`
//! must fail on its own. The ```` ```rust,ignore ```` blocks need an `OUT_DIR` or are a
//! build script, so they occur here or in the fixture crate's `src/lib.rs`
//! (`build/fixture-crate/`, which runs the build step for real).

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The book's `build.rs` (compiled, not run: it needs an app's directories).
#[expect(dead_code, reason = "a build script's `main`, compiled only")]
mod build_rs {
    // build.rs
    fn main() -> Result<(), Box<dyn std::error::Error>> {
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
        locksley_build::actions("static/js/actions")
            .entry("static/js/app.js")
            .write(out_dir.join("actions.rs"))?;
        Ok(())
    }
}

/// Where the book's `rust,ignore` blocks are compiled.
const IGNORED_BLOCK_SOURCES: [&str; 2] = [
    include_str!("build.rs"),
    include_str!("../../build/fixture-crate/src/lib.rs"),
];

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

/// The blocks of `text` whose info string is `info`, as their lines.
fn blocks(text: &str, info: &str) -> Vec<Vec<String>> {
    let mut blocks = Vec::new();
    // The open block: whether it has the info string, and its lines.
    let mut current: Option<(bool, Vec<String>)> = None;
    for line in text.lines() {
        if let Some(found) = line.trim().strip_prefix("```") {
            match current.take() {
                Some((true, block)) => blocks.push(block),
                Some((false, _)) => {}
                None => current = Some((found == info, Vec::new())),
            }
        } else if let Some((_, block)) = current.as_mut() {
            block.push(line.to_owned());
        }
    }
    blocks
}

/// Lines trimmed, blank lines dropped.
fn normalised<S: AsRef<str>>(lines: impl IntoIterator<Item = S>) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| line.as_ref().trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// A fresh directory for one run.
fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("locksley-book-build-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn ignored_rust_blocks_are_compiled_elsewhere() {
    let sources: Vec<Vec<String>> = IGNORED_BLOCK_SOURCES
        .iter()
        .map(|text| normalised(text.lines()))
        .collect();
    let mut found = 0;
    for (name, text) in chapters() {
        for block in blocks(&text, "rust,ignore") {
            let lines = normalised(&block);
            assert!(
                sources
                    .iter()
                    .any(|source| source.windows(lines.len()).any(|window| window == lines)),
                "{name}: a ```rust,ignore block is not in book-tests/tests/build.rs or the \
                 fixture crate's src/lib.rs:\n{}",
                block.join("\n")
            );
            found += 1;
        }
    }
    assert!(found >= 4, "only {found} ```rust,ignore blocks");
}

#[test]
fn js_blocks_pass_the_build_step() {
    let mut apps = 0;
    for (name, text) in chapters() {
        let js = blocks(&text, "js");
        if js.is_empty() {
            continue;
        }
        let mut right = Vec::new();
        let mut wrong = Vec::new();
        for block in js {
            let first = block.first().cloned().unwrap_or_default();
            if first.starts_with("// wrong") {
                wrong.push(block);
            } else {
                let path = first.strip_prefix("// ").unwrap_or_else(|| {
                    panic!(
                        "{name}: a ```js block does not name its path:\n{}",
                        block.join("\n")
                    )
                });
                right.push((path.to_owned(), block));
            }
        }

        let dir = scratch(&name.replace(['/', '.'], "-"));
        for (path, block) in &right {
            let target = dir.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(&target, block.join("\n")).unwrap();
        }
        let code = locksley_build::actions(dir.join("static/js/actions"))
            .entry(dir.join("static/js/app.js"))
            .generate()
            .unwrap_or_else(|error| panic!("{name}: the JS fails the build step:\n{error}"));
        assert!(code.contains("pub(crate) fn focusId("), "{name}: {code}");
        if name == "how-to/js-actions.md" {
            assert!(code.contains("pub(crate) fn menuLeft(\n    x: impl ::locksley::js::Arg<::locksley::js::Num>,\n) -> ::locksley::js::Call<::locksley::js::Str> {"));
            assert!(!wrong.is_empty(), "{name} shows a wrong action file");
        }

        for (index, block) in wrong.iter().enumerate() {
            let dir = scratch(&format!("wrong-{index}"));
            fs::write(dir.join("wrong.js"), block.join("\n")).unwrap();
            assert!(
                locksley_build::actions(&dir).generate().is_err(),
                "{name}: a `// wrong` block passes the build step:\n{}",
                block.join("\n")
            );
            fs::remove_dir_all(&dir).unwrap();
        }
        fs::remove_dir_all(&dir).unwrap();
        apps += 1;
    }
    assert_eq!(apps, 2, "the tutorial and the how-to each show an app's JS");
}
