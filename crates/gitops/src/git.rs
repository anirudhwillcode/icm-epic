//! Small git helpers used by the worktree, push and status code.
use crate::exec::{run, run_ok};
use icm_core::{Ctx, Error, Result};
use std::path::{Path, PathBuf};

/// Config that stops git from running programs named in a repo config or
/// hook. Claude can write in a session worktree, so none of these may run.
const HARDEN: [&str; 6] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.sshCommand=ssh",
];

fn hardened<'a>(args: &[&'a str]) -> Vec<&'a str> {
    HARDEN.iter().copied().chain(args.iter().copied()).collect()
}

/// `git <args>` in `dir`, with the configured git binary and no
/// code-running config.
pub fn git(ctx: &Ctx, dir: &Path, args: &[&str]) -> Result<String> {
    run_ok(&ctx.config.git_bin, dir, &hardened(args))
}

/// True when the git command succeeds.
pub fn git_ok(ctx: &Ctx, dir: &Path, args: &[&str]) -> bool {
    run(&ctx.config.git_bin, dir, &hardened(args)).is_ok()
}

/// True when `wt/.git` is a plain file that points at a worktree entry of
/// the arena repo (`<repo>/.git/worktrees/<name>`). Claude can rewrite
/// that file, so git must not run in a worktree that fails this check.
pub fn worktree_is_trusted(repo: &Path, wt: &Path) -> bool {
    let dot_git = wt.join(".git");
    let Ok(meta) = std::fs::symlink_metadata(&dot_git) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(&dot_git) else {
        return false;
    };
    let Some(target) = text.lines().next().and_then(|l| l.strip_prefix("gitdir:")) else {
        return false;
    };
    let target = Path::new(target.trim());
    let target = if target.is_absolute() {
        target.to_path_buf()
    } else {
        wt.join(target)
    };
    let (Ok(target), Ok(allowed)) = (
        target.canonicalize(),
        repo.join(".git").join("worktrees").canonicalize(),
    ) else {
        return false;
    };
    target.parent() == Some(allowed.as_path())
}

/// A local branch exists.
pub fn has_branch(ctx: &Ctx, repo: &Path, branch: &str) -> bool {
    git_ok(
        ctx,
        repo,
        &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")],
    )
}

fn has_remote_branch(ctx: &Ctx, repo: &Path, branch: &str) -> bool {
    git_ok(
        ctx,
        repo,
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/remotes/origin/{branch}"),
        ],
    )
}

/// The base of a repo: the branch name (for `gh --base`), the ref a new
/// worktree starts from, and the ref used to measure a session's changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    pub name: String,
    pub start: String,
    pub compare: String,
}

/// `prBase` when the repo has it, else the repo's default branch.
pub fn resolve_base(ctx: &Ctx, repo: &Path) -> Result<Base> {
    let want = ctx.config.pr_base.trim();
    let name = if !want.is_empty() && (has_branch(ctx, repo, want) || has_remote_branch(ctx, repo, want)) {
        want.to_string()
    } else {
        default_branch(ctx, repo)?
    };
    let local = has_branch(ctx, repo, &name);
    let remote = has_remote_branch(ctx, repo, &name);
    let start = if local { name.clone() } else { format!("origin/{name}") };
    let compare = if remote { format!("origin/{name}") } else { name.clone() };
    if !local && !remote {
        return Err(Error::NotFound(format!("base branch {name}")));
    }
    Ok(Base { name, start, compare })
}

/// The default branch: what `origin/HEAD` points to, else the branch that
/// is checked out in the main repo.
fn default_branch(ctx: &Ctx, repo: &Path) -> Result<String> {
    if let Ok(r) = git(ctx, repo, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]) {
        if let Some(n) = r.strip_prefix("origin/") {
            if !n.is_empty() {
                return Ok(n.to_string());
            }
        }
    }
    git(ctx, repo, &["symbolic-ref", "--short", "HEAD"])
        .map_err(|_| Error::Invalid(format!("no default branch in {}", repo.display())))
}

/// The upstream of a branch (`origin/x`), when it has one.
pub fn upstream(ctx: &Ctx, wt: &Path, branch: &str) -> Option<String> {
    git(
        ctx,
        wt,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            &format!("{branch}@{{upstream}}"),
        ],
    )
    .ok()
    .filter(|s| !s.is_empty())
}

