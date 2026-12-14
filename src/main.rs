mod config;
mod git;

use std::env;
use std::process::ExitCode;

use sdc_enforcer::{Language, ViolationKind, check_allowing, is_generated};

use crate::config::Config;

const SETUP_ERROR: u8 = 2;

const USAGE: &str = "\
Usage: sdc-enforcer [--staged | --all | --base <ref>]

Options:
      --staged      Check lines staged in the git index since HEAD
      --all         Check every tracked and untracked file git does not ignore
      --base <ref>  Check lines HEAD changed since it forked from <ref>, as in a pull request
  -h, --help        Print help
  -V, --version     Print version";

enum Action {
    Check(Mode),
    Help,
    Version,
}

enum Mode {
    WorkTree,
    Staged,
    All,
    Base(String),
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
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let chosen = match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--staged" => Mode::Staged,
            "--all" => Mode::All,
            "--base" => match args.next() {
                Some(base) if !base.starts_with('-') => Mode::Base(base.clone()),
                _ => return Err(format!("--base needs a git ref\n\n{USAGE}")),
            },
            other => match other.strip_prefix("--base=") {
                Some(base) if !base.is_empty() && !base.starts_with('-') => {
                    Mode::Base(base.to_string())
                }
                _ => return Err(format!("unexpected argument '{other}'\n\n{USAGE}")),
            },
        };
        if mode.replace(chosen).is_some() {
            return Err(format!(
                "choose at most one of --staged, --all and --base\n\n{USAGE}"
            ));
        }
    }
    Ok(Action::Check(mode.unwrap_or(Mode::WorkTree)))
}

/// Prints every violation and reports whether there were any.
fn enforce(mode: Mode) -> Result<bool, String> {
    let root = git::repo_root()?;
    env::set_current_dir(&root).map_err(|error| format!("cannot enter {root}: {error}"))?;
    let config = Config::load()?;
    let limits = config.limits();
    let directives = config.directives()?;
    let pathspecs = git::exclude_pathspecs(config.exclude());
    let targets = match mode {
        Mode::WorkTree => git::work_tree_targets(&pathspecs)?,
        Mode::Staged => git::staged_targets(&pathspecs)?,
        Mode::All => git::all_targets(&pathspecs)?,
        Mode::Base(base) => git::base_targets(&base, &pathspecs)?,
    };
    let mut found_violation = false;
    for target in targets {
        if is_generated(&target.source) {
            continue;
        }
        let Some(language) = Language::detect(&target.path, &target.source) else {
            continue;
        };
        let violations = check_allowing(
            &target.source,
            language,
            &limits,
            &directives,
            &target.changed,
        );
        for violation in violations {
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
