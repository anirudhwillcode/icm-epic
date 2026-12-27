//! icm-sync: the workspace root as a git repo, synced to GitHub.
//!
//! - `sync_status` only reads: it never makes the repo.
//! - `sync_now` makes the root a repo on first use (branch `main`), keeps
//!   runtime files out with `.gitignore`, commits every change, and, when an
//!   `origin` remote exists, fetches, takes in remote work (fast-forward or
//!   rebase) and pushes. A conflict aborts the rebase and keeps the local
//!   commit, so the user can fix it in a terminal.
//! - `connect_github` runs `gh repo create <name> --private|--public
//!   --source <root> --remote origin --push`, only when the user asks.
//!
//! All tools come from the config (`gitBin`, `ghBin`), so tests use fakes.
mod git;

use git::Git;
use icm_core::workspace::{atomic_write, slugify};
use icm_core::{Ctx, Error, Result, SyncStatus};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

/// One sync at a time in this process (git takes `index.lock`).
static LOCK: Mutex<()> = Mutex::new(());

/// The `.gitignore` lines for files that stay on this computer: session
/// runtime state (claude session ids are local), atomic temp files, epic
/// folders that are still being built, and OS clutter.
pub const IGNORE: &[&str] = &[".icm/", ".*.tmp-*", "/epics/.*/", ".DS_Store"];
const IGNORE_HEAD: &str = "# ICM Epic: runtime files that stay on this computer";

pub fn sync_status(ctx: &Ctx) -> Result<SyncStatus> {
    let root = &ctx.config.root;
    let mut s = SyncStatus {
        last: read_last(ctx),
        ..SyncStatus::default()
    };
    if !root.join(".git").exists() {
        s.last = None;
        return Ok(s);
    }
    let g = git(ctx);
    s.dirty = g.dirty();
    s.remote = g.origin_url().map(|u| remote_display(&u));
    s.enabled = s.remote.is_some();
    if s.enabled && g.has_head() {
        (s.ahead, s.behind) = match g.target() {
            Some(t) => g.ahead_behind(&t),
            None => (g.unpushed(), 0),
        };
    }
    Ok(s)
}

/// Commits all changes in the workspace root and pushes them.
pub fn sync_now(ctx: &Ctx) -> Result<SyncStatus> {
    let _l = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let g = prepare(ctx)?;
    commit_all(&g)?;
    if g.origin_url().is_some() {
        exchange(ctx, &g)?;
    }
    sync_status(ctx)
}

/// Makes the workspace root a git repo (if needed) and creates its GitHub
/// repo with `gh repo create`. Refused when `origin` already exists.
pub fn connect_github(ctx: &Ctx, private: bool) -> Result<SyncStatus> {
    let _l = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let root = &ctx.config.root;
    if root.join(".git").exists() && git(ctx).origin_url().is_some() {
        return Err(Error::Exists("remote origin".into()));
    }
    let g = prepare(ctx)?;
    commit_all(&g)?;
    let name = repo_name(root);
    let src = root.to_string_lossy();
    let vis = if private { "--private" } else { "--public" };
    git::run(
        &ctx.config.gh_bin,
        root,
        &[
            "repo", "create", &name, vis, "--source", &src, "--remote", "origin", "--push",
        ],
    )?;
    write_last(ctx)?;
    sync_status(ctx)
}

/// The GitHub repo name for a root: its folder name as a slug.
pub fn repo_name(root: &Path) -> String {
    slugify(&root.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())
}

/// A remote URL to show: no scheme, no user or token, no `.git`.
/// `git@github.com:you/x.git` and `https://t@github.com/you/x` both give
/// `github.com/you/x`. A local path stays as it is.
pub fn remote_display(url: &str) -> String {
    let u = url.trim();
    let rest = if let Some((_, r)) = u.split_once("://") {
        // drop user:token@ in front of the host
        match r.split_once('/') {
            Some((host, path)) => format!("{}/{path}", host.rsplit('@').next().unwrap_or(host)),
            None => r.rsplit('@').next().unwrap_or(r).to_string(),
        }
    } else if let Some((user_host, path)) = u.split_once(':').filter(|(h, _)| h.contains('@') && !h.contains('/')) {
        format!("{}/{path}", user_host.rsplit('@').next().unwrap_or(user_host))
    } else {
        return u.to_string();
    };
    let rest = rest.trim_end_matches('/');
    rest.strip_suffix(".git").unwrap_or(rest).to_string()
}

/// `Sync 3 files: kyc, api` from the changed paths: the file count and
/// the first three epics, then `+N`.
pub fn commit_message(paths: &[String]) -> String {
    let mut epics: Vec<&str> = Vec::new();
    for p in paths {
        if let Some(slug) = p.strip_prefix("epics/").and_then(|r| r.split('/').next()) {
            if !slug.is_empty() && !epics.contains(&slug) {
                epics.push(slug);
            }
        }
    }
    let n = paths.len();
    let mut m = format!("Sync {n} file{}", if n == 1 { "" } else { "s" });
    if !epics.is_empty() {
        m.push_str(": ");
        m.push_str(&epics.iter().take(3).copied().collect::<Vec<_>>().join(", "));
        if epics.len() > 3 {
            m.push_str(&format!(" +{}", epics.len() - 3));
        }
    }
    m
}

/// Adds the missing `IGNORE` lines to a `.gitignore` text. Other lines stay.
pub fn merge_gitignore(old: &str) -> Option<String> {
    let have: Vec<&str> = old.lines().map(str::trim).collect();
    let missing: Vec<&str> = IGNORE.iter().copied().filter(|l| !have.contains(l)).collect();
    if missing.is_empty() {
        return None;
    }
    let mut out = old.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    if !have.contains(&IGNORE_HEAD) {
        out.push_str(IGNORE_HEAD);
        out.push('\n');
    }
    for l in missing {
        out.push_str(l);
        out.push('\n');
    }
    Some(out)
}

