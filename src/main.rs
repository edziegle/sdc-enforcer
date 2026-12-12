mod config;
mod git;

use std::env;
use std::fs;
use std::process::ExitCode;

use sdc_enforcer::{ChangedLines, Language, ViolationKind, check};

use crate::config::Config;

fn main() -> ExitCode {
    let limits = match Config::load() {
        Ok(config) => config.limits(),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let targets: Vec<(String, ChangedLines)> = if env::args().any(|arg| arg == "--all") {
        git::all_files()
            .into_iter()
            .map(|path| (path, ChangedLines::All))
            .collect()
    } else {
        git::changed_lines()
            .into_iter()
            .map(|(path, lines)| (path, ChangedLines::Only(lines)))
            .collect()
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
    if found_violation {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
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
