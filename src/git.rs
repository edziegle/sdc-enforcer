//! Reads changed files and lines from git.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::{Command, Stdio};

use sdc_enforcer::ChangedLines;

/// The top-level directory of the work tree containing the current directory.
pub fn repo_root() -> Result<String, String> {
    Ok(run(&["rev-parse", "--show-toplevel"])?
        .trim_end()
        .to_string())
}

/// A file to check: where it is, its text, and which of its lines changed.
pub struct Target {
    pub path: String,
    pub source: String,
    pub changed: ChangedLines,
}

/// Work-tree files changed since `HEAD`, with untracked files wholly changed.
pub fn work_tree_targets() -> Result<Vec<Target>, String> {
    let mut changed: BTreeMap<String, ChangedLines> = changed_lines(&[])?
        .into_iter()
        .map(|(path, lines)| (path, ChangedLines::Only(lines)))
        .collect();
    let untracked = run(&["ls-files", "--others", "--exclude-standard"])?;
    changed.extend(
        untracked
            .lines()
            .map(|path| (path.to_string(), ChangedLines::All)),
    );
    Ok(read_work_tree(changed))
}

/// Staged files changed since `HEAD`, read from the index.
pub fn staged_targets() -> Result<Vec<Target>, String> {
    let mut targets = Vec::new();
    for (path, lines) in changed_lines(&["--cached"])? {
        let source = run(&["cat-file", "blob", &format!(":{path}")])?;
        targets.push(Target {
            path,
            source,
            changed: ChangedLines::Only(lines),
        });
    }
    Ok(targets)
}

/// Every tracked or untracked file that git does not ignore, wholly changed.
pub fn all_targets() -> Result<Vec<Target>, String> {
    let listing = run(&["ls-files", "--cached", "--others", "--exclude-standard"])?;
    Ok(read_work_tree(
        listing
            .lines()
            .map(|path| (path.to_string(), ChangedLines::All))
            .collect(),
    ))
}

fn read_work_tree(changed: BTreeMap<String, ChangedLines>) -> Vec<Target> {
    changed
        .into_iter()
        .filter_map(|(path, changed)| {
            let source = fs::read_to_string(&path).ok()?;
            Some(Target {
                path,
                source,
                changed,
            })
        })
        .collect()
}

fn changed_lines(extra_args: &[&str]) -> Result<BTreeMap<String, BTreeSet<usize>>, String> {
    let mut combined: Option<BTreeMap<String, BTreeSet<usize>>> = None;
    for base in diff_bases()? {
        let mut args = vec![
            "-c",
            "diff.renames=true",
            "diff",
            "--find-renames",
            "--unified=0",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-prefix",
        ];
        args.extend_from_slice(extra_args);
        args.push(&base);
        let changed = parse_unified_zero_diff(&run(&args)?);
        combined = Some(match combined {
            None => changed,
            Some(so_far) => so_far
                .into_iter()
                .map(|(path, lines)| {
                    let in_both = changed
                        .get(&path)
                        .map(|other| lines.intersection(other).copied().collect())
                        .unwrap_or_default();
                    (path, in_both)
                })
                .collect(),
        });
    }
    Ok(combined.unwrap_or_default())
}

fn diff_bases() -> Result<Vec<String>, String> {
    if run(&["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
        let empty_tree = run(&["hash-object", "-t", "tree", "--stdin"])?;
        return Ok(vec![empty_tree.trim().to_string()]);
    }
    let merge_head_path = run(&["rev-parse", "--git-path", "MERGE_HEAD"])?;
    let merge_heads = fs::read_to_string(merge_head_path.trim()).unwrap_or_default();
    Ok(std::iter::once("HEAD".to_string())
        .chain(merge_heads.split_whitespace().map(str::to_string))
        .collect())
}

fn run(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(["-c", "core.quotePath=false"])
        .args(args)
        .stdin(Stdio::null())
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
    let mut in_file_header = false;
    let mut is_gitlink = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            in_file_header = true;
            is_gitlink = false;
            current_file = None;
        } else if in_file_header
            && (matches!(line, "new file mode 160000" | "new mode 160000")
                || (line.starts_with("index ") && line.ends_with(" 160000")))
        {
            is_gitlink = true;
        } else if let (true, Some(path)) = (in_file_header, line.strip_prefix("+++ ")) {
            let path = path.strip_suffix('\t').unwrap_or(path);
            current_file = (!is_gitlink && path != "/dev/null").then(|| path.to_string());
        } else if let (Some(hunk), Some(file)) = (line.strip_prefix("@@ "), &current_file) {
            in_file_header = false;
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
