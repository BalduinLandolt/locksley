//! `locksley.toml`.

use std::{
    collections::BTreeMap,
    fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use locksley_syntax::lint::{self, Level};
use serde::Deserialize;

use crate::html;

const FILE_NAME: &str = "locksley.toml";

#[derive(Debug, Default)]
pub(crate) struct Config {
    /// Whether the app enables the feature `datastar`.
    pub(crate) datastar: bool,
    pub(crate) max_width: Option<usize>,
    /// The levels that the file sets; the last one of a lint counts.
    pub(crate) lints: Vec<(&'static str, Level)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    datastar: bool,
    #[serde(default)]
    strict_html: bool,
    max_width: Option<NonZeroUsize>,
    #[serde(default)]
    lints: BTreeMap<String, String>,
}

impl Config {
    /// Reads `explicit`, or the nearest `locksley.toml` from the current directory upwards;
    /// without one these are the defaults.
    pub(crate) fn load(explicit: Option<PathBuf>) -> Result<Self, String> {
        let path = match explicit {
            Some(path) => path,
            None => {
                let directory = std::env::current_dir()
                    .map_err(|error| format!("the current directory: {error}"))?;
                match directory
                    .ancestors()
                    .map(|directory| directory.join(FILE_NAME))
                    .find(|path| fs::symlink_metadata(path).is_ok())
                {
                    Some(path) => path,
                    None => return Ok(Self::default()),
                }
            }
        };
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::parse(&text, &path)
    }

    fn parse(text: &str, path: &Path) -> Result<Self, String> {
        let file: File = toml::from_str(text)
            .map_err(|error| format!("{}: {}", path.display(), error.to_string().trim_end()))?;
        let mut lints = Vec::new();
        if file.strict_html {
            lints.push((html::LINT, Level::Deny));
        }
        for (name, level) in &file.lints {
            let name = lint_name(name).map_err(|error| format!("{}: {error}", path.display()))?;
            let level = Level::parse(level).ok_or_else(|| {
                format!(
                    "{}: `{name}` has the level \"allow\", \"warn\" or \"deny\", not {level:?}",
                    path.display()
                )
            })?;
            lints.push((name, level));
        }
        Ok(Self {
            datastar: file.datastar,
            max_width: file.max_width.map(NonZeroUsize::get),
            lints,
        })
    }
}

/// The name of a lint as the registry has it, or an error that suggests one.
pub(crate) fn lint_name(name: &str) -> Result<&'static str, String> {
    match lint::find(name) {
        Some(lint) => Ok(lint.name),
        None => Err(match lint::suggest(name) {
            Some(suggestion) => {
                format!("there is no lint `{name}`; did you mean `{suggestion}`?")
            }
            None => {
                format!("there is no lint `{name}`; `locksley check --help` lists the lints")
            }
        }),
    }
}
