mod config;
mod git;

use std::env;
use std::process::ExitCode;

use sdc_enforcer::{Language, ViolationKind, check};

use crate::config::Config;

const SETUP_ERROR: u8 = 2;

fn main() -> ExitCode {
    match enforce() {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("sdc-enforcer: {error}");
            ExitCode::from(SETUP_ERROR)
        }
    }
}

/// Prints every violation and reports whether there were any.
fn enforce() -> Result<bool, String> {
    let root = git::repo_root()?;
    env::set_current_dir(&root).map_err(|error| format!("cannot enter {root}: {error}"))?;
    let limits = Config::load()?.limits();
    let args: Vec<String> = env::args().skip(1).collect();
    let targets = if args.iter().any(|arg| arg == "--all") {
        git::all_targets()?
    } else if args.iter().any(|arg| arg == "--staged") {
        git::staged_targets()?
    } else {
        git::work_tree_targets()?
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
