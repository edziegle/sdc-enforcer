use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;

const HERMETIC_GIT: [(&str, &str); 2] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
];

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(repo)
        .envs(HERMETIC_GIT)
        .output()
        .expect("git runs")
        .status;
    assert!(status.success(), "git {args:?} failed");
}

fn repo_with_committed(path: &str, contents: &str) -> TempDir {
    let repo = TempDir::new().expect("temp dir");
    git(repo.path(), &["init", "--quiet"]);
    fs::write(repo.path().join(path), contents).expect("write file");
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "--quiet", "-m", "base"]);
    repo
}

fn enforce(repo: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sdc-enforcer"))
        .args(args)
        .current_dir(repo)
        .envs(HERMETIC_GIT)
        .output()
        .expect("enforcer runs")
}

#[test]
fn comment_added_to_tracked_file_fails() {
    let repo = repo_with_committed("lib.rs", "fn main() {\n}\n");
    fs::write(repo.path().join("lib.rs"), "fn main() {\n    // hello\n}\n").expect("edit file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:2: comment\n"
    );
}

#[test]
fn default_caps_are_8_lines_and_75_words() {
    let repo = repo_with_committed("lib.rs", "");
    let nine_lines = (1..=9)
        .map(|n| format!("/// Line {n}."))
        .collect::<Vec<_>>()
        .join("\n");
    let seventy_six_words = ["word"; 76].join(" ");
    fs::write(
        repo.path().join("lib.rs"),
        format!("{nine_lines}\nfn a() {{}}\n\n/// {seventy_six_words}\nfn b() {{}}\n"),
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:1: docstring has 9 lines, max 8\nlib.rs:12: docstring has 76 words, max 75\n"
    );
}

#[test]
fn caps_come_from_repo_config() {
    let repo = repo_with_committed(".sdc-enforcer.toml", "max-lines = 1\nmax-words = 50\n");
    fs::write(
        repo.path().join("lib.rs"),
        "/// One.\n/// Two.\nfn main() {}\n",
    )
    .expect("write file");
    git(repo.path(), &["add", "lib.rs"]);

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:1: docstring has 2 lines, max 1\n"
    );
}

#[test]
fn all_flag_checks_unchanged_files() {
    let repo = repo_with_committed("lib.rs", "fn main() {\n    // hello\n}\n");

    let output = enforce(repo.path(), &["--all"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:2: comment\n"
    );
}

#[test]
fn outside_a_git_repo_is_an_error() {
    let not_a_repo = TempDir::new().expect("temp dir");

    let output = enforce(not_a_repo.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not a git repository"));
}

#[test]
fn repo_without_commits_treats_staged_files_as_changed() {
    let repo = TempDir::new().expect("temp dir");
    git(repo.path(), &["init", "--quiet"]);
    fs::write(repo.path().join("lib.rs"), "fn main() {\n    // hello\n}\n").expect("write file");
    git(repo.path(), &["add", "lib.rs"]);

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:2: comment\n"
    );
}

#[test]
fn untracked_file_is_checked_by_default() {
    let repo = repo_with_committed("main.rs", "fn main() {}\n");
    fs::write(repo.path().join("new.rs"), "fn new() {\n    // hello\n}\n").expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "new.rs:2: comment\n"
    );
}

#[test]
fn runs_from_a_subdirectory() {
    let repo = repo_with_committed(".sdc-enforcer.toml", "max-lines = 1\n");
    fs::create_dir(repo.path().join("src")).expect("make dir");
    fs::write(
        repo.path().join("src/lib.rs"),
        "/// One.\n/// Two.\nfn main() {}\n",
    )
    .expect("write file");

    let output = enforce(&repo.path().join("src"), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "src/lib.rs:1: docstring has 2 lines, max 1\n"
    );
}

