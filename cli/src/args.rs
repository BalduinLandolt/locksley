//! Reading command line arguments.

use std::{ffi::OsString, path::PathBuf, vec};

pub(crate) enum Arg {
    Path(PathBuf),
    /// An option by name (`--config`, `-W`). A value written with it (`--config=x`,
    /// `-Wpolling`) is what [`Args::value`] returns next.
    Option(String),
}

pub(crate) struct Args {
    rest: vec::IntoIter<OsString>,
    /// Whether `--` was read: the rest are paths.
    only_paths: bool,
    /// The option read last, with the value written with it.
    attached: Option<(String, String)>,
}

impl Args {
    pub(crate) fn new(args: Vec<OsString>) -> Self {
        Self {
            rest: args.into_iter(),
            only_paths: false,
            attached: None,
        }
    }

    pub(crate) fn next(&mut self) -> Result<Option<Arg>, String> {
        if let Some((name, value)) = self.attached.take() {
            return Err(format!("`{name}` takes no value, not `{value}`"));
        }
        let Some(arg) = self.rest.next() else {
            return Ok(None);
        };
        let text = arg.to_str().unwrap_or_default();
        if self.only_paths || !text.starts_with('-') || text == "-" {
            return Ok(Some(Arg::Path(PathBuf::from(arg))));
        }
        if text == "--" {
            self.only_paths = true;
            return self.next();
        }
        let attached = match (text.strip_prefix("--"), text.get(..2)) {
            (Some(_), _) => text.split_once('='),
            (None, Some(name @ ("-W" | "-A" | "-D"))) => Some((name, &text[2..])),
            _ => None,
        };
        let name = attached.map_or(text, |(name, _)| name).to_owned();
        self.attached = attached
            .filter(|(name, value)| name.starts_with("--") || !value.is_empty())
            .map(|(name, value)| (name.to_owned(), value.to_owned()));
        Ok(Some(Arg::Option(name)))
    }

    /// The value of the option read last.
    pub(crate) fn value(&mut self, name: &str) -> Result<OsString, String> {
        if let Some((_, value)) = self.attached.take() {
            return Ok(value.into());
        }
        self.rest
            .next()
            .ok_or_else(|| format!("{name} needs a value"))
    }

    pub(crate) fn text(&mut self, name: &str) -> Result<String, String> {
        Ok(self.value(name)?.to_string_lossy().into_owned())
    }
}

/// `paths`, or the current directory when there is none.
pub(crate) fn or_current_directory(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths
    }
}
