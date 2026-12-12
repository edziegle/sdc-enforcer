//! Reads changed files and lines from git.

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

/// Fails unless the current directory is inside a git work tree.
pub fn ensure_inside_repo() -> Result<(), String> {
    run(&["rev-parse", "--is-inside-work-tree"]).map(|_| ())
}

/// Lines added or altered in each changed file, relative to `HEAD`, or to nothing before the first commit.
pub fn changed_lines() -> Result<BTreeMap<String, BTreeSet<usize>>, String> {
    let base = diff_base()?;
    let diff = run(&["diff", &base, "--unified=0", "--no-color", "--no-ext-diff"])?;
    Ok(parse_unified_zero_diff(&diff))
}

fn diff_base() -> Result<String, String> {
    match run(&["rev-parse", "--verify", "--quiet", "HEAD"]) {
        Ok(_) => Ok("HEAD".to_string()),
        Err(_) => Ok(run(&["hash-object", "-t", "tree", "/dev/null"])?
            .trim()
            .to_string()),
    }
}

/// Every tracked or untracked file that git does not ignore.
pub fn all_files() -> Result<Vec<String>, String> {
    let listing = run(&["ls-files", "--cached", "--others", "--exclude-standard"])?;
    Ok(listing.lines().map(str::to_string).collect())
}

fn run(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git {} failed: {}", args.join(" "), stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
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
