mod common;
use common::*;
use icm_gitops::{ensure_worktrees, remove_worktrees};

#[test]
fn creates_one_worktree_per_linked_repo_on_a_session_branch() {
    let e = env();
    add_repo(&e, "api", true);
    add_repo(&e, "web", true);
    add_epic(&e, "kyc", &["api", "web"], &[("s1", "Fix login")]);
    let paths = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(
        paths,
        vec![wt_path(&e, "kyc", "s1", "api"), wt_path(&e, "kyc", "s1", "web")]
    );
    for p in &paths {
        assert!(p.join("README.md").exists());
        assert_eq!(git(p, &["rev-parse", "--abbrev-ref", "HEAD"]), "feature/kyc-s1");
    }
}

#[test]
fn branches_from_pr_base_when_it_exists() {
    let e = env();
    let repo = add_repo(&e, "api", true);
    // dev has an extra commit that main lacks
    git(&repo, &["checkout", "dev"]);
    std::fs::write(repo.join("dev.txt"), "x").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "dev work"]);
    git(&repo, &["checkout", "main"]);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let p = &ensure_worktrees(&e.ctx, "kyc", "s1").unwrap()[0];
    assert!(p.join("dev.txt").exists(), "worktree must start from dev");
}

#[test]
fn falls_back_to_default_branch_when_pr_base_is_missing() {
    let e = env();
    add_repo(&e, "api", false); // no dev branch
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let p = &ensure_worktrees(&e.ctx, "kyc", "s1").unwrap()[0];
    assert!(p.join("README.md").exists());
    assert_eq!(git(p, &["rev-parse", "--abbrev-ref", "HEAD"]), "feature/kyc-s1");
}

#[test]
fn template_with_session_placeholder_is_used() {
    let mut e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    e.ctx.config.branch_template = "icm/{epic}/{session}".into();
    let p = &ensure_worktrees(&e.ctx, "kyc", "s1").unwrap()[0];
    assert_eq!(git(p, &["rev-parse", "--abbrev-ref", "HEAD"]), "icm/kyc/s1");
}

#[test]
fn reuses_existing_worktree_and_keeps_its_commits() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let p = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    commit_file(&p, "a.txt", 2);
    let again = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    assert_eq!(p, again);
    assert!(again.join("a.txt").exists());
}

#[test]
fn two_sessions_never_share_a_branch() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "A"), ("s2", "B")]);
    let a = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    let b = ensure_worktrees(&e.ctx, "kyc", "s2").unwrap().remove(0);
    assert_ne!(
        git(&a, &["rev-parse", "--abbrev-ref", "HEAD"]),
        git(&b, &["rev-parse", "--abbrev-ref", "HEAD"])
    );
}

#[test]
fn recreates_worktree_for_an_existing_branch_after_folder_loss() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let p = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    commit_file(&p, "keep.txt", 1);
    std::fs::remove_dir_all(&p).unwrap();
    let p2 = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    assert!(p2.join("keep.txt").exists(), "existing branch is checked out again");
}

#[test]
fn no_linked_repos_gives_empty_list() {
    let e = env();
    add_epic(&e, "kyc", &[], &[("s1", "S")]);
    assert!(ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().is_empty());
}

#[test]
fn rejects_bad_ids_and_unknown_epic_or_repo() {
    let e = env();
    add_epic(&e, "kyc", &["ghost"], &[]);
    assert!(ensure_worktrees(&e.ctx, "../x", "s1").is_err());
    assert!(ensure_worktrees(&e.ctx, "kyc", "../s").is_err());
    assert!(ensure_worktrees(&e.ctx, "nope", "s1").is_err());
    // repo linked but not in the arena
    assert!(ensure_worktrees(&e.ctx, "kyc", "s1").is_err());
}

#[test]
fn remove_worktrees_deletes_folders_and_git_registration() {
    let e = env();
    let repo = add_repo(&e, "api", true);
    add_repo(&e, "web", true);
    add_epic(&e, "kyc", &["api", "web"], &[("s1", "S"), ("s2", "T")]);
    ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    ensure_worktrees(&e.ctx, "kyc", "s2").unwrap();
    remove_worktrees(&e.ctx, "kyc", "s1").unwrap();
    assert!(!wt_path(&e, "kyc", "s1", "api").exists());
    assert!(!e.ctx.config.home.join("worktrees/kyc/s1").exists());
    assert!(wt_path(&e, "kyc", "s2", "api").exists(), "other session stays");
    let list = git(&repo, &["worktree", "list", "--porcelain"]);
    assert!(!list.contains("/s1/"), "{list}");
    assert!(list.contains("/s2/"));
    // the branch (and its commits) stay
    assert!(git(&repo, &["branch", "--list", "feature/kyc-s1"]).contains("feature/kyc-s1"));
}

#[test]
fn remove_worktrees_is_ok_when_nothing_exists() {
    let e = env();
    add_epic(&e, "kyc", &[], &[]);
    remove_worktrees(&e.ctx, "kyc", "s9").unwrap();
    assert!(remove_worktrees(&e.ctx, "kyc", "../s").is_err());
}

#[test]
fn remove_worktrees_handles_a_folder_that_was_deleted_by_hand() {
    let e = env();
    let repo = add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    let p = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    std::fs::remove_dir_all(&p).unwrap();
    remove_worktrees(&e.ctx, "kyc", "s1").unwrap();
    assert!(!git(&repo, &["worktree", "list", "--porcelain"]).contains("/s1/"));
}

#[test]
fn branch_that_looks_like_an_option_is_refused() {
    let mut e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    e.ctx.config.branch_template = "--force/{epic}".into();
    assert!(ensure_worktrees(&e.ctx, "kyc", "s1").is_err());
    assert!(!wt_path(&e, "kyc", "s1", "api").exists());
}
