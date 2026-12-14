//! Reads changed files and lines from git.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};
use std::thread;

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

/// Git pathspecs that leave out every path matching a gitignore-style `pattern`.
pub fn exclude_pathspecs(patterns: &[String]) -> Vec<String> {
    patterns
        .iter()
        .flat_map(|pattern| {
            let anchored = pattern.starts_with('/');
            let pattern = pattern.trim_start_matches('/').trim_end_matches('/');
            let glob = if anchored || pattern.contains('/') {
                pattern.to_string()
            } else {
                format!("**/{pattern}")
            };
            [
                format!(":(top,exclude,glob){glob}"),
                format!(":(top,exclude,glob){glob}/**"),
            ]
        })
        .collect()
}

/// Work-tree files changed since `HEAD`, with untracked files wholly changed.
pub fn work_tree_targets(pathspecs: &[String]) -> Result<Vec<Target>, String> {
    let mut changed: BTreeMap<String, ChangedLines> =
        changed_lines(&[], &diff_bases()?, pathspecs)?
            .into_iter()
            .map(|(path, lines)| (path, ChangedLines::Only(lines)))
            .collect();
    let untracked = run_with_pathspecs(&["ls-files", "--others", "--exclude-standard"], pathspecs)?;
    changed.extend(
        untracked
            .lines()
            .map(|path| (path.to_string(), ChangedLines::All)),
    );
    Ok(read_work_tree(changed))
}

/// Staged files changed since `HEAD`, read from the index.
pub fn staged_targets(pathspecs: &[String]) -> Result<Vec<Target>, String> {
    let changed = changed_lines(&["--cached"], &diff_bases()?, pathspecs)?;
    read_objects(changed, "")
}

/// Files changed on `HEAD` since it forked from `base`, read from `HEAD`.
pub fn base_targets(base: &str, pathspecs: &[String]) -> Result<Vec<Target>, String> {
    let range = format!("{base}...HEAD");
    let changed = changed_lines(&[], &[range], pathspecs)?;
    read_objects(changed, "HEAD")
}

/// Every tracked or untracked file that git does not ignore, wholly changed.
pub fn all_targets(pathspecs: &[String]) -> Result<Vec<Target>, String> {
    let listing = run_with_pathspecs(
        &["ls-files", "--cached", "--others", "--exclude-standard"],
        pathspecs,
    )?;
    Ok(read_work_tree(
        listing
            .lines()
            .map(|path| (path.to_string(), ChangedLines::All))
            .collect(),
    ))
}

/// Reads each changed path from `tree_ish` (the index when empty) in one `git cat-file` process.
fn read_objects(
    changed: BTreeMap<String, BTreeSet<usize>>,
    tree_ish: &str,
) -> Result<Vec<Target>, String> {
    let readable: Vec<(String, BTreeSet<usize>)> = changed
        .into_iter()
        .filter(|(path, _)| !path.contains('\n'))
        .collect();
    if readable.is_empty() {
        return Ok(Vec::new());
    }
    let names: String = readable
        .iter()
        .map(|(path, _)| format!("{tree_ish}:{path}\n"))
        .collect();
    let blobs = cat_file_batch(names)?;
    Ok(readable
        .into_iter()
        .zip(blobs)
        .filter_map(|((path, lines), blob)| {
            Some(Target {
                path,
                source: blob?,
                changed: ChangedLines::Only(lines),
            })
        })
        .collect())
}

/// The contents of each named blob, or `None` for a name that is missing or not a blob.
fn cat_file_batch(names: String) -> Result<Vec<Option<String>>, String> {
    let count = names.lines().count();
    let mut child = Command::new("git")
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot run git: {error}"))?;
    let mut stdin = child.stdin.take().expect("stdin is piped");
    let writer = thread::spawn(move || stdin.write_all(names.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| format!("cannot run git: {error}"))?;
    let written = writer.join().expect("writer thread does not panic");
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git cat-file --batch failed: {}", stderr.trim()));
    }
    written.map_err(|error| format!("cannot write to git cat-file: {error}"))?;
    let mut rest = output.stdout.as_slice();
    let mut blobs = Vec::with_capacity(count);
    for _ in 0..count {
        let header_end = rest
            .iter()
            .position(|&byte| byte == b'\n')
            .ok_or("git cat-file --batch ended early")?;
        let header = String::from_utf8_lossy(&rest[..header_end]).into_owned();
        rest = &rest[header_end + 1..];
        let fields: Vec<&str> = header.split(' ').collect();
        let Some(&[_, kind, size]) = fields.get(fields.len().saturating_sub(3)..) else {
            blobs.push(None);
            continue;
        };
        let Ok(size) = size.parse::<usize>() else {
            blobs.push(None);
            continue;
        };
        let contents = rest
            .get(..size)
            .ok_or("git cat-file --batch output is truncated")?;
        blobs.push((kind == "blob").then(|| String::from_utf8_lossy(contents).into_owned()));
        rest = rest.get(size + 1..).unwrap_or_default();
    }
    Ok(blobs)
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

fn changed_lines(
    extra_args: &[&str],
    bases: &[String],
    pathspecs: &[String],
) -> Result<BTreeMap<String, BTreeSet<usize>>, String> {
    let mut combined: Option<BTreeMap<String, BTreeSet<usize>>> = None;
    for base in bases {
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
        args.push(base);
        let changed = parse_unified_zero_diff(&run_with_pathspecs(&args, pathspecs)?);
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

fn run_with_pathspecs(args: &[&str], pathspecs: &[String]) -> Result<String, String> {
    let mut args = args.to_vec();
    if !pathspecs.is_empty() {
        args.push("--");
        args.extend(pathspecs.iter().map(String::as_str));
    }
    run(&args)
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
