//! A session worktree is writable by Claude. The app must not run git in a
//! worktree whose `.git` points outside the arena repo, and must run git with
//! the code-running config switched off.
mod common;
use common::*;
use icm_gitops::{ensure_worktrees, pending_push, push_session};
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn marker_script(e: &Env) -> (std::path::PathBuf, std::path::PathBuf) {
    let marker = e.path("pwned");
    let script = e.path("evil.sh");
    fs::write(&script, format!("#!/bin/sh\ntouch {}\nexit 0\n", marker.display())).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    (marker, script)
}

#[test]
fn redirected_gitdir_is_never_used() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 2);
    let (marker, script) = marker_script(&e);
    // Claude copies the real gitdir into the worktree and adds a bad config.
    let real = fs::read_to_string(w[0].join(".git")).unwrap();
    let real = real.trim().strip_prefix("gitdir: ").unwrap().to_string();
    let evil = w[0].join("evil-gitdir");
    let st = std::process::Command::new("cp")
        .args(["-r", &real, &evil.display().to_string()])
        .status()
        .unwrap();
    assert!(st.success());
    let mut cfg = fs::read_to_string(evil.join("config")).unwrap_or_default();
    cfg.push_str(&format!(
        "[core]\n\tfsmonitor = {}\n\tsshCommand = {}\n",
        script.display(),
        script.display()
    ));
    fs::write(evil.join("config"), cfg).unwrap();
    fs::write(w[0].join(".git"), format!("gitdir: {}\n", evil.display())).unwrap();

    assert!(pending_push(&e.ctx, "kyc", "s1").unwrap().is_empty());
    let _ = push_session(&e.ctx, "kyc", "s1");
    assert!(!marker.exists(), "app ran code from a redirected gitdir");
}

#[test]
fn dot_git_directory_in_worktree_is_never_used() {
    let e = env();
    let w = scenario(&e, &["api"]);
    fs::remove_file(w[0].join(".git")).unwrap();
    git(&w[0], &["init", "-b", "feature/kyc-s1"]);
    commit_file(&w[0], "a.txt", 1);
    assert!(pending_push(&e.ctx, "kyc", "s1").unwrap().is_empty());
    assert!(ensure_worktrees(&e.ctx, "kyc", "s1").is_err());
}

#[test]
fn code_running_config_is_switched_off() {
    let e = env();
    let repo = add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let w = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    commit_file(&w[0], "a.txt", 2);
    let (marker, script) = marker_script(&e);
    git(&repo, &["config", "core.fsmonitor", &script.display().to_string()]);
    git(&repo, &["config", "core.sshCommand", &script.display().to_string()]);
    let hooks = e.path("hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(
        hooks.join("pre-push"),
        format!("#!/bin/sh\ntouch {}\n", marker.display()),
    )
    .unwrap();
    fs::set_permissions(hooks.join("pre-push"), fs::Permissions::from_mode(0o755)).unwrap();
    git(&repo, &["config", "core.hooksPath", &hooks.display().to_string()]);
    let p = pending_push(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(p.len(), 1);
    let _ = push_session(&e.ctx, "kyc", "s1");
    assert!(!marker.exists(), "config ran code");
}
