mod config;
mod git;

use std::env;
use std::fs;
use std::process::ExitCode;

use sdc_enforcer::{ChangedLines, Language, ViolationKind, check};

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
    let targets: Vec<(String, ChangedLines)> = if env::args().any(|arg| arg == "--all") {
        git::all_files()?
            .into_iter()
            .map(|path| (path, ChangedLines::All))
            .collect()
    } else {
        git::changed_files()?.into_iter().collect()
    };
    let mut found_violation = false;
    for (path, changed) in targets {
        if !path.ends_with(".rs") {
            continue;
        }
        let Ok(source) = fs::read_to_string(&path) else {
            continue;
        };
        for violation in check(&source, Language::Rust, &limits, &changed) {
            found_violation = true;
            println!("{path}:{}: {}", violation.line, describe(&violation.kind));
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