/// Commits in `to` that are not in `from`.
pub fn count_ahead(ctx: &Ctx, wt: &Path, from: &str, to: &str) -> u64 {
    git(ctx, wt, &["rev-list", "--count", &format!("{from}..{to}")])
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// Lines added and deleted in `to` since it left `from`. Binary files count 0.
pub fn diff_size(ctx: &Ctx, wt: &Path, from: &str, to: &str) -> (u64, u64) {
    let out = git(ctx, wt, &["diff", "--numstat", &format!("{from}...{to}")]).unwrap_or_default();
    parse_numstat(&out)
}

pub fn parse_numstat(s: &str) -> (u64, u64) {
    s.lines().fold((0, 0), |(a, d), l| {
        let mut it = l.split('\t');
        let add = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let del = it.next().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        (a + add, d + del)
    })
}

/// The raw `origin` URL of a repo (not rewritten by `insteadOf`).
pub fn remote_url(ctx: &Ctx, repo: &Path) -> Option<String> {
    git(ctx, repo, &["config", "--get", "remote.origin.url"])
        .ok()
        .filter(|s| !s.is_empty())
}

/// The branch checked out in a worktree.
pub fn current_branch(ctx: &Ctx, wt: &Path) -> Result<String> {
    git(ctx, wt, &["rev-parse", "--abbrev-ref", "HEAD"])
}

/// `https://github.com/<owner>/<repo>` from an `origin` URL, or None when
/// the remote is not on github.com.
pub fn github_web_url(remote: &str) -> Option<String> {
    let r = remote.trim();
    let path = if let Some(p) = r.strip_prefix("git@github.com:") {
        p
    } else if let Some(p) = r.strip_prefix("ssh://git@github.com/") {
        p
    } else if let Some(p) = r
        .strip_prefix("https://github.com/")
        .or_else(|| r.strip_prefix("http://github.com/"))
    {
        p
    } else {
        // https://user:token@github.com/o/r.git
        r.strip_prefix("https://")?.split_once("@github.com/")?.1
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    if parts.next().is_some() || owner.is_empty() || name.is_empty() {
        return None;
    }
    Some(format!("https://github.com/{owner}/{name}"))
}

/// Escapes the characters of a branch name that are not safe in a URL path.
/// Slashes stay, because GitHub reads `tree/feature/x` as a branch.
pub fn encode_branch(b: &str) -> String {
    let mut o = String::new();
    for c in b.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' | '/' | '~' => o.push(c),
            _ => {
                let mut buf = [0u8; 4];
                for byte in c.encode_utf8(&mut buf).bytes() {
                    o.push_str(&format!("%{byte:02X}"));
                }
            }
        }
    }
    o
}

/// The number at the end of `https://github.com/o/r/pull/12`.
pub fn pr_number_from_url(url: &str) -> Option<u64> {
    let u = url.trim().trim_end_matches('/');
    let (head, n) = u.rsplit_once('/')?;
    if !head.ends_with("/pull") {
        return None;
    }
    n.parse().ok()
}

/// Repo id -> real path, from the arena (`<home>/repos.json`).
/// The file is a JSON array of `{id, path, role}`.
pub fn arena_path(ctx: &Ctx, id: &str) -> Result<PathBuf> {
    if !icm_core::valid_id(id) {
        return Err(Error::Invalid(format!("bad repo id: {id:?}")));
    }
    let file = ctx.config.home.join("repos.json");
    let raw = std::fs::read_to_string(&file).map_err(|_| Error::NotFound(format!("repo {id} (no arena)")))?;
    let v: serde_json::Value = serde_json::from_str(&raw)?;
    let list = v.as_array().or_else(|| v.get("repos").and_then(|r| r.as_array()));
    list.into_iter()
        .flatten()
        .find(|r| r.get("id").and_then(|x| x.as_str()) == Some(id))
        .and_then(|r| r.get("path").and_then(|p| p.as_str()))
        .map(PathBuf::from)
        .ok_or_else(|| Error::NotFound(format!("repo {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_urls_are_normalised() {
        let want = Some("https://github.com/acme/api".to_string());
        for u in [
            "git@github.com:acme/api.git",
            "git@github.com:acme/api",
            "https://github.com/acme/api.git",
            "https://github.com/acme/api/",
            "ssh://git@github.com/acme/api.git",
            "https://user:tok@github.com/acme/api.git",
        ] {
            assert_eq!(github_web_url(u), want, "{u}");
        }
    }

    #[test]
    fn non_github_urls_give_none() {
        for u in [
            "",
            "/tmp/origin.git",
            "git@gitlab.com:a/b.git",
            "https://example.com/a/b",
            "git@github.com:solo",
            "https://github.com/a/b/c",
        ] {
            assert_eq!(github_web_url(u), None, "{u}");
        }
    }

    #[test]
    fn branch_names_are_url_safe() {
        assert_eq!(encode_branch("feature/kyc-s1"), "feature/kyc-s1");
        assert_eq!(encode_branch("a b#c?d%"), "a%20b%23c%3Fd%25");
        assert_eq!(encode_branch("é"), "%C3%A9");
    }

    #[test]
    fn pr_number_is_read_from_url() {
        assert_eq!(pr_number_from_url("https://github.com/a/b/pull/143\n"), Some(143));
        assert_eq!(pr_number_from_url("https://github.com/a/b/pull/7/"), Some(7));
        assert_eq!(pr_number_from_url("https://github.com/a/b/issues/7"), None);
        assert_eq!(pr_number_from_url("garbage"), None);
    }

    #[test]
    fn numstat_sums_and_skips_binary() {
        assert_eq!(parse_numstat("3\t1\ta.rs\n-\t-\timg.png\n10\t0\tb.rs\n"), (13, 1));
        assert_eq!(parse_numstat(""), (0, 0));
    }
}
