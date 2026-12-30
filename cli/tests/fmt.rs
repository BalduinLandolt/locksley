//! `locksley fmt` end to end, in a temporary directory.

use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const UNFORMATTED: &str = "fn f() -> Html {\n    html! { p{\"Hi\"} }\n}\n";
const FORMATTED: &str = "fn f() -> Html {\n    html! { p { \"Hi\" } }\n}\n";
const BROKEN: &str =
    "fn f() -> Html {\n    html! {\n        p   { \"a\" }\n        input type=;\n    }\n}\n";

fn locksley(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_locksley"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the binary runs")
}

fn code(output: &Output) -> i32 {
    output.status.code().expect("exited normally")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn formats_files_in_place() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::create_dir_all(dir.path().join("src/nested")).expect("mkdir");
    fs::create_dir_all(dir.path().join("target")).expect("mkdir");
    fs::write(dir.path().join("src/a.rs"), UNFORMATTED).expect("write");
    fs::write(dir.path().join("src/nested/b.rs"), UNFORMATTED).expect("write");
    fs::write(dir.path().join("target/skipped.rs"), UNFORMATTED).expect("write");

    let output = locksley(dir.path(), &["fmt"]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert!(output.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(dir.path().join("src/a.rs")).expect("read"),
        FORMATTED
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("src/nested/b.rs")).expect("read"),
        FORMATTED
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("target/skipped.rs")).expect("read"),
        UNFORMATTED
    );
    let leftovers: Vec<_> = fs::read_dir(dir.path().join("src"))
        .expect("read dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
}

#[test]
fn check_lists_files_and_writes_nothing() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.rs"), UNFORMATTED).expect("write");
    fs::write(dir.path().join("b.rs"), FORMATTED).expect("write");

    let output = locksley(dir.path(), &["fmt", "--check", "a.rs", "b.rs"]);
    assert_eq!(code(&output), 1);
    assert_eq!(text(&output.stdout), "a.rs\n");
    assert_eq!(
        fs::read_to_string(dir.path().join("a.rs")).expect("read"),
        UNFORMATTED
    );
}

#[test]
fn check_passes_on_formatted_input() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.rs"), FORMATTED).expect("write");
    let output = locksley(dir.path(), &["fmt", "--check"]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert!(output.stdout.is_empty());
}

#[test]
fn syntax_errors_are_reported_and_left_unchanged() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("broken.rs"), BROKEN).expect("write");
    let output = locksley(dir.path(), &["fmt", "broken.rs"]);
    assert_eq!(code(&output), 2);
    let stderr = text(&output.stderr);
    assert!(stderr.starts_with("broken.rs:4:"), "{stderr}");
    assert_eq!(
        fs::read_to_string(dir.path().join("broken.rs")).expect("read"),
        BROKEN
    );
}

#[test]
fn max_width_is_honoured() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.rs"), FORMATTED).expect("write");
    let output = locksley(dir.path(), &["fmt", "--max-width", "20", "a.rs"]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert_eq!(
        fs::read_to_string(dir.path().join("a.rs")).expect("read"),
        "fn f() -> Html {\n    html! {\n        p { \"Hi\" }\n    }\n}\n"
    );
}

#[test]
fn usage_errors_exit_2() {
    let dir = tempfile::tempdir().expect("temp dir");
    for args in [
        &[][..],
        &["frobnicate"],
        &["fmt", "--wat"],
        &["fmt", "--max-width"],
        &["fmt", "--max-width", "0"],
    ] {
        let output = locksley(dir.path(), args);
        assert_eq!(code(&output), 2, "{args:?}");
        assert!(text(&output.stderr).contains("--help"), "{args:?}");
    }
    let missing = locksley(dir.path(), &["fmt", "missing.rs"]);
    assert_eq!(code(&missing), 2);
    assert!(text(&missing.stderr).starts_with("missing.rs: "));
    let later = locksley(dir.path(), &["migrate"]);
    assert_eq!(code(&later), 2);
    assert!(text(&later.stderr).contains("not implemented yet"));
}