/* ===================== steps ===================== */

fn git(ctx: &Ctx) -> Git<'_> {
    Git {
        bin: &ctx.config.git_bin,
        root: &ctx.config.root,
    }
}

/// Checks the root, makes it a repo when needed and writes `.gitignore`.
fn prepare(ctx: &Ctx) -> Result<Git<'_>> {
    let root = &ctx.config.root;
    if !root.is_dir() {
        return Err(Error::NotFound(format!("workspace root {}", root.display())));
    }
    let g = git(ctx);
    if !root.join(".git").exists() {
        g.run(&["init", "-q", "-b", "main"])?;
    }
    let gi = root.join(".gitignore");
    let old = std::fs::read_to_string(&gi).unwrap_or_default();
    if let Some(new) = merge_gitignore(&old) {
        atomic_write(&gi, new.as_bytes())?;
    }
    Ok(g)
}

/// Stages everything and commits it. False when there was nothing to commit.
fn commit_all(g: &Git) -> Result<bool> {
    g.run(&["add", "-A"])?;
    let staged = g.run(&["diff", "--cached", "--name-only", "--no-renames"])?;
    let paths: Vec<String> = staged.lines().filter(|l| !l.is_empty()).map(String::from).collect();
    if paths.is_empty() {
        return Ok(false);
    }
    g.run_as_user(&["commit", "-q", "--no-verify", "-m", &commit_message(&paths)])?;
    Ok(true)
}

/// Fetches, takes in remote work, and pushes local commits.
fn exchange(ctx: &Ctx, g: &Git) -> Result<()> {
    g.run(&["fetch", "-q", "origin"])?;
    if !g.has_head() {
        return Ok(());
    }
    let Some(branch) = g.branch() else {
        return Err(Error::Invalid("the workspace repo is not on a branch".into()));
    };
    let mut ahead = 1;
    if let Some(t) = g.target() {
        let (a, b) = g.ahead_behind(&t);
        ahead = a;
        if b > 0 && a == 0 {
            g.run(&["merge", "-q", "--ff-only", &t])?;
        } else if b > 0 {
            if let Err(e) = g.run_as_user(&["rebase", "-q", &t]) {
                let _ = g.run(&["rebase", "--abort"]);
                return Err(Error::Process(format!(
                    "sync conflict: the remote has other changes to the same files. \
                     Fix it with git in {}, then sync again. ({e})",
                    ctx.config.root.display()
                )));
            }
        }
    }
    if ahead > 0 || !g.has_upstream() {
        let refspec = format!("HEAD:refs/heads/{branch}");
        g.run(&["push", "-q", "-u", "origin", &refspec])?;
    }
    write_last(ctx)
}

/* ===================== last sync time ===================== */

#[derive(Serialize, Deserialize)]
struct Last {
    root: String,
    last: String,
}

fn last_file(ctx: &Ctx) -> std::path::PathBuf {
    ctx.config.home.join("sync.json")
}

fn read_last(ctx: &Ctx) -> Option<String> {
    let raw = std::fs::read_to_string(last_file(ctx)).ok()?;
    let l: Last = serde_json::from_str(&raw).ok()?;
    (l.root == ctx.config.root.to_string_lossy()).then_some(l.last)
}

fn write_last(ctx: &Ctx) -> Result<()> {
    let l = Last {
        root: ctx.config.root.to_string_lossy().into_owned(),
        last: chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
    };
    atomic_write(&last_file(ctx), serde_json::to_string(&l)?.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn remote_display_drops_scheme_user_token_and_dot_git() {
        assert_eq!(remote_display("https://github.com/you/icm.git"), "github.com/you/icm");
        assert_eq!(
            remote_display("https://x:ghp_tok@github.com/you/icm"),
            "github.com/you/icm"
        );
        assert_eq!(remote_display("git@github.com:you/icm.git"), "github.com/you/icm");
        assert_eq!(
            remote_display("ssh://git@github.com/you/icm.git/"),
            "github.com/you/icm"
        );
        assert_eq!(remote_display("/srv/git/icm.git"), "/srv/git/icm.git");
        assert_eq!(remote_display("C:/x"), "C:/x");
    }

    #[test]
    fn commit_message_counts_files_and_names_epics() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(commit_message(&p(&[".gitignore"])), "Sync 1 file");
        assert_eq!(
            commit_message(&p(&["epics/kyc/a", "epics/kyc/b", "epics/api/c"])),
            "Sync 3 files: kyc, api"
        );
        assert_eq!(
            commit_message(&p(&["epics/a/x", "epics/b/x", "epics/c/x", "epics/d/x", "epics/e/x"])),
            "Sync 5 files: a, b, c +2"
        );
    }

    #[test]
    fn merge_gitignore_adds_missing_lines_once() {
        let a = merge_gitignore("").unwrap();
        assert!(a.starts_with(IGNORE_HEAD));
        assert!(merge_gitignore(&a).is_none());
        let b = merge_gitignore("node_modules").unwrap();
        assert!(b.starts_with("node_modules\n"));
        let c = merge_gitignore(".icm/\n").unwrap();
        assert_eq!(c.matches(".icm/").count(), 1);
    }

    #[test]
    fn repo_name_is_the_root_folder_slug() {
        assert_eq!(repo_name(&PathBuf::from("/home/u/ICM")), "icm");
        assert_eq!(repo_name(&PathBuf::from("/")), "epic");
    }
}
