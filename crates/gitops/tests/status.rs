mod common;
use common::*;
use icm_core::PrState;
use icm_gitops::{branch_url, ensure_worktrees, epic_repo_status, push_session};

#[test]
fn no_sessions_gives_none_with_the_epic_branch() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[]);
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!(s.len(), 1);
    let a = &s["api"];
    assert_eq!((a.s, a.n, a.a, a.d), (PrState::None, None, 0, 0));
    assert_eq!(a.branch.as_deref(), Some("feature/kyc"));
}

#[test]
fn no_linked_repos_gives_empty_map() {
    let e = env();
    add_epic(&e, "kyc", &[], &[]);
    assert!(epic_repo_status(&e.ctx, "kyc").unwrap().is_empty());
}

#[test]
fn sums_changes_over_all_session_branches() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "A"), ("s2", "B")]);
    let a = ensure_worktrees(&e.ctx, "kyc", "s1").unwrap().remove(0);
    let b = ensure_worktrees(&e.ctx, "kyc", "s2").unwrap().remove(0);
    commit_file(&a, "a.txt", 3);
    commit_file(&b, "b.txt", 4);
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!((s["api"].a, s["api"].d), (7, 0));
    assert_eq!(s["api"].s, PrState::None, "no PR yet");
    assert_eq!(s["api"].branch.as_deref(), Some("feature/kyc-s1"));
}

#[test]
fn open_pr_shows_number_and_url() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 2);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    let a = &s["api"];
    assert_eq!((a.s, a.n, a.a), (PrState::Open, Some(41), 2));
    assert_eq!(a.url.as_deref(), Some("https://github.com/acme/repo/pull/41"));
}

#[test]
fn merged_pr_is_reported_as_merged() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    std::fs::write(
        e.gh_state_dir().join("api__feature_kyc-s1.json"),
        r#"{"number":5,"state":"MERGED","url":"https://github.com/acme/repo/pull/5"}"#,
    )
    .unwrap();
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!((s["api"].s, s["api"].n), (PrState::Merged, Some(5)));
}

#[test]
fn open_pr_wins_over_merged_in_another_session() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "A"), ("s2", "B")]);
    ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    ensure_worktrees(&e.ctx, "kyc", "s2").unwrap();
    let d = e.gh_state_dir();
    std::fs::write(
        d.join("api__feature_kyc-s1.json"),
        r#"{"number":5,"state":"MERGED","url":"https://github.com/acme/repo/pull/5"}"#,
    )
    .unwrap();
    std::fs::write(
        d.join("api__feature_kyc-s2.json"),
        r#"{"number":6,"state":"OPEN","url":"https://github.com/acme/repo/pull/6"}"#,
    )
    .unwrap();
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!((s["api"].s, s["api"].n), (PrState::Open, Some(6)));
    assert_eq!(s["api"].branch.as_deref(), Some("feature/kyc-s2"));
}

#[test]
fn gh_is_not_called_for_a_repo_without_a_github_remote() {
    let e = env();
    let w = scenario(&e, &["api"]);
    make_remote_local(&e, "api");
    commit_file(&w[0], "a.txt", 1);
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!(s["api"].s, PrState::None);
    assert_eq!(s["api"].a, 1);
    assert!(e.gh_calls().is_empty());
}

#[test]
fn missing_gh_gives_none_but_keeps_the_diff() {
    let mut e = env();
    let w = scenario(&e, &["api"]);
    e.ctx.config.gh_bin = "/no/such/gh".into();
    commit_file(&w[0], "a.txt", 5);
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!((s["api"].s, s["api"].a), (PrState::None, 5));
}

#[test]
fn a_repo_missing_from_the_arena_does_not_break_the_others() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api", "ghost"], &[]);
    let s = epic_repo_status(&e.ctx, "kyc").unwrap();
    assert_eq!(s["api"].s, PrState::None);
    assert_eq!(s["ghost"].s, PrState::None);
}

#[test]
fn unknown_epic_is_an_error() {
    let e = env();
    assert!(epic_repo_status(&e.ctx, "nope").is_err());
    assert!(epic_repo_status(&e.ctx, "../x").is_err());
}

#[test]
fn branch_url_points_to_the_session_branch_on_github() {
    let e = env();
    scenario(&e, &["api"]);
    assert_eq!(
        branch_url(&e.ctx, "kyc", "api").unwrap(),
        "https://github.com/acme/api/tree/feature/kyc-s1"
    );
}

#[test]
fn branch_url_without_sessions_uses_the_epic_branch() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[]);
    assert_eq!(
        branch_url(&e.ctx, "kyc", "api").unwrap(),
        "https://github.com/acme/api/tree/feature/kyc"
    );
}

#[test]
fn branch_url_prefers_a_pushed_branch() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "A"), ("s2", "B")]);
    ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    let b = ensure_worktrees(&e.ctx, "kyc", "s2").unwrap().remove(0);
    commit_file(&b, "x.txt", 1);
    push_session(&e.ctx, "kyc", "s2").unwrap();
    assert!(branch_url(&e.ctx, "kyc", "api")
        .unwrap()
        .ends_with("/tree/feature/kyc-s2"));
}

#[test]
fn branch_url_errors() {
    let e = env();
    add_repo(&e, "api", true);
    add_repo(&e, "web", true);
    add_epic(&e, "kyc", &["api"], &[]);
    make_remote_local(&e, "api");
    assert!(branch_url(&e.ctx, "kyc", "api").is_err(), "not a github remote");
    assert!(branch_url(&e.ctx, "kyc", "web").is_err(), "repo not linked to the epic");
    assert!(branch_url(&e.ctx, "kyc", "../x").is_err());
}
