//! The terminal view: the interactive claude CLI in a PTY (portable-pty).
//!
//! Output goes out as `term://data` (raw bytes, the sink makes base64) and
//! `term://exit` when the process ends. The claude session id of a new
//! session is saved when the user first presses Enter, so a terminal that
//! was opened and closed without a message leaves no id that `--resume`
//! cannot find.
use crate::args::{term_args, IdFlag};
use crate::git::{GitPort, RealGit};
use crate::store;
use icm_core::{AppEvent, Ctx, Error, Result};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct Pending {
    dir: PathBuf,
    session: String,
    id: String,
}

struct Term {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    pending: Mutex<Option<Pending>>,
}

type Terms = Arc<Mutex<HashMap<String, Arc<Term>>>>;

/// Holds the open PTYs. One per app, in `AppState`.
pub struct TermRuntime {
    git: Arc<dyn GitPort>,
    terms: Terms,
}

impl Default for TermRuntime {
    fn default() -> Self {
        Self::new(Arc::new(RealGit))
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn pty_err(e: impl std::fmt::Display) -> Error {
    Error::Process(format!("terminal: {e}"))
}

impl TermRuntime {
    pub fn new(git: Arc<dyn GitPort>) -> Self {
        Self {
            git,
            terms: Terms::default(),
        }
    }

    /// Opens `claude --resume <id>` (or `--session-id <id>` for a new
    /// session) in a PTY, in the epic folder, with `--add-dir` for each
    /// worktree. Output comes as `term://data` events. Returns the term id.
    pub fn open(&self, ctx: &Ctx, epic: &str, session: &str, cols: u16, rows: u16) -> Result<String> {
        let dir = ctx.epic_dir(epic)?;
        let (cid, fresh) = {
            let _g = store::lock();
            let list = store::load(&dir)?;
            let x = list
                .iter()
                .find(|s| s.id == session)
                .ok_or_else(|| Error::NotFound(format!("session {session}")))?;
            match &x.claude_id {
                Some(c) => (c.clone(), false),
                None => (uuid::Uuid::new_v4().to_string(), true),
            }
        };
        let dirs = self.git.ensure_worktrees(ctx, epic, session).unwrap_or_default();
        let flag = if fresh { IdFlag::New(&cid) } else { IdFlag::Resume(&cid) };
        let mut cmd = CommandBuilder::new(&ctx.config.claude_bin);
        cmd.args(term_args(flag, &dirs));
        cmd.cwd(&dir);
        cmd.env("TERM", "xterm-256color");
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(pty_err)?;
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| Error::Process(format!("cannot run {}: {e}", ctx.config.claude_bin)))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(pty_err)?;
        let writer = pair.master.take_writer().map_err(pty_err)?;
        let id = format!("t{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
        let term = Arc::new(Term {
            master: Mutex::new(pair.master),
            writer: Mutex::new(writer),
            killer: Mutex::new(child.clone_killer()),
            pending: Mutex::new(fresh.then(|| Pending {
                dir,
                session: session.into(),
                id: cid,
            })),
        });
        lock(&self.terms).insert(id.clone(), term);
        let (ctx, terms, tid) = (ctx.clone(), self.terms.clone(), id.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => ctx.emit(AppEvent::TermData {
                        term_id: tid.clone(),
                        data: buf[..n].to_vec(),
                    }),
                }
            }
            let _ = child.wait();
            lock(&terms).remove(&tid);
            ctx.emit(AppEvent::TermExit { term_id: tid });
        });
        Ok(id)
    }

    fn get(&self, id: &str) -> Result<Arc<Term>> {
        lock(&self.terms)
            .get(id)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("terminal {id}")))
    }

    pub fn write(&self, term_id: &str, data: &[u8]) -> Result<()> {
        let t = self.get(term_id)?;
        {
            let mut w = lock(&t.writer);
            w.write_all(data)?;
            w.flush()?;
        }
        if data.iter().any(|b| matches!(b, b'\r' | b'\n')) {
            if let Some(p) = lock(&t.pending).take() {
                let _ = store::update(&p.dir, |list| {
                    if let Some(x) = list.iter_mut().find(|s| s.id == p.session && s.claude_id.is_none()) {
                        x.claude_id = Some(p.id);
                    }
                    Ok(())
                });
            }
        }
        Ok(())
    }

    pub fn resize(&self, term_id: &str, cols: u16, rows: u16) -> Result<()> {
        let t = self.get(term_id)?;
        let r = lock(&t.master)
            .resize(PtySize {
                rows: rows.max(1),
                cols: cols.max(1),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(pty_err);
        r
    }

    /// Kills the process. Closing an id that is already gone is fine.
    pub fn close(&self, term_id: &str) -> Result<()> {
        if let Some(t) = lock(&self.terms).get(term_id).cloned() {
            let _ = lock(&t.killer).kill();
        }
        Ok(())
    }
}

impl Drop for TermRuntime {
    fn drop(&mut self) {
        for t in lock(&self.terms).values() {
            let _ = lock(&t.killer).kill();
        }
    }
}