#[test]
fn staged_flag_checks_the_index_not_the_work_tree() {
    let repo = repo_with_committed("lib.rs", "fn main() {\n}\n");
    fs::write(repo.path().join("lib.rs"), "fn main() {\n    // hello\n}\n").expect("edit file");
    git(repo.path(), &["add", "lib.rs"]);
    fs::write(repo.path().join("lib.rs"), "fn main() {\n}\n").expect("revert work tree");

    let output = enforce(repo.path(), &["--staged"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:2: comment\n"
    );
}

#[test]
fn non_ascii_path_is_checked() {
    let repo = repo_with_committed("café.rs", "fn main() {\n}\n");
    fs::write(
        repo.path().join("café.rs"),
        "fn main() {\n    // hello\n}\n",
    )
    .expect("edit file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "café.rs:2: comment\n"
    );
}

#[test]
fn user_diff_prefix_settings_do_not_hide_changes() {
    let repo = repo_with_committed("lib.rs", "fn main() {\n}\n");
    git(repo.path(), &["config", "diff.noprefix", "true"]);
    fs::write(repo.path().join("lib.rs"), "fn main() {\n    // hello\n}\n").expect("edit file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:2: comment\n"
    );
}

#[test]
fn lines_merged_from_another_branch_are_not_this_change() {
    let repo = repo_with_committed("lib.rs", "fn main() {\n}\n");
    git(repo.path(), &["switch", "--quiet", "-c", "other"]);
    fs::write(
        repo.path().join("lib.rs"),
        "fn main() {\n    // from other\n}\n",
    )
    .expect("edit file");
    git(repo.path(), &["commit", "--quiet", "-am", "other"]);
    git(repo.path(), &["switch", "--quiet", "-"]);
    fs::write(repo.path().join("extra.rs"), "fn extra() {}\n").expect("write file");
    git(repo.path(), &["add", "extra.rs"]);
    git(repo.path(), &["commit", "--quiet", "-m", "extra"]);
    git(
        repo.path(),
        &["merge", "--quiet", "--no-commit", "--no-ff", "other"],
    );

    let output = enforce(repo.path(), &["--staged"]);

    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn language_is_chosen_by_extension() {
    let repo = repo_with_committed("main.go", "package main\n\nfunc main() {\n}\n");
    fs::write(
        repo.path().join("main.go"),
        "package main\n\nfunc main() {\n\t// hi\n}\n",
    )
    .expect("edit file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "main.go:4: comment\n"
    );
}

#[test]
fn added_line_that_looks_like_a_diff_header_does_not_redirect_hunks() {
    let repo = repo_with_committed(
        "lib.rs",
        "const S: &str = \"x\";\nfn a() {}\nfn b() {}\nfn c() {\n}\n",
    );
    fs::write(
        repo.path().join("lib.rs"),
        "const S: &str = \"\n++ other.rs\n\";\nfn a() {}\nfn b() {}\nfn c() {\n    // hi\n}\n",
    )
    .expect("edit file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:7: comment\n"
    );
}

#[test]
fn copied_file_counts_as_wholly_new_despite_copy_detection() {
    let original = "fn a() {\n    // old\n}\nfn b() {}\nfn c() {}\nfn d() {}\n";
    let repo = repo_with_committed("a.rs", original);
    git(repo.path(), &["config", "diff.renames", "copies"]);
    fs::write(repo.path().join("a.rs"), format!("{original}fn e() {{}}\n")).expect("edit file");
    fs::write(repo.path().join("b.rs"), original).expect("copy file");
    git(repo.path(), &["add", "a.rs", "b.rs"]);

    let output = enforce(repo.path(), &["--staged"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "b.rs:2: comment\n");
}

#[test]
fn language_is_chosen_by_file_name_and_shebang() {
    let repo = repo_with_committed("README", "x\n");
    fs::write(
        repo.path().join("Gemfile"),
        "source \"https://rubygems.org\"\n# no\n",
    )
    .expect("write file");
    fs::write(
        repo.path().join("tool"),
        "#!/usr/bin/env python3\nprint(1)\n# no\n",
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Gemfile:2: comment\ntool:3: comment\n"
    );
}

#[test]
fn helm_values_files_allow_helm_doc_comments() {
    let repo = repo_with_committed("README", "x\n");
    fs::create_dir(repo.path().join("chart")).expect("make dir");
    fs::write(
        repo.path().join("chart/values.yaml"),
        "# -- The count.\nreplicas: 1\n# no\nimage: x\n",
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "chart/values.yaml:3: comment\n"
    );
}

#[test]
fn actions_and_cloudformation_templates_are_detected() {
    let repo = repo_with_committed(".sdc-enforcer.toml", "max-words = 2\n");
    fs::write(
        repo.path().join("action.yml"),
        "name: A\ndescription: Greets the user.\n",
    )
    .expect("write file");
    fs::write(
        repo.path().join("stack.yaml"),
        "AWSTemplateFormatVersion: \"2010-09-09\"\nDescription: Builds the stack.\n",
    )
    .expect("write file");
    fs::write(
        repo.path().join("stack.json"),
        "{\n  \"AWSTemplateFormatVersion\": \"2010-09-09\",\n  \"Description\": \"Builds the stack.\"\n}\n",
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "action.yml:2: docstring has 3 words, max 2\n\
         stack.json:3: docstring has 3 words, max 2\n\
         stack.yaml:2: docstring has 3 words, max 2\n"
    );
}

#[test]
fn base_flag_checks_only_lines_the_branch_changed() {
    let repo = repo_with_committed("old.rs", "fn old() {\n    // inherited\n}\n");
    git(repo.path(), &["branch", "-M", "main"]);
    git(repo.path(), &["switch", "--quiet", "-c", "feature"]);
    fs::write(repo.path().join("new.rs"), "fn new() {\n    // added\n}\n").expect("write file");
    git(repo.path(), &["add", "new.rs"]);
    git(repo.path(), &["commit", "--quiet", "-m", "feature"]);
    git(repo.path(), &["switch", "--quiet", "main"]);
    fs::write(repo.path().join("main.rs"), "fn m() {\n    // on main\n}\n").expect("write file");
    git(repo.path(), &["add", "main.rs"]);
    git(repo.path(), &["commit", "--quiet", "-m", "main moves on"]);
    git(repo.path(), &["switch", "--quiet", "feature"]);
    fs::write(repo.path().join("new.rs"), "fn new() {}\n").expect("dirty work tree");

    let output = enforce(repo.path(), &["--base", "main"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "new.rs:2: comment\n"
    );
}

#[test]
fn base_flag_with_unknown_ref_is_an_error() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");

    let output = enforce(repo.path(), &["--base=nope"]);

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn base_flag_needs_a_ref() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");

    let output = enforce(repo.path(), &["--base"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--base needs a git ref"));

    let flag_like = enforce(repo.path(), &["--base=--output=x"]);
    assert_eq!(flag_like.status.code(), Some(2));
}

#[test]
fn excluded_paths_are_skipped() {
    let repo = repo_with_committed(
        ".sdc-enforcer.toml",
        "exclude = [\"vendor/\", \"*.pb.go\", \"/gen\"]\n",
    );
    let bad = "fn f() {\n    // no\n}\n";
    for path in [
        "vendor/a/lib.rs",
        "api/x.pb.go",
        "gen/lib.rs",
        "src/gen/lib.rs",
    ] {
        let file = repo.path().join(path);
        fs::create_dir_all(file.parent().expect("has parent")).expect("make dir");
        let contents = if path.ends_with(".go") {
            "package api\n\nfunc f() {\n\t// no\n}\n"
        } else {
            bad
        };
        fs::write(file, contents).expect("write file");
    }

    let output = enforce(repo.path(), &["--all"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "src/gen/lib.rs:2: comment\n"
    );
}

#[test]
fn generated_files_are_skipped() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");
    fs::write(
        repo.path().join("api.pb.go"),
        "// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage api\n\nfunc f() {\n\t// generated\n}\n",
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn custom_directives_come_from_repo_config() {
    let repo = repo_with_committed(".sdc-enforcer.toml", "directives = ['TICKET-\\d+']\n");
    fs::write(
        repo.path().join("lib.rs"),
        "fn main() {\n    // TICKET-12\n    // TICKET-12 because\n}\n",
    )
    .expect("write file");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "lib.rs:3: comment\n"
    );
}

#[test]
fn invalid_custom_directive_is_an_error() {
    let repo = repo_with_committed(".sdc-enforcer.toml", "directives = ['(']\n");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid directive pattern"));
}

#[test]
fn staged_flag_reads_many_files_at_once() {
    let repo = repo_with_committed("keep.rs", "fn keep() {}\n");
    for name in ["a.rs", "b c.rs", "d.rs"] {
        fs::write(repo.path().join(name), "fn f() {\n    // no\n}\n").expect("write file");
    }
    fs::write(repo.path().join("e.rs"), "fn f() {}\n").expect("write file");
    git(repo.path(), &["add", "."]);

    let output = enforce(repo.path(), &["--staged"]);

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "a.rs:2: comment\nb c.rs:2: comment\nd.rs:2: comment\n"
    );
}

#[test]
fn help_and_version_work_outside_a_git_repo() {
    let not_a_repo = TempDir::new().expect("temp dir");

    let help = enforce(not_a_repo.path(), &["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: sdc-enforcer"));

    let version = enforce(not_a_repo.path(), &["--version"]);
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        format!("sdc-enforcer {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unknown_and_conflicting_flags_exit_with_setup_error() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");

    let unknown = enforce(repo.path(), &["--stage"]);
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unexpected argument '--stage'"));

    let conflict = enforce(repo.path(), &["--all", "--staged"]);
    assert_eq!(conflict.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("choose at most one"));
}

#[test]
fn unreadable_config_file_fails_closed() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");
    fs::write(repo.path().join(".sdc-enforcer.toml"), [0xff, 0xfe]).expect("write invalid utf8");

    let output = enforce(repo.path(), &[]);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains(".sdc-enforcer.toml"));
}

#[test]
fn path_with_spaces_is_checked_in_work_tree_and_staged() {
    let repo = repo_with_committed("my file.rs", "fn main() {\n}\n");
    fs::write(
        repo.path().join("my file.rs"),
        "fn main() {\n    // hello\n}\n",
    )
    .expect("edit file");

    let work_tree = enforce(repo.path(), &[]);
    assert_eq!(work_tree.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&work_tree.stdout),
        "my file.rs:2: comment\n"
    );

    git(repo.path(), &["add", "my file.rs"]);
    let staged = enforce(repo.path(), &["--staged"]);
    assert_eq!(staged.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&staged.stdout),
        "my file.rs:2: comment\n"
    );
}

#[test]
fn staged_submodule_gitlink_does_not_fail_staged_check() {
    let repo = repo_with_committed("lib.rs", "fn main() {}\n");
    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(repo.path())
        .envs(HERMETIC_GIT)
        .output()
        .expect("git rev-parse");
    assert!(head.status.success());
    let sha = String::from_utf8_lossy(&head.stdout).trim().to_string();
    git(
        repo.path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{sha},sub"),
        ],
    );

    let output = enforce(repo.path(), &["--staged"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
}
