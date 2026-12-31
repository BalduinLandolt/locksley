//! The `locksley` command line tool. `fmt` formats templates, `check` reports errors and
//! lints, `list` lists names and `migrate` converts templates of Maud's.

mod analyze;
mod args;
mod calls;
mod check;
mod config;
mod elements;
mod files;
mod fix;
mod fmt;
mod html;
mod items;
mod list;
mod migrate;
mod report;

use std::{
    io::{self, Write},
    process::ExitCode,
};

const USAGE: &str = "\
usage: locksley <command> [OPTIONS] [PATH...]

  fmt      format the templates in Rust files
  check    report errors and lints in the templates of Rust files
  list     list the classes, ids, signals and Datastar attributes of the templates
  migrate  convert templates written for Maud

`locksley <command> --help` describes a command.";

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_ref().and_then(|arg| arg.to_str()) {
        Some("fmt") => fmt::run(args.collect()),
        Some("check") => check::run(args.collect()),
        Some("-h" | "--help" | "help") => print_help(USAGE),
        Some("list") => list::run(args.collect()),
        Some("migrate") => migrate::run(args.collect()),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn print_help(text: &str) -> ExitCode {
    match writeln!(io::stdout(), "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::from(2),
    }
}

fn argument_error(message: &str, name: &str) -> ExitCode {
    eprintln!("locksley: {message}");
    eprintln!("`locksley {name} --help` describes the options");
    ExitCode::from(2)
}
