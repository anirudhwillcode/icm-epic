//! icm-sync against real temp git repos, a bare origin and a fake `gh`.
//! Git runs through a wrapper script that ignores the user's global config,
//! so the tests never read or change the real ~/.gitconfig, ~/ICM or ~/.icm.
use icm_core::{noop_sink, Config, Ctx, Error};
use icm_sync::{connect_github, sync_now, sync_status};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

struct Env {
    tmp: tempfile::TempDir,
    ctx: Ctx,
}

impl Env {
    fn p(&self, rel: &str) -> PathBuf {
        self.tmp.path().join(rel)
    }
    fn root(&self) -> &Path {
        &self.ctx.config.root
    }
    fn write(&self, rel: &str, text: &str) {
        let f = self.root().join(rel);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, text).unwrap();
    }
    fn gh_calls(&self) -> Vec<String> {
        fs::read_to_string(self.p("gh.log"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }
}

fn script(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The fake tools, written once for all tests. Each test links to them from
/// its own `bin/`: writing a script while another test thread forks gives
/// "Text file busy" when the script runs.
fn shared_bin() -> &'static Path {
    static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
    DIR.get_or_init(|| {
        let d = tempfile::tempdir().unwrap();
        let cfg = "#!/bin/sh\nexport GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_CONFIG_NOSYSTEM=1\n";
        // a configured user
        script(
            &d.path().join("git"),
            &format!("{cfg}export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com\nexec git \"$@\"\n"),
        );
        // no identity in the env or in any config file
        script(
            &d.path().join("git-noid"),
            &format!("{cfg}unset GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL EMAIL\nexec git \"$@\"\n"),
        );
        // A fake `gh`: it logs its arguments. `repo create <name> ... --source
        // <dir> --push` adds the test's bare `origin.git` as `origin` and
        // pushes HEAD, as the real gh does. It fails when HEAD has no commit,
        // or when the file `gh.fail` exists. Paths come from the link's folder.
        script(
            &d.path().join("gh"),
            r#"#!/bin/bash
D="$(cd "$(dirname "$0")/.." && pwd)"
G="$D/bin/git"
echo "$@" >> "$D/gh.log"
[ -f "$D/gh.fail" ] && { echo "gh: HTTP 422 name already exists" >&2; exit 1; }
[ "$1 $2" = "repo create" ] || exit 2
src=""; push=0
while [ $# -gt 0 ]; do
  case "$1" in --source) src="$2"; shift;; --push) push=1;; esac
  shift
done
"$G" -C "$src" rev-parse --verify -q HEAD >/dev/null || { echo "no commits" >&2; exit 1; }
"$G" -C "$src" remote add origin "$D/origin.git"
[ $push = 1 ] && "$G" -C "$src" push -q -u origin HEAD
echo "https://github.com/you/repo"
"#,
        );
        d
    })
    .path()
}

fn env_with(ident: bool) -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("ICM");
    let home = tmp.path().join("home");
    fs::create_dir_all(root.join("epics")).unwrap();
    let bin = tmp.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for n in ["git", "git-noid", "gh"] {
        std::os::unix::fs::symlink(shared_bin().join(n), bin.join(n)).unwrap();
    }
    let mut c = Config::defaults(home, root);
    c.git_bin = bin.join(if ident { "git" } else { "git-noid" }).display().to_string();
    c.gh_bin = bin.join("gh").display().to_string();
    let env = Env {
        ctx: Ctx::new(c, noop_sink()),
        tmp,
    };
    git(
        &env,
        env.tmp.path(),
        &["init", "-q", "--bare", "-b", "main", "origin.git"],
    );
    env
}

fn env() -> Env {
    env_with(true)
}

