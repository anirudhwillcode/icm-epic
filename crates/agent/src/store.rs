//! `<epic>/.icm/sessions.json`: load, save and locked updates.
//!
//! One process-wide lock guards every read-modify-write, so the run threads,
//! the commands and the terminal never overwrite each other.
use icm_core::workspace::{atomic_write, read_sessions, sessions_file};
use icm_core::{Result, Session};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

static LOCK: Mutex<()> = Mutex::new(());

/// Takes the store lock. A panic in another thread does not poison it.
pub fn lock() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

/// Reads the sessions of the epic folder `dir`. No lock.
///
/// Claude can write this file, so a `claude_id` that is not a plain UUID is
/// dropped. It goes into argv, and a value such as `--permission-mode=...`
/// would read as a flag.
pub fn load(dir: &Path) -> Result<Vec<Session>> {
    let mut list = read_sessions(dir)?;
    for s in &mut list {
        if s.claude_id.as_deref().is_some_and(|c| !valid_claude_id(c)) {
            s.claude_id = None;
        }
    }
    Ok(list)
}

/// True for a hyphenated UUID such as `8915d5ca-6b0d-4439-b256-de2a70b5aedf`.
pub fn valid_claude_id(c: &str) -> bool {
    c.len() == 36 && uuid::Uuid::try_parse(c).is_ok()
}

/// Writes the sessions atomically. No lock.
pub fn save(dir: &Path, list: &[Session]) -> Result<()> {
    let json = serde_json::to_vec_pretty(list)?;
    atomic_write(&sessions_file(dir), &json)
}

/// Locks, loads, runs `f`, and saves when `f` returns `Ok`.
pub fn update<R>(dir: &Path, f: impl FnOnce(&mut Vec<Session>) -> Result<R>) -> Result<R> {
    let _g = lock();
    let mut list = load(dir)?;
    let r = f(&mut list)?;
    save(dir, &list)?;
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::{SessionMode, SessionState};

    fn s(id: &str) -> Session {
        Session {
            id: id.into(),
            name: "n".into(),
            state: SessionState::Idle,
            mode: SessionMode::Calm,
            msgs: vec![],
            run: None,
            queue: None,
            claude_id: None,
            ctx: None,
        }
    }

    #[test]
    fn only_uuid_claude_ids_survive_a_load() {
        let d = tempfile::tempdir().unwrap();
        let mut a = s("a");
        a.claude_id = Some("--dangerously-skip-permissions".into());
        let mut b = s("b");
        b.claude_id = Some("8915d5ca-6b0d-4439-b256-de2a70b5aedf".into());
        save(d.path(), &[a, b]).unwrap();
        let l = load(d.path()).unwrap();
        assert_eq!(l[0].claude_id, None);
        assert_eq!(l[1].claude_id.as_deref(), Some("8915d5ca-6b0d-4439-b256-de2a70b5aedf"));
        assert!(!valid_claude_id("{8915d5ca-6b0d-4439-b256-de2a70b5aedf}"));
    }

    #[test]
    fn missing_file_is_empty_and_update_saves() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(d.path()).unwrap().is_empty());
        update(d.path(), |l| {
            l.push(s("a"));
            Ok(())
        })
        .unwrap();
        assert_eq!(load(d.path()).unwrap()[0].id, "a");
    }

    #[test]
    fn a_failed_update_does_not_save() {
        let d = tempfile::tempdir().unwrap();
        let r: Result<()> = update(d.path(), |l| {
            l.push(s("a"));
            Err(icm_core::Error::Invalid("x".into()))
        });
        assert!(r.is_err());
        assert!(load(d.path()).unwrap().is_empty());
    }

    #[test]
    fn a_broken_file_is_an_error_not_a_wipe() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".icm")).unwrap();
        std::fs::write(sessions_file(d.path()), "{oops").unwrap();
        assert!(update(d.path(), |_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(sessions_file(d.path())).unwrap(), "{oops");
    }

    #[test]
    fn concurrent_updates_do_not_lose_writes() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().to_path_buf();
        let hs: Vec<_> = (0..16)
            .map(|i| {
                let p = p.clone();
                std::thread::spawn(move || {
                    update(&p, |l| {
                        l.push(s(&format!("s{i}")));
                        Ok(())
                    })
                    .unwrap()
                })
            })
            .collect();
        hs.into_iter().for_each(|h| h.join().unwrap());
        assert_eq!(load(&p).unwrap().len(), 16);
    }
}
