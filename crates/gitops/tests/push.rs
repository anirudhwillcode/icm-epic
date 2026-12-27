mod common;
use common::*;
use icm_core::workspace::read_history;
use icm_core::PrState;
use icm_gitops::{pending_push, push_session};

#[test]
fn nothing_pending_without_commits() {
    let e = env();
    scenario(&e, &["api"]);
    assert!(pending_push(&e.ctx, "kyc", "s1").unwrap().is_empty());
}

#[test]
fn pending_lists_branch_ahead_and_diff_size() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 3);
    commit_file(&w[0], "b.txt", 2);
    let p = pending_push(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!((p[0].repo.as_str(), p[0].branch.as_str()), ("api", "feature/kyc-s1"));
    assert_eq!((p[0].ahead, p[0].adds, p[0].dels), (2, 5, 0));
}

#[test]
fn pending_counts_deleted_lines() {
    let e = env();
    let w = scenario(&e, &["api"]);
    std::fs::write(w[0].join("README.md"), "changed\n").unwrap();
    git(&w[0], &["commit", "-am", "edit"]);
    let p = pending_push(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((p[0].adds, p[0].dels), (1, 1));
}

#[test]
fn pending_is_empty_without_worktrees() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "S")]);
    assert!(pending_push(&e.ctx, "kyc", "s1").unwrap().is_empty());
}

#[test]
fn pending_only_counts_commits_after_the_last_push() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    assert!(pending_push(&e.ctx, "kyc", "s1").unwrap().is_empty());
    commit_file(&w[0], "b.txt", 4);
    let p = pending_push(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((p[0].ahead, p[0].adds), (1, 4));
}

#[test]
fn pending_rejects_bad_ids() {
    let e = env();
    add_epic(&e, "kyc", &[], &[]);
    assert!(pending_push(&e.ctx, "kyc", "../x").is_err());
    assert!(pending_push(&e.ctx, "../k", "s1").is_err());
}

#[test]
fn push_sends_branch_to_origin_and_opens_a_pr() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 3);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(
        (r[0].repo.as_str(), r[0].branch.as_str(), r[0].s, r[0].n),
        ("api", "feature/kyc-s1", PrState::Open, Some(41))
    );
    assert_eq!(r[0].url.as_deref(), Some("https://github.com/acme/repo/pull/41"));
    // the bare origin has the branch
    assert!(git(&bare(&e, "api"), &["branch", "--list", "feature/kyc-s1"]).contains("feature/kyc-s1"));
    // upstream is set
    assert_eq!(
        git(&w[0], &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/feature/kyc-s1"
    );
    let calls = e.gh_calls();
    let create = calls
        .iter()
        .find(|c| c.starts_with("pr create"))
        .expect("pr create ran");
    assert!(create.contains("--base dev"), "{create}");
    assert!(create.contains("--head feature/kyc-s1"), "{create}");
    assert!(create.contains("--title Fix login"), "{create}");
    assert!(create.contains("--body"), "{create}");
}

#[test]
fn push_adds_one_pr_event_to_history() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    let h = read_history(&e.epic_dir("kyc")).unwrap();
    let ev = h.last().unwrap();
    assert_eq!(ev.k.as_str(), "pr");
    assert_eq!(ev.t, "PR #41 opened");
    assert_eq!(ev.s, "Fix login \u{2192} dev");
    assert!(!ev.plan);
}

#[test]
fn two_repos_give_two_prs_and_one_event() {
    let e = env();
    let w = scenario(&e, &["api", "web"]);
    commit_file(&w[0], "a.txt", 1);
    commit_file(&w[1], "b.txt", 1);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(r.iter().map(|x| x.n.unwrap()).collect::<Vec<_>>(), vec![41, 42]);
    let h = read_history(&e.epic_dir("kyc")).unwrap();
    assert_eq!(h.iter().filter(|x| x.k.as_str() == "pr").count(), 1);
    assert_eq!(h.last().unwrap().t, "PR #41 + PR #42 opened");
}

#[test]
fn repo_without_commits_is_skipped() {
    let e = env();
    let w = scenario(&e, &["api", "web"]);
    commit_file(&w[1], "b.txt", 1);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].repo, "web");
    assert!(git(&bare(&e, "api"), &["branch", "--list", "feature/*"]).is_empty());
}

#[test]
fn nothing_to_push_returns_empty_and_no_event() {
    let e = env();
    scenario(&e, &["api"]);
    assert!(push_session(&e.ctx, "kyc", "s1").unwrap().is_empty());
    assert!(e.gh_calls().is_empty());
    assert!(read_history(&e.epic_dir("kyc")).unwrap().is_empty());
}

#[test]
fn existing_open_pr_is_reused_and_gets_the_new_commits() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    commit_file(&w[0], "b.txt", 1);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((r[0].s, r[0].n), (PrState::Open, Some(41)));
    assert_eq!(e.gh_calls().iter().filter(|c| c.starts_with("pr create")).count(), 1);
    assert_eq!(read_history(&e.epic_dir("kyc")).unwrap().len(), 1, "no second event");
    assert!(git(&bare(&e, "api"), &["log", "--oneline", "feature/kyc-s1"]).contains("add b.txt"));
}

