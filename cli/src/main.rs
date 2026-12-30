//! The `locksley` command line tool. `fmt` formats templates, `check` reports errors and
//! lints; `list` and `migrate` are not implemented yet.

mod analyze;
mod args;
mod check;
mod config;
mod files;
mod fmt;
mod items;
mod report;

use std::{
    io::{self, Write},
    process::ExitCode,
};

const USAGE: &str = "\
usage: locksley <command> [OPTIONS] [PATH...]

  fmt      format the templates in Rust files
  check    report errors and lints in the templates of Rust files

`locksley <command> --help` describes a command.

Not implemented yet: locksley list, locksley migrate.";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_ref().and_then(|arg| arg.to_str()) {
        Some("fmt") => fmt::run(args.collect()),
        Some("check") => check::run(args.collect()),
        Some("-h" | "--help" | "help") => print_help(USAGE),
        Some(command @ ("list" | "migrate")) => {
            eprintln!("locksley {command}: not implemented yet");
            ExitCode::from(2)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Writes a help text to stdout.
fn print_help(text: &str) -> ExitCode {
    match writeln!(io::stdout(), "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(2),
    }
}

/// Reports wrong arguments or a broken configuration of the command `name`.
fn argument_error(message: &str, name: &str) -> ExitCode {
    eprintln!("locksley: {message}");
    eprintln!("`locksley {name} --help` describes the options");
    ExitCode::from(2)
}
