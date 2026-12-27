//! icm-repos: the repo arena (`<home>/repos.json`) and epic repo links.
//! See `docs/API.md`. The arena file keeps `{id, path, role}`; the status
//! `st` is computed from git on every `list_repos`.
use icm_core::workspace as ws;
use icm_core::{valid_id, Ctx, Error, Event, EventKind, RepoRef, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// One saved arena entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    id: String,
    path: String,
    #[serde(default)]
    role: String,
}

/// Serialises read-modify-write cycles on `repos.json` and `epic.yaml`.
static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn arena_file(ctx: &Ctx) -> PathBuf {
    ctx.config.home.join("repos.json")
}

/// A missing file is an empty arena. A file that does not parse is an
/// error, so a later write cannot wipe it.
fn load(ctx: &Ctx) -> Result<Vec<Entry>> {
    match std::fs::read_to_string(arena_file(ctx)) {
        Ok(raw) if raw.trim().is_empty() => Ok(vec![]),
        Ok(raw) => Ok(serde_json::from_str(&raw)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

fn save(ctx: &Ctx, list: &[Entry]) -> Result<()> {
    std::fs::create_dir_all(&ctx.config.home)?;
    let json = serde_json::to_string_pretty(list)?;
    ws::atomic_write(&arena_file(ctx), json.as_bytes())
}

/// Runs git (no shell) in `dir`. Returns stdout when git succeeds.
fn git(ctx: &Ctx, dir: &Path, args: &[&str]) -> Option<String> {
    let bin = if ctx.config.git_bin.is_empty() {
        "git"
    } else {
        ctx.config.git_bin.as_str()
    };
    let out = Command::new(bin).arg("-C").arg(dir).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `clean`, `N changes` or `missing`.
fn status(ctx: &Ctx, path: &Path) -> String {
    if !path.is_dir() {
        return "missing".into();
    }
    match git(ctx, path, &["status", "--porcelain"]) {
        Some(o) => match o.lines().filter(|l| !l.trim().is_empty()).count() {
            0 => "clean".into(),
            n => format!("{n} changes"),
        },
        None => "missing".into(),
    }
}

fn to_ref(ctx: &Ctx, e: &Entry) -> RepoRef {
    RepoRef {
        id: e.id.clone(),
        path: e.path.clone(),
        role: e.role.clone(),
        st: status(ctx, Path::new(&e.path)),
    }
}

/// All repos in the arena, with their git status (`st`).
pub fn list_repos(ctx: &Ctx) -> Result<Vec<RepoRef>> {
    Ok(load(ctx)?.iter().map(|e| to_ref(ctx, e)).collect())
}

/// Adds a local git repo by its real path. Errors when the folder is not a
/// git repo or the id is already in the arena.
pub fn add_repo(ctx: &Ctx, path: &Path, role: &str) -> Result<RepoRef> {
    if path.as_os_str().is_empty() || !path.is_dir() {
        return Err(Error::Invalid(format!("not a folder: {}", path.display())));
    }
    let top = git(ctx, path, &["rev-parse", "--show-toplevel"])
        .map(|o| o.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Error::Invalid("not a git repo".into()))?;
    let top = Path::new(&top).canonicalize()?;
    let id = top
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .filter(|n| valid_id(n))
        .ok_or_else(|| Error::Invalid(format!("bad repo folder name: {}", top.display())))?;
    let role = role.trim();
    let _g = lock();
    let mut list = load(ctx)?;
    let path_s = top.to_string_lossy().into_owned();
    if let Some(x) = list.iter().find(|x| x.id == id || x.path == path_s) {
        return Err(Error::Exists(x.id.clone()));
    }
    let entry = Entry {
        id,
        path: path_s,
        role: if role.is_empty() { "Repo".into() } else { role.into() },
    };
    list.push(entry.clone());
    save(ctx, &list)?;
    Ok(to_ref(ctx, &entry))
}

/// Removes a repo from the arena. The folder stays on disk.
pub fn remove_repo(ctx: &Ctx, id: &str) -> Result<()> {
    let _g = lock();
    let mut list = load(ctx)?;
    let n = list.len();
    list.retain(|e| e.id != id);
    if list.len() == n {
        return Err(Error::NotFound(format!("repo {id}")));
    }
    save(ctx, &list)
}

/// The absolute path of an arena repo.
pub fn repo_path(ctx: &Ctx, id: &str) -> Result<PathBuf> {
    load(ctx)?
        .into_iter()
        .find(|e| e.id == id)
        .map(|e| PathBuf::from(e.path))
        .ok_or_else(|| Error::NotFound(format!("repo {id}")))
}

/// Links arena repos to an epic. Returns the epic's repo list.
pub fn link_repos(ctx: &Ctx, epic: &str, ids: &[String]) -> Result<Vec<String>> {
    link_repos_on(ctx, epic, ids, &ws::today())
}

fn link_repos_on(ctx: &Ctx, epic: &str, ids: &[String], today: &str) -> Result<Vec<String>> {
    let dir = ctx.epic_dir(epic)?;
    let _g = lock();
    let arena = load(ctx)?;
    for id in ids {
        if !valid_id(id) {
            return Err(Error::Invalid(format!("bad repo id: {id:?}")));
        }
        if !arena.iter().any(|e| &e.id == id) {
            return Err(Error::NotFound(format!("repo {id}")));
        }
    }
    let mut y = ws::read_epic_yaml(&dir)?;
    let mut add: Vec<String> = vec![];
    for id in ids {
        if !y.repos.contains(id) && !add.contains(id) {
            add.push(id.clone());
        }
    }
    if add.is_empty() {
        return Ok(y.repos);
    }
    y.repos.extend(add.iter().cloned());
    ws::write_epic_yaml(&dir, &y)?;
    ws::append_history(
        &dir,
        &Event {
            d: today.to_string(),
            k: EventKind::Ms,
            t: if add.len() > 1 {
                format!("{} repos linked", add.len())
            } else {
                "Repo linked".into()
            },
            s: add.join(", "),
            plan: false,
        },
    )?;
    Ok(y.repos)
}

/// Unlinks one repo from an epic. Returns the epic's repo list.
pub fn unlink_repo(ctx: &Ctx, epic: &str, id: &str) -> Result<Vec<String>> {
    let dir = ctx.epic_dir(epic)?;
    let _g = lock();
    let mut y = ws::read_epic_yaml(&dir)?;
    if !y.repos.iter().any(|r| r == id) {
        return Err(Error::NotFound(format!("repo {id} in {epic}")));
    }
    y.repos.retain(|r| r != id);
    ws::write_epic_yaml(&dir, &y)?;
    Ok(y.repos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::{epics, noop_sink, Config, EventKind};
    use std::process::Command;
    use tempfile::TempDir;

    struct Env {
        _t: TempDir,
        ctx: Ctx,
        src: PathBuf,
    }

    fn env() -> Env {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let root = t.path().join("root");
        let src = t.path().join("src");
        for d in [&home, &root, &src] {
            std::fs::create_dir_all(d).unwrap();
        }
        let ctx = Ctx::new(Config::defaults(home, root), noop_sink());
        Env { _t: t, ctx, src }
    }

    fn git(dir: &Path, args: &[&str]) {
        let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(
            o.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
    }

    fn mk_repo(env: &Env, name: &str) -> PathBuf {
        let p = env.src.join(name);
        std::fs::create_dir_all(&p).unwrap();
        git(&p, &["init", "-q", "-b", "main"]);
        git(&p, &["config", "user.email", "t@example.com"]);
        git(&p, &["config", "user.name", "T"]);
        std::fs::write(p.join("a.txt"), "a").unwrap();
        git(&p, &["add", "."]);
        git(&p, &["commit", "-q", "-m", "init"]);
        p
    }

    #[test]
    fn list_is_empty_without_file() {
        let e = env();
        assert!(list_repos(&e.ctx).unwrap().is_empty());
    }

    #[test]
    fn add_repo_stores_canonical_toplevel_and_id() {
        let e = env();
        let p = mk_repo(&e, "payments");
        std::fs::create_dir_all(p.join("sub")).unwrap();
        // a sub folder resolves to the top level
        let r = add_repo(&e.ctx, &p.join("sub"), "  Payments API ").unwrap();
        assert_eq!(r.id, "payments");
        assert_eq!(r.role, "Payments API");
        assert_eq!(r.st, "clean");
        assert_eq!(PathBuf::from(&r.path), p.canonicalize().unwrap());
        let raw = std::fs::read_to_string(e.ctx.config.home.join("repos.json")).unwrap();
        assert!(!raw.contains("\"st\""), "status is not saved: {raw}");
        assert_eq!(list_repos(&e.ctx).unwrap(), vec![r]);
    }

    #[test]
    fn add_repo_default_role() {
        let e = env();
        let p = mk_repo(&e, "x");
        assert_eq!(add_repo(&e.ctx, &p, "").unwrap().role, "Repo");
    }

    #[test]
    fn add_repo_rejects_non_git_folder() {
        let e = env();
        let d = e.src.join("plain");
        std::fs::create_dir_all(&d).unwrap();
        let err = add_repo(&e.ctx, &d, "").unwrap_err();
        assert_eq!(err.to_string(), "invalid input: not a git repo");
    }

    #[test]
    fn add_repo_rejects_missing_path_and_file() {
        let e = env();
        assert!(matches!(
            add_repo(&e.ctx, &e.src.join("nope"), ""),
            Err(Error::Invalid(_))
        ));
        let f = e.src.join("f.txt");
        std::fs::write(&f, "x").unwrap();
        assert!(matches!(add_repo(&e.ctx, &f, ""), Err(Error::Invalid(_))));
        assert!(matches!(add_repo(&e.ctx, Path::new(""), ""), Err(Error::Invalid(_))));
    }

    #[test]
    fn add_repo_rejects_duplicate_id_and_path() {
        let e = env();
        let p = mk_repo(&e, "payments");
        add_repo(&e.ctx, &p, "").unwrap();
        assert_eq!(
            add_repo(&e.ctx, &p, "").unwrap_err().to_string(),
            "already exists: payments"
        );
        // same folder name, other place
        let other = e.src.join("deep").join("payments");
        std::fs::create_dir_all(&other).unwrap();
        git(&other, &["init", "-q"]);
        assert!(matches!(add_repo(&e.ctx, &other, ""), Err(Error::Exists(id)) if id == "payments"));
        assert_eq!(list_repos(&e.ctx).unwrap().len(), 1);
    }

    #[test]
    fn add_repo_rejects_unsafe_folder_name() {
        let e = env();
        let p = mk_repo(&e, "bad name");
        assert!(matches!(add_repo(&e.ctx, &p, ""), Err(Error::Invalid(_))));
    }

    #[test]
    fn status_counts_changes_and_missing() {
        let e = env();
        let p = mk_repo(&e, "r");
        add_repo(&e.ctx, &p, "").unwrap();
        std::fs::write(p.join("a.txt"), "changed").unwrap();
        std::fs::write(p.join("b.txt"), "new").unwrap();
        assert_eq!(list_repos(&e.ctx).unwrap()[0].st, "2 changes");
        std::fs::write(p.join("b.txt"), "new").unwrap();
        git(&p, &["checkout", "--", "a.txt"]);
        assert_eq!(list_repos(&e.ctx).unwrap()[0].st, "1 changes");
        std::fs::remove_dir_all(&p).unwrap();
        assert_eq!(list_repos(&e.ctx).unwrap()[0].st, "missing");
    }

    #[test]
    fn remove_repo_keeps_folder() {
        let e = env();
        let p = mk_repo(&e, "r");
        add_repo(&e.ctx, &p, "").unwrap();
        remove_repo(&e.ctx, "r").unwrap();
        assert!(list_repos(&e.ctx).unwrap().is_empty());
        assert!(p.join(".git").exists());
        assert!(matches!(remove_repo(&e.ctx, "r"), Err(Error::NotFound(_))));
    }

    #[test]
    fn repo_path_returns_stored_path() {
        let e = env();
        let p = mk_repo(&e, "r");
        add_repo(&e.ctx, &p, "").unwrap();
        assert_eq!(repo_path(&e.ctx, "r").unwrap(), p.canonicalize().unwrap());
        assert!(matches!(repo_path(&e.ctx, "zz"), Err(Error::NotFound(_))));
    }

    #[test]
    fn corrupt_repos_file_is_an_error_not_a_wipe() {
        let e = env();
        std::fs::write(e.ctx.config.home.join("repos.json"), "{nope").unwrap();
        assert!(list_repos(&e.ctx).is_err());
        let p = mk_repo(&e, "r");
        assert!(add_repo(&e.ctx, &p, "").is_err());
        assert_eq!(
            std::fs::read_to_string(e.ctx.config.home.join("repos.json")).unwrap(),
            "{nope"
        );
    }

    fn two_repos_and_epic(e: &Env) -> String {
        for n in ["alpha", "beta"] {
            let p = mk_repo(e, n);
            add_repo(&e.ctx, &p, "").unwrap();
        }
        epics::create_epic(&e.ctx, "Big epic", None, &[]).unwrap().id
    }

    #[test]
    fn link_repos_updates_yaml_and_history() {
        let e = env();
        let id = two_repos_and_epic(&e);
        let out = link_repos(&e.ctx, &id, &["alpha".into()]).unwrap();
        assert_eq!(out, vec!["alpha"]);
        let dir = e.ctx.epic_dir(&id).unwrap();
        assert_eq!(icm_core::workspace::read_epic_yaml(&dir).unwrap().repos, vec!["alpha"]);
        let ev = icm_core::workspace::read_history(&dir).unwrap();
        let last = ev.iter().find(|x| x.t == "Repo linked").expect("event");
        assert_eq!((last.k, last.s.as_str(), last.plan), (EventKind::Ms, "alpha", false));
        let out = link_repos(&e.ctx, &id, &["alpha".into(), "beta".into()]).unwrap();
        assert_eq!(out, vec!["alpha", "beta"]);
        let ev = icm_core::workspace::read_history(&dir).unwrap();
        assert!(ev.iter().any(|x| x.t == "Repo linked" && x.s == "beta"));
    }

    #[test]
    fn link_repos_many_and_idempotent() {
        let e = env();
        let id = two_repos_and_epic(&e);
        let out = link_repos(&e.ctx, &id, &["alpha".into(), "beta".into(), "alpha".into()]).unwrap();
        assert_eq!(out, vec!["alpha", "beta"]);
        let dir = e.ctx.epic_dir(&id).unwrap();
        let ev = icm_core::workspace::read_history(&dir).unwrap();
        let ev = ev.iter().find(|x| x.t == "2 repos linked").unwrap();
        assert_eq!(ev.s, "alpha, beta");
        let n = icm_core::workspace::read_history(&dir).unwrap().len();
        assert_eq!(
            link_repos(&e.ctx, &id, &["alpha".into()]).unwrap(),
            vec!["alpha", "beta"]
        );
        assert_eq!(
            icm_core::workspace::read_history(&dir).unwrap().len(),
            n,
            "no new event"
        );
    }

    #[test]
    fn link_repos_errors() {
        let e = env();
        let id = two_repos_and_epic(&e);
        assert!(matches!(
            link_repos(&e.ctx, &id, &["ghost".into()]),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            link_repos(&e.ctx, &id, &["../x".into()]),
            Err(Error::Invalid(_))
        ));
        assert!(link_repos(&e.ctx, "no-such-epic", &["alpha".into()]).is_err());
        assert!(matches!(
            link_repos(&e.ctx, "../x", &["alpha".into()]),
            Err(Error::Invalid(_))
        ));
        // nothing was written on failure
        let dir = e.ctx.epic_dir(&id).unwrap();
        assert!(icm_core::workspace::read_epic_yaml(&dir).unwrap().repos.is_empty());
        // one bad id blocks all
        assert!(link_repos(&e.ctx, &id, &["alpha".into(), "ghost".into()]).is_err());
        assert!(icm_core::workspace::read_epic_yaml(&dir).unwrap().repos.is_empty());
    }

    #[test]
    fn link_keeps_unknown_yaml_keys() {
        let e = env();
        let id = two_repos_and_epic(&e);
        let dir = e.ctx.epic_dir(&id).unwrap();
        let mut y = icm_core::workspace::read_epic_yaml(&dir).unwrap();
        y.extra.insert("owner".into(), serde_yaml::Value::String("me".into()));
        icm_core::workspace::write_epic_yaml(&dir, &y).unwrap();
        link_repos(&e.ctx, &id, &["beta".into()]).unwrap();
        assert!(icm_core::workspace::read_epic_yaml(&dir)
            .unwrap()
            .extra
            .contains_key("owner"));
    }

    #[test]
    fn unlink_repo_works() {
        let e = env();
        let id = two_repos_and_epic(&e);
        link_repos(&e.ctx, &id, &["alpha".into(), "beta".into()]).unwrap();
        assert_eq!(unlink_repo(&e.ctx, &id, "alpha").unwrap(), vec!["beta"]);
        let dir = e.ctx.epic_dir(&id).unwrap();
        assert_eq!(icm_core::workspace::read_epic_yaml(&dir).unwrap().repos, vec!["beta"]);
        assert!(matches!(unlink_repo(&e.ctx, &id, "alpha"), Err(Error::NotFound(_))));
        assert!(unlink_repo(&e.ctx, "nope-epic", "beta").is_err());
    }

    #[test]
    fn unlink_works_even_if_repo_left_the_arena() {
        let e = env();
        let id = two_repos_and_epic(&e);
        link_repos(&e.ctx, &id, &["alpha".into()]).unwrap();
        remove_repo(&e.ctx, "alpha").unwrap();
        assert!(unlink_repo(&e.ctx, &id, "alpha").unwrap().is_empty());
    }
}