#[test]
fn merged_pr_does_not_block_a_new_one() {
    let e = env();
    let w = scenario(&e, &["api"]);
    std::fs::write(
        e.gh_state_dir().join("api__feature_kyc-s1.json"),
        r#"{"number":9,"state":"MERGED","url":"https://github.com/acme/repo/pull/9"}"#,
    )
    .unwrap();
    commit_file(&w[0], "a.txt", 1);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((r[0].s, r[0].n), (PrState::Open, Some(41)));
}

#[test]
fn push_is_idempotent_when_called_again() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((r.len(), r[0].n), (1, Some(41)));
    assert_eq!(e.gh_calls().iter().filter(|c| c.starts_with("pr create")).count(), 1);
}

#[test]
fn gh_create_failure_is_an_error_and_retry_opens_the_pr() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    std::fs::write(e.gh_state_dir().join("FAIL_CREATE"), "").unwrap();
    let err = push_session(&e.ctx, "kyc", "s1").unwrap_err().to_string();
    assert!(err.contains("boom"), "{err}");
    assert!(
        git(&bare(&e, "api"), &["branch", "--list", "feature/kyc-s1"]).contains("feature"),
        "branch was pushed"
    );
    assert!(read_history(&e.epic_dir("kyc")).unwrap().is_empty());
    std::fs::remove_file(e.gh_state_dir().join("FAIL_CREATE")).unwrap();
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((r[0].s, r[0].n), (PrState::Open, Some(41)));
}

#[test]
fn one_failing_repo_does_not_lose_the_pr_of_another() {
    let e = env();
    let w = scenario(&e, &["api", "web"]);
    commit_file(&w[0], "a.txt", 1);
    commit_file(&w[1], "b.txt", 1);
    // break the push of the second repo
    std::fs::remove_dir_all(bare(&e, "web")).unwrap();
    let err = push_session(&e.ctx, "kyc", "s1");
    assert!(err.is_err());
    let h = read_history(&e.epic_dir("kyc")).unwrap();
    assert_eq!(
        h.last().map(|x| x.t.as_str()),
        Some("PR #41 opened"),
        "api PR is on the timeline"
    );
}

#[test]
fn missing_gh_still_pushes_and_reports_no_pr() {
    let mut e = env();
    let w = scenario(&e, &["api"]);
    e.ctx.config.gh_bin = "/no/such/gh".into();
    commit_file(&w[0], "a.txt", 1);
    let r = push_session(&e.ctx, "kyc", "s1").unwrap();
    assert_eq!((r[0].s, r[0].n, r[0].url.clone()), (PrState::None, None, None));
    assert!(git(&bare(&e, "api"), &["branch", "--list", "feature/kyc-s1"]).contains("feature"));
    assert!(read_history(&e.epic_dir("kyc")).unwrap().is_empty());
}

#[test]
fn pr_base_falls_back_to_default_branch() {
    let e = env();
    add_repo(&e, "api", false);
    add_epic(&e, "kyc", &["api"], &[("s1", "Fix login")]);
    let w = icm_gitops::ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    assert!(e.gh_calls().iter().any(|c| c.contains("--base main")));
    assert_eq!(
        read_history(&e.epic_dir("kyc")).unwrap().last().unwrap().s,
        "Fix login \u{2192} main"
    );
}

#[test]
fn title_falls_back_to_session_id_and_special_chars_stay_one_argument() {
    let e = env();
    add_repo(&e, "api", true);
    add_epic(&e, "kyc", &["api"], &[("s1", "Fix \"login\"; $(rm -rf /) \u{1F600}")]);
    let w = icm_gitops::ensure_worktrees(&e.ctx, "kyc", "s1").unwrap();
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    let create = e.gh_calls().into_iter().find(|c| c.starts_with("pr create")).unwrap();
    assert!(
        create.contains("--title Fix \"login\"; $(rm -rf /) \u{1F600}"),
        "{create}"
    );

    let e2 = env();
    add_repo(&e2, "api", true);
    add_epic(&e2, "kyc", &["api"], &[]);
    let w2 = icm_gitops::ensure_worktrees(&e2.ctx, "kyc", "s7").unwrap();
    commit_file(&w2[0], "a.txt", 1);
    push_session(&e2.ctx, "kyc", "s7").unwrap();
    assert!(e2.gh_calls().iter().any(|c| c.contains("--title s7")));
}

#[test]
fn pr_body_names_the_epic() {
    let e = env();
    let w = scenario(&e, &["api"]);
    commit_file(&w[0], "a.txt", 1);
    push_session(&e.ctx, "kyc", "s1").unwrap();
    let create = e.gh_calls().into_iter().find(|c| c.starts_with("pr create")).unwrap();
    assert!(create.contains("kyc"), "{create}");
}

#[test]
fn push_rejects_bad_ids() {
    let e = env();
    add_epic(&e, "kyc", &[], &[]);
    assert!(push_session(&e.ctx, "kyc", "../s").is_err());
    assert!(push_session(&e.ctx, "../k", "s1").is_err());
}
