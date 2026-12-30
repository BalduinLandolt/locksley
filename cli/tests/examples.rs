//! `locksley check` and `locksley fmt --check` accept the example apps (`examples/`).

use std::{fs, path::Path, process::Command};

#[test]
fn examples_are_clean() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples");
    let mut apps = 0;
    for entry in fs::read_dir(examples).expect("the directory of the examples") {
        let app = entry.expect("an entry").path();
        if !app.is_dir() {
            continue;
        }
        // Without it the Datastar attributes are not checked.
        assert!(app.join("locksley.toml").is_file(), "{}", app.display());
        for args in [&["check", "-D", "warnings"][..], &["fmt", "--check"]] {
            let output = Command::new(env!("CARGO_BIN_EXE_locksley"))
                .args(args)
                .current_dir(&app)
                .output()
                .expect("the binary runs");
            assert!(
                output.status.success(),
                "locksley {args:?} in {}:\n{}{}",
                app.display(),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
        }
        apps += 1;
    }
    assert!(apps > 0, "no example app");
}
