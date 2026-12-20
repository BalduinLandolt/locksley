//! The stubs for `js/actions/*.js`, as an app's `build.rs` writes them, plus
//! `stubs_path.rs` for the trybuild cases (separate crates, which cannot read this
//! crate's `OUT_DIR`).

use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR")?);
    let stubs = out_dir.join("actions.rs");
    locksley_build::actions("js/actions")
        .entry("js/app.js")
        .write(&stubs)?;
    let path = stubs.to_str().ok_or("OUT_DIR is not UTF-8")?;
    std::fs::write(
        out_dir.join("stubs_path.rs"),
        format!(
            "/// The generated stubs' path, for `include!` in the trybuild cases.\n#[macro_export]\nmacro_rules! stubs_path {{\n    () => {{\n        {path:?}\n    }};\n}}\n"
        ),
    )?;
    Ok(())
}