#[test]
fn directory_walk_rules() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = dir.path();
    for directory in ["src/b", "src/a", "target", ".hidden", "elsewhere"] {
        fs::create_dir_all(root.join(directory)).expect("mkdir");
    }
    for file in [
        "src/z.rs",
        "src/b/m.rs",
        "src/a/n.rs",
        "target/t.rs",
        ".hidden/h.rs",
        "elsewhere/linked.rs",
    ] {
        fs::write(root.join(file), UNFORMATTED).expect("write");
    }
    fs::write(root.join("src/notes.txt"), UNFORMATTED).expect("write");
    std::os::unix::fs::symlink(root.join("elsewhere/linked.rs"), root.join("src/link.rs"))
        .expect("symlink");
    std::os::unix::fs::symlink(root.join("elsewhere"), root.join("src/dirlink")).expect("symlink");

    // Sorted, `.rs` only, symlinks to files followed, symlinks to directories not, and a
    // directory named explicitly (`target`) is searched.
    let output = locksley(root, &["fmt", "--check", "src", "target"]);
    assert_eq!(code(&output), 1, "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stdout),
        "src/a/n.rs\nsrc/b/m.rs\nsrc/link.rs\nsrc/z.rs\ntarget/t.rs\n"
    );
    // Found by a walk, `target` and dot directories are skipped, and a file reached twice
    // (`src/link.rs` is `elsewhere/linked.rs`) is listed once, at its first occurrence.
    let all = locksley(root, &["fmt", "--check"]);
    assert_eq!(
        text(&all.stdout),
        "./elsewhere/linked.rs\n./src/a/n.rs\n./src/b/m.rs\n./src/z.rs\n"
    );
    let twice = locksley(
        root,
        &["fmt", "--check", "src/z.rs", "src/z.rs", "./src/z.rs"],
    );
    assert_eq!(text(&twice.stdout), "src/z.rs\n");
}

#[test]
fn explicit_paths_that_are_not_files_or_directories() {
    let dir = tempfile::tempdir().expect("temp dir");
    let output = locksley(dir.path(), &["fmt", "/dev/null"]);
    assert_eq!(code(&output), 2);
    assert_eq!(text(&output.stderr), "/dev/null: not a file or directory\n");
}

#[test]
fn read_only_files_are_reported_and_left_alone() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("a.rs");
    fs::write(&path, UNFORMATTED).expect("write");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).expect("chmod");
    let output = locksley(dir.path(), &["fmt", "a.rs"]);
    assert_eq!(code(&output), 2);
    assert!(text(&output.stderr).starts_with("a.rs: the file is read-only"));
    assert_eq!(fs::read_to_string(&path).expect("read"), UNFORMATTED);
}

#[test]
fn lex_errors_have_positions() {
    let dir = tempfile::tempdir().expect("temp dir");
    fs::write(dir.path().join("a.rs"), "fn f() {}\n  )\n").expect("write");
    let output = locksley(dir.path(), &["fmt", "a.rs"]);
    assert_eq!(code(&output), 2);
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("a.rs:2:3: the file does not lex"),
        "{stderr}"
    );
}

#[test]
fn writes_through_symlinks_and_keeps_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("real.rs");
    let link = dir.path().join("link.rs");
    fs::write(&target, UNFORMATTED).expect("write");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).expect("chmod");
    std::os::unix::fs::symlink(&target, &link).expect("symlink");

    let output = locksley(dir.path(), &["fmt", "link.rs"]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    let link_type = fs::symlink_metadata(&link).expect("link").file_type();
    assert!(link_type.is_symlink());
    assert_eq!(fs::read_to_string(&target).expect("read"), FORMATTED);
    let mode = fs::metadata(&target)
        .expect("metadata")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o640);
    let leftovers: Vec<_> = fs::read_dir(dir.path())
        .expect("read dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
}

#[test]
fn unreadable_entries_are_reported_and_the_walk_goes_on() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp dir");
    let locked = dir.path().join("a_locked");
    fs::create_dir_all(&locked).expect("mkdir");
    fs::write(locked.join("x.rs"), UNFORMATTED).expect("write");
    fs::write(dir.path().join("b.rs"), UNFORMATTED).expect("write");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
    if fs::read_dir(&locked).is_ok() {
        // Running with privileges that ignore permissions: nothing to test.
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod");
        return;
    }

    let output = locksley(dir.path(), &["fmt", "--check"]);
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod");
    assert_eq!(code(&output), 2);
    let stderr = text(&output.stderr);
    assert!(stderr.starts_with("./a_locked: "), "{stderr}");
    assert_eq!(text(&output.stdout), "./b.rs\n");
}
