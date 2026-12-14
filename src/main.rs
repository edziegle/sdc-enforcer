mod config;
mod git;

use std::env;
use std::process::ExitCode;

use sdc_enforcer::{Language, ViolationKind, check};

use crate::config::Config;

const SETUP_ERROR: u8 = 2;

const USAGE: &str = "\
Usage: sdc-enforcer [--staged | --all]

Options:
      --staged   Check lines staged in the git index since HEAD
      --all      Check every tracked and untracked file git does not ignore
  -h, --help     Print help
  -V, --version  Print version";

enum Action {
    Check(Mode),
    Help,
    Version,
}

enum Mode {
    WorkTree,
    Staged,
    All,
}

fn main() -> ExitCode {
    match run() {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("sdc-enforcer: {error}");
            ExitCode::from(SETUP_ERROR)
        }
    }
}

fn run() -> Result<bool, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args)? {
        Action::Help => {
            println!("{USAGE}");
            Ok(false)
        }
        Action::Version => {
            println!("sdc-enforcer {}", env!("CARGO_PKG_VERSION"));
            Ok(false)
        }
        Action::Check(mode) => enforce(mode),
    }
}

fn parse_args(args: &[String]) -> Result<Action, String> {
    let mut mode: Option<Mode> = None;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--staged" => {
                if mode.replace(Mode::Staged).is_some() {
                    return Err(format!(
                        "choose at most one of --staged and --all\n\n{USAGE}"
                    ));
                }
            }
            "--all" => {
                if mode.replace(Mode::All).is_some() {
                    return Err(format!(
                        "choose at most one of --staged and --all\n\n{USAGE}"
                    ));
                }
            }
            other => return Err(format!("unexpected argument '{other}'\n\n{USAGE}")),
        }
    }
    Ok(Action::Check(mode.unwrap_or(Mode::WorkTree)))
}

/// Prints every violation and reports whether there were any.
fn enforce(mode: Mode) -> Result<bool, String> {
    let root = git::repo_root()?;
    env::set_current_dir(&root).map_err(|error| format!("cannot enter {root}: {error}"))?;
    let limits = Config::load()?.limits();
    let targets = match mode {
        Mode::WorkTree => git::work_tree_targets()?,
        Mode::Staged => git::staged_targets()?,
        Mode::All => git::all_targets()?,
    };
    let mut found_violation = false;
    for target in targets {
        let Some(language) = Language::detect(&target.path, &target.source) else {
            continue;
        };
        for violation in check(&target.source, language, &limits, &target.changed) {
            found_violation = true;
            println!(
                "{}:{}: {}",
                target.path,
                violation.line,
                describe(&violation.kind)
            );
        }
    }
    Ok(found_violation)
}

fn describe(kind: &ViolationKind) -> String {
    match kind {
        ViolationKind::Comment => "comment".to_string(),
        ViolationKind::DocstringTooManyLines { lines, max } => {
            format!("docstring has {lines} lines, max {max}")
        }
        ViolationKind::DocstringTooManyWords { words, max } => {
            format!("docstring has {words} words, max {max}")
        }
    }
}
