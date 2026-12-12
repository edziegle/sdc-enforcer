//! Reads changed files and lines from git.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Lines added or altered in each changed file, relative to `HEAD`.
pub fn changed_lines() -> BTreeMap<String, BTreeSet<usize>> {
    parse_unified_zero_diff(&run(&[
        "diff",
        "HEAD",
        "--unified=0",
        "--no-color",
        "--no-ext-diff",
    ]))
}

/// Every tracked or untracked file that git does not ignore.
pub fn all_files() -> Vec<String> {
    run(&["ls-files", "--cached", "--others", "--exclude-standard"])
        .lines()
        .map(str::to_string)
        .collect()
}

fn run(args: &[&str]) -> String {
    let output = Command::new("git").args(args).output().expect("git runs");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn parse_unified_zero_diff(diff: &str) -> BTreeMap<String, BTreeSet<usize>> {
    let mut changed: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut current_file: Option<String> = None;
    for line in diff.lines() {
        if let Some(path) = line.strip_prefix("+++ ") {
            current_file = path.strip_prefix("b/").map(str::to_string);
        } else if let (Some(hunk), Some(file)) = (line.strip_prefix("@@ "), &current_file) {
            changed
                .entry(file.clone())
                .or_default()
                .extend(added_lines(hunk));
        }
    }
    changed
}

fn added_lines(hunk_header: &str) -> std::ops::Range<usize> {
    let added = hunk_header
        .split_whitespace()
        .find_map(|part| part.strip_prefix('+'))
        .unwrap_or("0,0");
    let (start, count) = added.split_once(',').unwrap_or((added, "1"));
    let start: usize = start.parse().unwrap_or(0);
    let count: usize = count.parse().unwrap_or(0);
    start..start + count
}