fn git(e: &Env, dir: &Path, args: &[&str]) -> String {
    let out = Command::new(e.p("bin/git"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn add_origin(e: &Env) {
    let origin = e.p("origin.git").display().to_string();
    git(e, e.root(), &["remote", "add", "origin", &origin]);
}

fn log(e: &Env, dir: &Path) -> Vec<String> {
    git(e, dir, &["log", "--format=%s", "--all"])
        .lines()
        .map(String::from)
        .collect()
}

fn tracked(e: &Env) -> Vec<String> {
    git(e, e.root(), &["ls-files"]).lines().map(String::from).collect()
}

/// A second clone of origin, as another computer would have.
fn other_clone(e: &Env) -> PathBuf {
    let dir = e.p("other");
    let origin = e.p("origin.git").display().to_string();
    git(e, e.tmp.path(), &["clone", "-q", &origin, "other"]);
    dir
}

fn epic(e: &Env, slug: &str) {
    e.write(&format!("epics/{slug}/epic.yaml"), &format!("name: {slug}\n"));
    e.write(&format!("epics/{slug}/notes.md"), "- a note\n");
}

// ---------- sync_status ----------

#[test]
fn status_of_a_plain_folder_is_off_and_changes_nothing() {
    let e = env();
    epic(&e, "kyc");
    let s = sync_status(&e.ctx).unwrap();
    assert!(!s.enabled);
    assert_eq!((s.dirty, s.ahead, s.behind), (0, 0, 0));
    assert!(s.remote.is_none() && s.last.is_none());
    assert!(!e.root().join(".git").exists(), "status must not init the repo");
}

#[test]
fn status_of_a_missing_root_is_off() {
    let e = env();
    fs::remove_dir_all(e.root()).unwrap();
    let s = sync_status(&e.ctx).unwrap();
    assert!(!s.enabled);
    assert_eq!(s.dirty, 0);
}

#[test]
fn status_counts_each_changed_file() {
    let e = env();
    sync_now(&e.ctx).unwrap();
    epic(&e, "kyc");
    e.write("epics/api/epic.yaml", "name: api\n");
    assert_eq!(sync_status(&e.ctx).unwrap().dirty, 3);
}

#[test]
fn status_with_a_remote_that_was_never_pushed_counts_all_commits_as_ahead() {
    let e = env();
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    epic(&e, "api");
    sync_now(&e.ctx).unwrap();
    add_origin(&e);
    let s = sync_status(&e.ctx).unwrap();
    assert!(s.enabled);
    assert_eq!(s.ahead, 2);
    assert_eq!(
        s.remote.as_deref(),
        Some(e.p("origin.git").display().to_string().as_str())
    );
}

#[test]
fn status_never_shows_a_token_in_the_remote() {
    let e = env();
    sync_now(&e.ctx).unwrap();
    git(
        &e,
        e.root(),
        &[
            "remote",
            "add",
            "origin",
            "https://x-token:ghp_secret@github.com/you/icm.git",
        ],
    );
    let s = sync_status(&e.ctx).unwrap();
    assert_eq!(s.remote.as_deref(), Some("github.com/you/icm"));
}

// ---------- sync_now, local ----------

#[test]
fn first_sync_makes_the_root_a_repo_and_commits_everything() {
    let e = env();
    epic(&e, "kyc");
    let s = sync_now(&e.ctx).unwrap();
    assert!(e.root().join(".git").is_dir());
    assert_eq!(git(&e, e.root(), &["branch", "--show-current"]), "main");
    assert_eq!(log(&e, e.root()), vec!["Sync 3 files: kyc"]);
    let t = tracked(&e);
    assert!(t.contains(&"epics/kyc/epic.yaml".to_string()), "{t:?}");
    assert!(t.contains(&".gitignore".to_string()), "{t:?}");
    assert!(!s.enabled, "no remote yet");
    assert_eq!((s.dirty, s.ahead), (0, 0));
}

#[test]
fn runtime_files_are_not_synced() {
    let e = env();
    epic(&e, "kyc");
    e.write("epics/kyc/.icm/sessions.json", "[]");
    e.write("epics/kyc/.notes.md.tmp-1-2", "x");
    e.write("epics/.new-kyc-123/epic.yaml", "x");
    e.write("epics/kyc/.DS_Store", "x");
    sync_now(&e.ctx).unwrap();
    let t = tracked(&e);
    assert!(t.iter().all(|f| !f.contains(".icm/")), "{t:?}");
    assert!(t.iter().all(|f| !f.contains(".tmp-")), "{t:?}");
    assert!(t.iter().all(|f| !f.contains(".new-")), "{t:?}");
    assert!(t.iter().all(|f| !f.contains(".DS_Store")), "{t:?}");
    assert_eq!(sync_status(&e.ctx).unwrap().dirty, 0, "ignored files are not dirty");
}

#[test]
fn gitignore_keeps_user_lines_and_adds_ours_once() {
    let e = env();
    e.write(".gitignore", "secret.txt\n");
    e.write("secret.txt", "x");
    sync_now(&e.ctx).unwrap();
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    let gi = fs::read_to_string(e.root().join(".gitignore")).unwrap();
    assert!(gi.starts_with("secret.txt\n"), "{gi}");
    assert_eq!(gi.matches(".icm/").count(), 1, "{gi}");
    assert!(!tracked(&e).contains(&"secret.txt".to_string()));
}

#[test]
fn sync_with_no_changes_makes_no_commit() {
    let e = env();
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    sync_now(&e.ctx).unwrap();
    assert_eq!(log(&e, e.root()).len(), 1);
}

#[test]
fn commit_message_names_the_changed_epics() {
    let e = env();
    sync_now(&e.ctx).unwrap();
    for s in ["a", "b", "c", "d"] {
        e.write(&format!("epics/{s}/notes.md"), "- x\n");
    }
    sync_now(&e.ctx).unwrap();
    assert_eq!(log(&e, e.root())[0], "Sync 4 files: a, b, c +1");
    e.write("README.md", "hi\n");
    sync_now(&e.ctx).unwrap();
    assert_eq!(log(&e, e.root())[0], "Sync 1 file");
}

#[test]
fn sync_works_without_a_git_identity() {
    let e = env_with(false);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    let who = git(&e, e.root(), &["log", "-1", "--format=%an <%ae>"]);
    assert_eq!(who, "ICM Epic <icm-epic@localhost>");
}

#[test]
fn sync_of_a_missing_root_fails_with_not_found() {
    let e = env();
    fs::remove_dir_all(e.root()).unwrap();
    assert!(matches!(sync_now(&e.ctx), Err(Error::NotFound(_))));
}

#[test]
fn sync_uses_an_existing_repo_and_its_branch() {
    let e = env();
    git(&e, e.root(), &["init", "-q", "-b", "trunk"]);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    assert_eq!(git(&e, e.root(), &["branch", "--show-current"]), "trunk");
}

// ---------- sync_now, with a remote ----------

#[test]
fn sync_pushes_to_origin_and_sets_the_upstream() {
    let e = env();
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    add_origin(&e);
    epic(&e, "api");
    let s = sync_now(&e.ctx).unwrap();
    assert!(s.enabled);
    assert_eq!((s.dirty, s.ahead, s.behind), (0, 0, 0));
    assert!(s.last.is_some());
    assert_eq!(log(&e, &e.p("origin.git")).len(), 2);
    assert_eq!(
        git(&e, e.root(), &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/main"
    );
}

#[test]
fn a_second_sync_pushes_the_new_commit() {
    let e = env();
    add_origin_after_init(&e);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    e.write("epics/kyc/notes.md", "- changed\n");
    let s = sync_now(&e.ctx).unwrap();
    assert_eq!(s.ahead, 0);
    assert_eq!(log(&e, &e.p("origin.git")).len(), 2);
}

fn add_origin_after_init(e: &Env) {
    git(e, e.root(), &["init", "-q", "-b", "main"]);
    add_origin(e);
}

#[test]
fn sync_pulls_changes_made_on_another_computer() {
    let e = env();
    add_origin_after_init(&e);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    let o = other_clone(&e);
    fs::write(o.join("epics/kyc/notes.md"), "- from the laptop\n").unwrap();
    git(&e, &o, &["commit", "-qam", "laptop"]);
    git(&e, &o, &["push", "-q"]);
    let s = sync_now(&e.ctx).unwrap();
    assert_eq!(
        fs::read_to_string(e.root().join("epics/kyc/notes.md")).unwrap(),
        "- from the laptop\n"
    );
    assert_eq!((s.ahead, s.behind), (0, 0));
}

#[test]
fn sync_rebases_local_work_on_remote_work_in_other_files() {
    let e = env();
    add_origin_after_init(&e);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    let o = other_clone(&e);
    fs::write(o.join("epics/kyc/notes.md"), "- laptop\n").unwrap();
    git(&e, &o, &["commit", "-qam", "laptop"]);
    git(&e, &o, &["push", "-q"]);
    e.write("epics/kyc/epic.yaml", "name: kyc v2\n");
    let s = sync_now(&e.ctx).unwrap();
    assert_eq!((s.ahead, s.behind, s.dirty), (0, 0, 0));
    let remote = log(&e, &e.p("origin.git"));
    assert_eq!(remote.len(), 3, "{remote:?}");
    assert_eq!(
        git(&e, e.root(), &["log", "-1", "--format=%P"]).split(' ').count(),
        1,
        "no merge commit"
    );
}

#[test]
fn a_conflict_stops_the_sync_and_leaves_the_repo_usable() {
    let e = env();
    add_origin_after_init(&e);
    epic(&e, "kyc");
    sync_now(&e.ctx).unwrap();
    let o = other_clone(&e);
    fs::write(o.join("epics/kyc/notes.md"), "- laptop\n").unwrap();
    git(&e, &o, &["commit", "-qam", "laptop"]);
    git(&e, &o, &["push", "-q"]);
    e.write("epics/kyc/notes.md", "- desktop\n");
    let err = sync_now(&e.ctx).unwrap_err().to_string();
    assert!(err.contains("conflict"), "{err}");
    assert!(!e.root().join(".git/rebase-merge").exists());
    assert!(!e.root().join(".git/rebase-apply").exists());
    assert_eq!(
        fs::read_to_string(e.root().join("epics/kyc/notes.md")).unwrap(),
        "- desktop\n"
    );
    let s = sync_status(&e.ctx).unwrap();
    assert_eq!((s.ahead, s.behind, s.dirty), (1, 1, 0), "the local commit is kept");
}

#[test]
fn a_failed_push_keeps_the_local_commit_and_reports_the_error() {
    let e = env();
    git(&e, e.root(), &["init", "-q", "-b", "main"]);
    git(
        &e,
        e.root(),
        &["remote", "add", "origin", &e.p("gone.git").display().to_string()],
    );
    epic(&e, "kyc");
    let err = sync_now(&e.ctx).unwrap_err();
    assert!(matches!(err, Error::Process(_)), "{err}");
    assert_eq!(log(&e, e.root()).len(), 1);
}

#[test]
fn last_is_kept_for_this_root_only() {
    let e = env();
    add_origin_after_init(&e);
    epic(&e, "kyc");
    let s = sync_now(&e.ctx).unwrap();
    let last = s.last.clone().unwrap();
    assert!(chrono::DateTime::parse_from_rfc3339(&last).is_ok(), "{last}");
    assert_eq!(sync_status(&e.ctx).unwrap().last, Some(last));
    let mut c = e.ctx.config.clone();
    c.root = e.p("other-root");
    fs::create_dir_all(&c.root).unwrap();
    assert!(sync_status(&Ctx::new(c, noop_sink())).unwrap().last.is_none());
}

#[test]
fn a_local_only_sync_sets_no_last_time() {
    let e = env();
    epic(&e, "kyc");
    assert!(sync_now(&e.ctx).unwrap().last.is_none());
}

// ---------- connect_github ----------

#[test]
fn connect_creates_a_private_repo_from_the_root_and_pushes() {
    let e = env();
    epic(&e, "kyc");
    let s = connect_github(&e.ctx, true).unwrap();
    let calls = e.gh_calls();
    assert_eq!(calls.len(), 1);
    let root = e.root().display().to_string();
    assert_eq!(
        calls[0],
        format!("repo create icm --private --source {root} --remote origin --push")
    );
    assert!(s.enabled);
    assert_eq!((s.ahead, s.dirty), (0, 0));
    assert!(s.last.is_some());
    assert_eq!(log(&e, &e.p("origin.git")), vec!["Sync 3 files: kyc"]);
}

#[test]
fn connect_can_make_a_public_repo() {
    let e = env();
    connect_github(&e.ctx, false).unwrap();
    assert!(e.gh_calls()[0].contains(" --public "), "{:?}", e.gh_calls());
}

#[test]
fn connect_is_refused_when_origin_exists() {
    let e = env();
    add_origin_after_init(&e);
    assert!(matches!(connect_github(&e.ctx, true), Err(Error::Exists(_))));
    assert!(e.gh_calls().is_empty());
}

#[test]
fn connect_reports_a_gh_error_and_keeps_the_local_commit() {
    let e = env();
    fs::write(e.p("gh.fail"), "").unwrap();
    epic(&e, "kyc");
    let err = connect_github(&e.ctx, true).unwrap_err().to_string();
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(log(&e, e.root()).len(), 1);
    assert!(!sync_status(&e.ctx).unwrap().enabled);
}

#[test]
fn connect_without_gh_says_gh_is_missing() {
    let e = env();
    let mut c = e.ctx.config.clone();
    c.gh_bin = e.p("bin/no-gh").display().to_string();
    let err = connect_github(&Ctx::new(c, noop_sink()), true).unwrap_err().to_string();
    assert!(err.contains("no-gh"), "{err}");
}

#[test]
fn connect_uses_the_root_folder_name_as_repo_name() {
    let e = env();
    let mut c = e.ctx.config.clone();
    c.root = e.p("My Work Space");
    fs::create_dir_all(&c.root).unwrap();
    connect_github(&Ctx::new(c, noop_sink()), true).unwrap();
    assert!(
        e.gh_calls()[0].starts_with("repo create my-work-space "),
        "{:?}",
        e.gh_calls()
    );
}
