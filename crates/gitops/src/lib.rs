//! icm-gitops: one git worktree for each session and repo, diff sizes,
//! `git push` and `gh pr create`. Claude can push when the user's own Claude
//! Code settings allow it; else the app does, after the user approves.
//! Slices 4 and 6 fill these functions. See `docs/API.md`.
mod exec;
mod git;

use icm_core::{workspace, Ctx, Error, Event, EventKind, PrInfo, PrState, PushResult, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The branch name for a session, from the `branchTemplate` setting.
/// `{epic}` and `{session}` are replaced. When the template has no
/// `{session}` and `session` is not empty, `-<session>` is appended, because
/// two worktrees cannot check out the same branch.
pub fn branch_name(template: &str, epic: &str, session: &str) -> String {
    let mut b = template.replace("{epic}", epic);
    if b.contains("{session}") {
        b = b.replace("{session}", session);
    } else if !session.is_empty() {
        b = format!("{b}-{session}");
    }
    let parts: Vec<&str> = b.split('/').filter(|p| !p.is_empty()).collect();
    parts.join("/")
}

/// The epic's linked repo ids, from `epic.yaml`.
fn epic_repos(ctx: &Ctx, epic: &str) -> Result<Vec<String>> {
    Ok(workspace::read_epic_yaml(&ctx.epic_dir(epic)?)?.repos)
}

fn check_session(session: &str) -> Result<()> {
    if icm_core::valid_id(session) {
        Ok(())
    } else {
        Err(Error::Invalid(format!("bad session id: {session:?}")))
    }
}

/// `<home>/worktrees/<epic>/<session>`
fn session_dir(ctx: &Ctx, epic: &str, session: &str) -> Result<PathBuf> {
    ctx.epic_dir(epic)?; // checks the epic id
    check_session(session)?;
    Ok(ctx.worktrees_dir().join(epic).join(session))
}

/// Makes (or reuses) `<home>/worktrees/<epic>/<session>/<repo>` for each
/// linked repo. Returns the worktree paths.
///
/// The branch is `branchTemplate` with `{epic}` and `{session}` replaced. It
/// starts from `prBase` when the repo has that branch, else from the default
/// branch, and it does not track the base (a push sets the upstream).
pub fn ensure_worktrees(ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PathBuf>> {
    let sdir = session_dir(ctx, epic, session)?;
    let branch = branch_name(&ctx.config.branch_template, epic, session);
    if branch.is_empty() || branch.starts_with('-') {
        return Err(Error::Invalid(format!("bad branch name: {branch:?}")));
    }
    let mut out = vec![];
    for id in epic_repos(ctx, epic)? {
        let repo = git::arena_path(ctx, &id)?;
        let wt = sdir.join(&id);
        if wt.join(".git").symlink_metadata().is_ok() {
            if !git::worktree_is_trusted(&repo, &wt) {
                return Err(Error::Invalid(format!(
                    "worktree {} does not belong to repo {id}",
                    wt.display()
                )));
            }
            out.push(wt);
            continue;
        }
        std::fs::create_dir_all(&sdir)?;
        let wts = wt.display().to_string();
        let _ = git::git(ctx, &repo, &["worktree", "prune"]);
        if git::has_branch(ctx, &repo, &branch) {
            git::git(ctx, &repo, &["worktree", "add", &wts, &branch])?;
        } else {
            let base = git::resolve_base(ctx, &repo)?;
            git::git(
                ctx,
                &repo,
                &["worktree", "add", "--no-track", "-b", &branch, &wts, &base.start],
            )?;
        }
        out.push(wt);
    }
    Ok(out)
}

/// Removes the worktrees of a session. The branches (and their commits)
/// stay in the repos. Nothing to remove is not an error.
pub fn remove_worktrees(ctx: &Ctx, epic: &str, session: &str) -> Result<()> {
    let sdir = session_dir(ctx, epic, session)?;
    let linked = epic_repos(ctx, epic).unwrap_or_default();
    if sdir.exists() {
        for entry in std::fs::read_dir(&sdir)? {
            let entry = entry?;
            let id = entry.file_name().to_string_lossy().to_string();
            let wt = entry.path();
            let removed = git::arena_path(ctx, &id)
                .ok()
                .map(|repo| {
                    git::git(
                        ctx,
                        &repo,
                        &["worktree", "remove", "--force", &wt.display().to_string()],
                    )
                    .is_ok()
                })
                .unwrap_or(false);
            if !removed && wt.exists() {
                std::fs::remove_dir_all(&wt)?;
            }
        }
        // The session folder may hold only empty leftovers now.
        let _ = std::fs::remove_dir(&sdir);
        let _ = std::fs::remove_dir(ctx.worktrees_dir().join(epic));
    }
    // A folder that was deleted by hand leaves a stale entry in the repo.
    for id in linked {
        if let Ok(repo) = git::arena_path(ctx, &id) {
            let _ = git::git(ctx, &repo, &["worktree", "prune"]);
        }
    }
    Ok(())
}

/// A session branch that has commits the remote does not have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PendingPush {
    pub repo: String,
    pub branch: String,
    /// Commits not on the upstream (or not on the base, with no upstream).
    pub ahead: u64,
    pub adds: u64,
    pub dels: u64,
}

/// One session branch in one repo, with its worktree.
struct SessionBranch {
    repo: String,
    wt: PathBuf,
    branch: String,
    base: git::Base,
}

/// The existing worktrees of one session, one entry for each linked repo.
fn session_branches(ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<SessionBranch>> {
    let sdir = session_dir(ctx, epic, session)?;
    let mut out = vec![];
    for id in epic_repos(ctx, epic)? {
        let wt = sdir.join(&id);
        let Ok(repo) = git::arena_path(ctx, &id) else { continue };
        // Claude can rewrite `.git` in the worktree: skip a worktree that
        // does not point back at the arena repo.
        if !git::worktree_is_trusted(&repo, &wt) {
            continue;
        }
        let branch = git::current_branch(ctx, &wt)?;
        if branch == "HEAD" {
            continue; // detached: nothing to push
        }
        out.push(SessionBranch {
            repo: id,
            base: git::resolve_base(ctx, &repo)?,
            wt,
            branch,
        });
    }
    Ok(out)
}

/// The worktrees of all sessions of an epic, sorted by session id.
fn epic_branches(ctx: &Ctx, epic: &str) -> Result<Vec<SessionBranch>> {
    let dir = ctx.worktrees_dir().join(ctx.epic_dir(epic).map(|_| epic)?);
    let mut sessions: Vec<String> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect(),
        Err(_) => vec![],
    };
    sessions.sort();
    let mut out = vec![];
    for s in sessions {
        if icm_core::valid_id(&s) {
            out.extend(session_branches(ctx, epic, &s).unwrap_or_default());
        }
    }
    Ok(out)
}

/// The commits a branch would add to the PR, compared with its upstream
/// when it has one, else with the base.
fn pending_of(ctx: &Ctx, b: &SessionBranch) -> (u64, u64, u64) {
    let from = git::upstream(ctx, &b.wt, &b.branch).unwrap_or_else(|| b.base.compare.clone());
    let ahead = git::count_ahead(ctx, &b.wt, &from, &b.branch);
    let (adds, dels) = git::diff_size(ctx, &b.wt, &from, &b.branch);
    (ahead, adds, dels)
}

/// The branches of a session that have commits the remote does not have.
pub fn pending_push(ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PendingPush>> {
    let mut out = vec![];
    for b in session_branches(ctx, epic, session)? {
        let (ahead, adds, dels) = pending_of(ctx, &b);
        if ahead > 0 {
            out.push(PendingPush {
                repo: b.repo,
                branch: b.branch,
                ahead,
                adds,
                dels,
            });
        }
    }
    Ok(out)
}

/// A PR as `gh pr view --json number,state,url` prints it.
#[derive(serde::Deserialize)]
struct GhPr {
    number: u64,
    state: String,
    url: String,
}

enum GhLookup {
    Found(GhPr),
    NoPr,
    /// `gh` is not installed.
    NoGh,
}

fn gh_lookup(ctx: &Ctx, wt: &Path, branch: &str) -> GhLookup {
    match exec::run(
        &ctx.config.gh_bin,
        wt,
        &["pr", "view", branch, "--json", "number,state,url"],
    ) {
        Ok(out) => serde_json::from_str::<GhPr>(&out)
            .map(GhLookup::Found)
            .unwrap_or(GhLookup::NoPr),
        Err(exec::RunError::Missing(_)) => GhLookup::NoGh,
        Err(exec::RunError::Failed(_)) => GhLookup::NoPr,
    }
}

fn pr_state(gh_state: &str) -> PrState {
    match gh_state.to_ascii_uppercase().as_str() {
        "OPEN" => PrState::Open,
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::None,
    }
}

fn session_name(ctx: &Ctx, epic: &str, session: &str) -> String {
    ctx.epic_dir(epic)
        .ok()
        .and_then(|d| workspace::read_sessions(&d).ok())
        .and_then(|l| l.into_iter().find(|s| s.id == session))
        .map(|s| s.name)
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| session.to_string())
}

/// Pushes each session branch that has commits (`git push -u origin <branch>`)
/// and opens a PR to the base with `gh pr create`, unless an open PR exists.
/// Adds one `pr` event for the PRs that it opened.
///
/// A branch with no commits beyond its base is skipped. When `gh` is not
/// installed the branch is still pushed and the result has `s: none`. When a
/// push or `gh pr create` fails, the other repos still go on, their PRs are
/// recorded, and then the first error is returned. A second call finishes the
/// work, because it opens PRs for pushed branches that have none.
pub fn push_session(ctx: &Ctx, epic: &str, session: &str) -> Result<Vec<PushResult>> {
    let branches = session_branches(ctx, epic, session)?;
    let dir = ctx.epic_dir(epic)?;
    let title = session_name(ctx, epic, session);
    let epic_name = workspace::read_epic_yaml(&dir).map(|y| y.name).unwrap_or_default();
    let body = format!(
        "Epic: {}. Session: {title}. Opened from ICM Epic.",
        if epic_name.is_empty() { epic } else { &epic_name }
    );
    let mut results = vec![];
    let mut opened: Vec<(u64, String)> = vec![];
    let mut first_err: Option<Error> = None;
    for b in branches {
        if git::count_ahead(ctx, &b.wt, &b.base.compare, &b.branch) == 0 {
            continue;
        }
        let step = (|| -> Result<PushResult> {
            let up = git::upstream(ctx, &b.wt, &b.branch);
            if up.is_none() || git::count_ahead(ctx, &b.wt, up.as_deref().unwrap_or_default(), &b.branch) > 0 {
                git::git(ctx, &b.wt, &["push", "-u", "origin", &b.branch])?;
            }
            let none = PushResult {
                repo: b.repo.clone(),
                branch: b.branch.clone(),
                s: PrState::None,
                n: None,
                url: None,
            };
            match gh_lookup(ctx, &b.wt, &b.branch) {
                GhLookup::NoGh => Ok(none),
                GhLookup::Found(pr) if pr_state(&pr.state) == PrState::Open => Ok(PushResult {
                    s: PrState::Open,
                    n: Some(pr.number),
                    url: Some(pr.url),
                    ..none
                }),
                _ => {
                    let out = exec::run_ok(
                        &ctx.config.gh_bin,
                        &b.wt,
                        &[
                            "pr",
                            "create",
                            "--base",
                            &b.base.name,
                            "--head",
                            &b.branch,
                            "--title",
                            &title,
                            "--body",
                            &body,
                        ],
                    )?;
                    let url = out
                        .lines()
                        .rev()
                        .find(|l| l.contains("/pull/"))
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    let n = match git::pr_number_from_url(&url) {
                        Some(n) => n,
                        None => match gh_lookup(ctx, &b.wt, &b.branch) {
                            GhLookup::Found(pr) => pr.number,
                            _ => return Err(Error::Process(format!("gh pr create gave no PR number: {out}"))),
                        },
                    };
                    opened.push((n, b.base.name.clone()));
                    Ok(PushResult {
                        s: PrState::Open,
                        n: Some(n),
                        url: Some(url),
                        ..none
                    })
                }
            }
        })();
        match step {
            Ok(r) => results.push(r),
            Err(e) => {
                first_err.get_or_insert(Error::Process(format!("{}: {e}", b.repo)));
            }
        }
    }
    if !opened.is_empty() {
        let mut bases: Vec<&str> = vec![];
        for (_, base) in &opened {
            if !bases.contains(&base.as_str()) {
                bases.push(base);
            }
        }
        let nums: Vec<String> = opened.iter().map(|(n, _)| format!("PR #{n}")).collect();
        let ev = Event {
            d: workspace::today(),
            k: EventKind::Pr,
            t: format!("{} opened", nums.join(" + ")),
            s: format!("{title} \u{2192} {}", bases.join(", ")),
            plan: false,
        };
        workspace::append_history(&dir, &ev)?;
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(results),
    }
}

/// Branch, diff size and PR state for each repo linked to the epic, added up
/// over the epic's session branches. `gh` is used only when it is installed
/// and the repo has a GitHub remote; otherwise `s` is `none`. A repo that
/// cannot be read gives an empty entry instead of an error.
pub fn epic_repo_status(ctx: &Ctx, epic: &str) -> Result<BTreeMap<String, PrInfo>> {
    let repos = epic_repos(ctx, epic)?;
    let all = epic_branches(ctx, epic)?;
    let mut out = BTreeMap::new();
    for id in repos {
        let mut info = PrInfo {
            branch: Some(branch_name(&ctx.config.branch_template, epic, "")),
            ..Default::default()
        };
        let mine: Vec<&SessionBranch> = all.iter().filter(|b| b.repo == id).collect();
        let github = git::arena_path(ctx, &id)
            .ok()
            .and_then(|p| git::remote_url(ctx, &p))
            .and_then(|u| git::github_web_url(&u))
            .is_some();
        let mut best: Option<(u8, &SessionBranch, Option<GhPr>)> = None;
        let mut gh_missing = false;
        for (i, b) in mine.iter().enumerate() {
            let (a, d) = git::diff_size(ctx, &b.wt, &b.base.compare, &b.branch);
            info.a += a;
            info.d += d;
            let mut found = None;
            if github && !gh_missing {
                match gh_lookup(ctx, &b.wt, &b.branch) {
                    GhLookup::Found(pr) => found = Some(pr),
                    GhLookup::NoGh => gh_missing = true,
                    GhLookup::NoPr => {}
                }
            }
            let rank = found.as_ref().map_or(0, |p| match pr_state(&p.state) {
                PrState::Open => 3,
                PrState::Merged => 2,
                PrState::Closed => 1,
                PrState::None => 0,
            });
            if i == 0 || rank > best.as_ref().map_or(0, |x| x.0) {
                best = Some((rank, b, found));
            }
        }
        if let Some((_, b, pr)) = best {
            info.branch = Some(b.branch.clone());
            if let Some(pr) = pr {
                info.s = pr_state(&pr.state);
                info.n = Some(pr.number);
                info.url = Some(pr.url);
            }
        }
        out.insert(id, info);
    }
    Ok(out)
}

/// The GitHub URL of the epic's branch in one repo: a session branch that
/// is pushed when there is one, else the first session branch, else the
/// epic branch from the template.
pub fn branch_url(ctx: &Ctx, epic: &str, repo: &str) -> Result<String> {
    if !epic_repos(ctx, epic)?.iter().any(|r| r == repo) {
        return Err(Error::NotFound(format!("repo {repo} in {epic}")));
    }
    let path = git::arena_path(ctx, repo)?;
    let web = git::remote_url(ctx, &path)
        .and_then(|u| git::github_web_url(&u))
        .ok_or_else(|| Error::Invalid(format!("{repo} has no GitHub remote")))?;
    let mine: Vec<SessionBranch> = epic_branches(ctx, epic)?
        .into_iter()
        .filter(|b| b.repo == repo)
        .collect();
    let branch = mine
        .iter()
        .find(|b| git::upstream(ctx, &b.wt, &b.branch).is_some())
        .or(mine.first())
        .map(|b| b.branch.clone())
        .unwrap_or_else(|| branch_name(&ctx.config.branch_template, epic, ""));
    Ok(format!("{web}/tree/{}", git::encode_branch(&branch)))
}
