//! Test helpers: temp git repos, a bare origin, a fake `gh`, and a ctx.
#![allow(dead_code)]
use icm_core::{noop_sink, Config, Ctx};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub struct Env {
    pub tmp: tempfile::TempDir,
    pub ctx: Ctx,
    pub gh_log: PathBuf,
}

impl Env {
    pub fn path(&self, p: &str) -> PathBuf {
        self.tmp.path().join(p)
    }
    pub fn epic_dir(&self, epic: &str) -> PathBuf {
        self.ctx.config.root.join("epics").join(epic)
    }
    pub fn gh_calls(&self) -> Vec<String> {
        fs::read_to_string(&self.gh_log)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }
    pub fn gh_state_dir(&self) -> PathBuf {
        self.path("gh-state")
    }
}

/// Makes a fake `gh`. `pr view <branch>` prints the JSON in
/// `gh-state/<branch with / as _>.json` (exit 1 when missing). `pr create`
/// records its args, writes a JSON file with a new number and prints the URL.
/// When the file `gh-state/FAIL_CREATE` exists, `pr create` fails.
fn fake_gh(dir: &Path) -> PathBuf {
    let state = dir.join("gh-state");
    fs::create_dir_all(&state).unwrap();
    let script = format!(
        r#"#!/bin/bash
S="{state}"
echo "$@" >> "{log}"
[ "$1" = "pr" ] || exit 2
if [ "$2" = "view" ]; then
  f="$S/$(basename $PWD)__$(echo "$3" | tr "/" "_").json"
  if [ -f "$f" ]; then cat "$f"; exit 0; fi
  echo "no pull requests found for branch \"$3\"" >&2; exit 1
fi
if [ "$2" = "create" ]; then
  [ -f "$S/FAIL_CREATE" ] && {{ echo "boom: gh create failed" >&2; exit 1; }}
  head=""
  while [ $# -gt 0 ]; do [ "$1" = "--head" ] && head="$2"; shift; done
  n=$(( $(cat "$S/COUNTER" 2>/dev/null || echo 40) + 1 ))
  echo $n > "$S/COUNTER"
  url="https://github.com/acme/repo/pull/$n"
  echo "{{\"number\":$n,\"state\":\"OPEN\",\"url\":\"$url\"}}" > "$S/$(basename $PWD)__$(echo "$head" | tr "/" "_").json"
  echo "$url"
  exit 0
fi
exit 2
"#,
        state = state.display(),
        log = dir.join("gh.log").display()
    );
    let p = dir.join("fake-gh");
    fs::write(&p, script).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p
}

pub fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let root = tmp.path().join("root");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(root.join("epics")).unwrap();
    let mut cfg = Config::defaults(home, root);
    cfg.gh_bin = fake_gh(tmp.path()).display().to_string();
    let ctx = Ctx::new(cfg, noop_sink());
    Env {
        gh_log: tmp.path().join("gh.log"),
        tmp,
        ctx,
    }
}

/// A repo with one commit on `main` and a branch `dev`; origin is a bare repo.
/// Returns the repo path. Registers it in `<home>/repos.json`.
pub fn add_repo(env: &Env, id: &str, with_dev: bool) -> PathBuf {
    let bare = env.path(&format!("origin-{id}.git"));
    fs::create_dir_all(&bare).unwrap();
    git(&bare, &["init", "--bare", "-b", "main"]);
    let repo = env.path(&format!("src-{id}/{id}"));
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-b", "main"]);
    fs::write(repo.join("README.md"), "hello\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-m", "init"]);
    git(&repo, &["remote", "add", "origin", &bare.display().to_string()]);
    git(&repo, &["push", "-u", "origin", "main"]);
    if with_dev {
        git(&repo, &["branch", "dev"]);
        git(&repo, &["push", "origin", "dev"]);
    }
    // Look like a GitHub clone. Git still pushes to the bare repo.
    git(
        &repo,
        &[
            "config",
            &format!("url.{}.insteadOf", bare.display()),
            &format!("https://github.com/acme/{id}.git"),
        ],
    );
    git(
        &repo,
        &[
            "config",
            "remote.origin.url",
            &format!("https://github.com/acme/{id}.git"),
        ],
    );
    let p = env.ctx.config.home.join("repos.json");
    let mut list: Vec<serde_json::Value> = fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    list.push(serde_json::json!({"id": id, "path": repo.display().to_string(), "role": "r"}));
    fs::write(&p, serde_json::to_string(&list).unwrap()).unwrap();
    repo
}

/// Writes an epic folder with `epic.yaml` that links these repos, and a
/// `.icm/sessions.json` with one session per `(id, name)`.
pub fn add_epic(env: &Env, id: &str, repos: &[&str], sessions: &[(&str, &str)]) {
    let dir = env.epic_dir(id);
    fs::create_dir_all(dir.join(".icm")).unwrap();
    let yaml = format!(
        "name: {id}\nstatus: active\nstart: 2026-01-01\nend: 2026-02-01\nrepos: [{}]\nmilestones: []\n",
        repos.join(", ")
    );
    fs::write(dir.join("epic.yaml"), yaml).unwrap();
    let list: Vec<_> = sessions
        .iter()
        .map(|(i, n)| serde_json::json!({"id": i, "name": n, "state": "idle", "mode": "calm", "msgs": []}))
        .collect();
    fs::write(dir.join(".icm/sessions.json"), serde_json::to_string(&list).unwrap()).unwrap();
}

/// Commits a new file in a worktree. Returns nothing.
pub fn commit_file(wt: &Path, name: &str, lines: usize) {
    let body: String = (0..lines).map(|i| format!("line {i}\n")).collect();
    fs::write(wt.join(name), body).unwrap();
    git(wt, &["add", "."]);
    git(wt, &["commit", "-m", &format!("add {name}")]);
}

pub fn wt_path(env: &Env, epic: &str, session: &str, repo: &str) -> PathBuf {
    env.ctx
        .config
        .home
        .join("worktrees")
        .join(epic)
        .join(session)
        .join(repo)
}

/// Makes the repo's origin a plain local path (not GitHub).
pub fn make_remote_local(env: &Env, id: &str) {
    let repo = env.path(&format!("src-{id}/{id}"));
    git(
        &repo,
        &[
            "config",
            "remote.origin.url",
            &env.path(&format!("origin-{id}.git")).display().to_string(),
        ],
    );
}

pub fn bare(env: &Env, id: &str) -> PathBuf {
    env.path(&format!("origin-{id}.git"))
}

/// One epic `kyc` with the given repos (each with a dev branch) and one
/// session `s1` called "Fix login", worktrees ready. Returns the worktrees.
pub fn scenario(env: &Env, repos: &[&str]) -> Vec<PathBuf> {
    for r in repos {
        add_repo(env, r, true);
    }
    add_epic(env, "kyc", repos, &[("s1", "Fix login")]);
    icm_gitops::ensure_worktrees(&env.ctx, "kyc", "s1").unwrap()
}
