//! icm-agent: claude CLI sessions and PTY terminals.
//!
//! Calm view: each turn of a session runs
//! `claude -p <text> --output-format stream-json --verbose ...` in the epic
//! folder, with `--add-dir` for each worktree. The stream is parsed into
//! steps, files and a short reply ([`stream`]). One child process per
//! session, so many sessions run at the same time. Sessions are saved in
//! `<epic>/.icm/sessions.json` ([`store`]).
//!
//! Terminal view: the interactive `claude --resume <id>` in a PTY ([`term`]).
//! See `docs/API.md`.
pub mod args;
pub mod git;
pub mod rules;
pub mod store;
pub mod stream;
pub mod term;

pub use git::{GitPort, RealGit};
pub use term::TermRuntime;

pub use args::RunOpts;
use args::{calm_args, IdFlag};
use icm_core::{
    AppEvent, AskAnswer, Ctx, Error, Message, Result, RunInfo, Session, SessionCounts, SessionMode, SessionState,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use stream::{fmt_duration, parse_line, PathBases, RunAcc};

const NEW_NAME: &str = "New session";
const MAX_NAME: usize = 80;

/// One running claude process.
struct RunHandle {
    child: Mutex<Option<Child>>,
    /// Set by stop and delete. A stopped run never writes again.
    stopped: AtomicBool,
}

type Key = (String, String);

struct Inner {
    git: Arc<dyn GitPort>,
    runs: Mutex<HashMap<Key, Arc<RunHandle>>>,
    /// Sessions with a push in progress, so a double approve pushes once.
    pushing: Mutex<std::collections::HashSet<Key>>,
}

/// Removes the session from `Inner::pushing` when dropped.
struct PushGuard<'a>(&'a Inner, Key);
impl Drop for PushGuard<'_> {
    fn drop(&mut self) {
        self.0.pushing.lock().unwrap_or_else(|p| p.into_inner()).remove(&self.1);
    }
}

/// Holds the running claude processes. One per app, in `AppState`.
///
/// Lock order: the store lock first, then `runs`.
pub struct AgentRuntime {
    inner: Arc<Inner>,
}

impl Default for AgentRuntime {
    fn default() -> Self {
        Self::new(Arc::new(RealGit))
    }
}

fn key(epic: &str, session: &str) -> Key {
    (epic.to_string(), session.to_string())
}

fn idx(list: &[Session], id: &str) -> Result<usize> {
    list.iter()
        .position(|s| s.id == id)
        .ok_or_else(|| Error::NotFound(format!("session {id}")))
}

fn emit(ctx: &Ctx, epic: &str, session: &str) {
    ctx.emit(AppEvent::AgentUpdate {
        epic: epic.into(),
        session: session.into(),
    });
}

/// Denies the open approval card, when there is one. True when it did.
fn deny_open_ask(x: &mut Session) -> bool {
    match x
        .msgs
        .iter_mut()
        .rev()
        .find(|m| matches!(m, Message::Ask { done: None, .. }))
    {
        Some(Message::Ask { done, .. }) => {
            *done = Some(AskAnswer::No);
            true
        }
        _ => false,
    }
}

fn auto_name(text: &str) -> String {
    let n = text
        .replace(['.', ',', '!', '?', '@'], "")
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");
    if n.is_empty() {
        "Session".into()
    } else {
        n
    }
}

fn kill(h: &RunHandle) {
    h.stopped.store(true, Ordering::SeqCst);
    let mut g = h.child.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(mut c) = g.take() {
        #[cfg(unix)]
        // The child leads its own process group: kill its tools too.
        unsafe {
            libc::killpg(c.id() as i32, libc::SIGKILL);
        }
        let _ = c.kill();
        let _ = c.wait();
    }
}

struct Io {
    stdout: std::process::ChildStdout,
    stderr: std::process::ChildStderr,
}

/// Starts the CLI and stores the child in the handle.
fn start(bin: &str, cwd: &Path, args: &[String], h: &RunHandle) -> Result<Io> {
    let mut cmd = icm_core::command(bin);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::Process(format!("cannot run {bin}: {e}")))?;
    let io = Io {
        stdout: child.stdout.take().expect("piped"),
        stderr: child.stderr.take().expect("piped"),
    };
    *h.child.lock().unwrap_or_else(|p| p.into_inner()) = Some(child);
    Ok(io)
}

fn tail(s: &str, n: usize) -> String {
    let s = s.trim();
    let c: Vec<char> = s.chars().collect();
    if c.len() <= n {
        s.to_string()
    } else {
        format!("…{}", c[c.len() - n..].iter().collect::<String>())
    }
}

impl AgentRuntime {
    /// A runtime with its own git port (tests pass a fake).
    pub fn new(git: Arc<dyn GitPort>) -> Self {
        Self {
            inner: Arc::new(Inner {
                git,
                runs: Mutex::default(),
                pushing: Mutex::default(),
            }),
        }
    }

    pub fn list_sessions(&self, ctx: &Ctx, epic: &str) -> Result<Vec<Session>> {
        let dir = ctx.epic_dir(epic)?;
        let _g = store::lock();
        let mut list = store::load(&dir)?;
        if self.inner.reconcile(epic, &mut list) {
            store::save(&dir, &list)?;
        }
        Ok(list)
    }

    /// Session counts for the home cards. No error when the epic has no
    /// sessions file.
    pub fn counts(&self, ctx: &Ctx, epic: &str) -> Result<SessionCounts> {
        Ok(icm_core::workspace::session_counts(&self.list_sessions(ctx, epic)?))
    }

    /// A new idle session named "New session".
    pub fn create_session(&self, ctx: &Ctx, epic: &str) -> Result<Session> {
        let dir = ctx.epic_dir(epic)?;
        if !dir.is_dir() {
            return Err(Error::NotFound(format!("epic {epic}")));
        }
        let s = store::update(&dir, |list| {
            let id = loop {
                let id = format!("s{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                if !list.iter().any(|x| x.id == id) {
                    break id;
                }
            };
            let s = Session {
                id,
                name: NEW_NAME.into(),
                state: SessionState::Idle,
                mode: SessionMode::Calm,
                msgs: vec![],
                run: None,
                queue: None,
                claude_id: None,
                ctx: None,
            };
            list.push(s.clone());
            Ok(s)
        })?;
        emit(ctx, epic, &s.id);
        Ok(s)
    }

    pub fn rename_session(&self, ctx: &Ctx, epic: &str, session: &str, name: &str) -> Result<Session> {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err(Error::Invalid("name".into()));
        }
        let name: String = name.chars().take(MAX_NAME).collect();
        self.change(ctx, epic, session, |x| x.name = name)
    }

    /// Stops the process, removes the session and its worktrees.
    pub fn delete_session(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<()> {
        let dir = ctx.epic_dir(epic)?;
        store::update(&dir, |list| {
            let i = idx(list, session)?;
            list.remove(i);
            Ok(())
        })?;
        if let Some(h) = self
            .inner
            .runs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key(epic, session))
        {
            kill(&h);
        }
        if let Err(e) = self.inner.git.remove_worktrees(ctx, epic, session) {
            eprintln!("icm-agent: worktrees of {epic}/{session} not removed: {e}");
        }
        emit(ctx, epic, session);
        Ok(())
    }

    /// Starts a run. When the session is busy, the text is queued and runs
    /// when the current run ends. A pending approval card is denied.
    pub fn send_message(&self, ctx: &Ctx, epic: &str, session: &str, text: &str) -> Result<Session> {
        self.inner.send(ctx, epic, session, text, &RunOpts::default())
    }

    /// Like `send_message`, with the model, the permission mode and the
    /// tools that the user allowed for this run. A raw allow rule from an old
    /// card (a whole script) becomes short prefix rules first.
    pub fn send_with(&self, ctx: &Ctx, epic: &str, session: &str, text: &str, opts: &RunOpts) -> Result<Session> {
        let opts = RunOpts {
            allow: rules::normalize(&opts.allow),
            ..opts.clone()
        };
        opts.check().map_err(Error::Invalid)?;
        self.inner.send(ctx, epic, session, text, &opts)
    }

    /// Stops the run, drops the queue, adds "Stopped. Nothing was pushed."
    pub fn stop_session(&self, ctx: &Ctx, epic: &str, session: &str) -> Result<Session> {
        let dir = ctx.epic_dir(epic)?;
        let handle = self
            .inner
            .runs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key(epic, session));
        if let Some(h) = &handle {
            kill(h);
        }
        let out = store::update(&dir, |list| {
            let i = idx(list, session)?;
            let x = &mut list[i];
            let active = handle.is_some() || matches!(x.state, SessionState::Busy | SessionState::Needs);
            let had_ask = deny_open_ask(x);
            if active || had_ask {
                x.msgs.push(Message::Assistant {
                    t: "Stopped. Nothing was pushed.".into(),
                    steps: vec![],
                    files: vec![],
                    time: String::new(),
                    cards: vec![],
                });
            }
            x.state = SessionState::Idle;
            x.run = None;
            x.queue = None;
            Ok(x.clone())
        })?;
        emit(ctx, epic, session);
        Ok(out)
    }

    pub fn set_session_mode(&self, ctx: &Ctx, epic: &str, session: &str, mode: SessionMode) -> Result<Session> {
        self.change(ctx, epic, session, |x| x.mode = mode)
    }

    /// Answers the open approval card. `approve` runs
    /// `icm_gitops::push_session` and fills the PR numbers. The push adds the
    /// `pr` timeline event.
    pub fn answer_ask(&self, ctx: &Ctx, epic: &str, session: &str, approve: bool) -> Result<Session> {
        let dir = ctx.epic_dir(epic)?;
        let open = |list: &[Session]| -> Result<usize> {
            let i = idx(list, session)?;
            if list[i]
                .msgs
                .iter()
                .any(|m| matches!(m, Message::Ask { done: None, .. }))
            {
                Ok(i)
            } else {
                Err(Error::Invalid(format!("no open approval in {session}")))
            }
        };
        let k = key(epic, session);
        {
            let _g = store::lock();
            open(&store::load(&dir)?)?;
            let mut p = self.inner.pushing.lock().unwrap_or_else(|p| p.into_inner());
            if !p.insert(k.clone()) {
                return Err(Error::Invalid(format!("a push is already running in {session}")));
            }
        }
        let _push = PushGuard(&self.inner, k);
        let results = if approve {
            self.inner.git.push_session(ctx, epic, session)?
        } else {
            vec![]
        };
        let out = store::update(&dir, |list| {
            let i = open(list)?;
            let x = &mut list[i];
            if let Some(Message::Ask { prs, done, .. }) = x
                .msgs
                .iter_mut()
                .rev()
                .find(|m| matches!(m, Message::Ask { done: None, .. }))
            {
                for r in &results {
                    if let (Some(n), Some(p)) = (r.n, prs.iter_mut().find(|p| p.0 == r.repo)) {
                        p.1 = Some(n);
                    }
                }
                *done = Some(if approve { AskAnswer::Ok } else { AskAnswer::No });
            }
            x.state = SessionState::Done;
            Ok(x.clone())
        })?;
        ctx.emit(AppEvent::WorkspaceChanged {
            epic: Some(epic.into()),
        });
        emit(ctx, epic, session);
        Ok(out)
    }

    fn change(&self, ctx: &Ctx, epic: &str, session: &str, f: impl FnOnce(&mut Session)) -> Result<Session> {
        let dir = ctx.epic_dir(epic)?;
        let out = store::update(&dir, |list| {
            let i = idx(list, session)?;
            f(&mut list[i]);
            Ok(list[i].clone())
        })?;
        emit(ctx, epic, session);
        Ok(out)
    }
}

impl Inner {
    fn running(&self, epic: &str, session: &str) -> bool {
        self.runs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains_key(&key(epic, session))
    }

    /// A session that says busy but has no process (the app was closed in
    /// the middle of a run) becomes idle. The caller holds the store lock.
    fn reconcile(&self, epic: &str, list: &mut [Session]) -> bool {
        let mut changed = false;
        for x in list.iter_mut().filter(|x| x.state == SessionState::Busy) {
            if !self.running(epic, &x.id) {
                x.state = SessionState::Idle;
                x.run = None;
                x.queue = None;
                changed = true;
            }
        }
        changed
    }

    fn send(self: &Arc<Self>, ctx: &Ctx, epic: &str, session: &str, text: &str, opts: &RunOpts) -> Result<Session> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Error::Invalid("message".into()));
        }
        let dir = ctx.epic_dir(epic)?;
        let queue = |list: &mut Vec<Session>, i: usize| -> Result<Option<Session>> {
            if list[i].state == SessionState::Busy && self.running(epic, session) {
                list[i].queue = Some(text.to_string());
                return Ok(Some(list[i].clone()));
            }
            Ok(None)
        };
        // 1. A busy session only queues the text.
        {
            let _g = store::lock();
            let mut list = store::load(&dir)?;
            let i = idx(&list, session)?;
            if let Some(x) = queue(&mut list, i)? {
                store::save(&dir, &list)?;
                emit(ctx, epic, session);
                return Ok(x);
            }
        }
        // 2. Worktrees can be slow (git), so no lock here. A stub or a failure
        // means the run goes on without them.
        let dirs: Vec<PathBuf> = self.git.ensure_worktrees(ctx, epic, session).unwrap_or_default();
        // 3. Start the process, then save.
        let _g = store::lock();
        let mut list = store::load(&dir)?;
        let i = idx(&list, session)?;
        if let Some(x) = queue(&mut list, i)? {
            store::save(&dir, &list)?;
            emit(ctx, epic, session);
            return Ok(x);
        }
        let first = list[i].claude_id.is_none();
        let cid = list[i]
            .claude_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let flag = if first { IdFlag::New(&cid) } else { IdFlag::Resume(&cid) };
        let handle = Arc::new(RunHandle {
            child: Mutex::new(None),
            stopped: AtomicBool::new(false),
        });
        let io = start(
            &ctx.config.claude_bin,
            &dir,
            &calm_args(text, flag, &dirs, opts),
            &handle,
        )?;
        let x = &mut list[i];
        deny_open_ask(x);
        x.msgs.push(Message::User { t: text.to_string() });
        if x.name == NEW_NAME {
            x.name = auto_name(text);
        }
        x.state = SessionState::Busy;
        x.run = Some(RunInfo::default());
        x.queue = None;
        x.claude_id = Some(cid.clone());
        let out = x.clone();
        if let Err(e) = store::save(&dir, &list) {
            kill(&handle);
            return Err(e);
        }
        self.runs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key(epic, session), handle.clone());
        let job = Job {
            inner: self.clone(),
            ctx: ctx.clone(),
            epic: epic.into(),
            session: session.into(),
            dir: dir.clone(),
            text: text.into(),
            cid,
            first,
            dirs,
            handle,
            opts: opts.clone(),
        };
        std::thread::spawn(move || job.run(io));
        emit(ctx, epic, session);
        Ok(out)
    }
}

/// The shortest time between two saves of streamed text.
const TEXT_EVERY: Duration = Duration::from_millis(80);

/// One run, on its own thread.
struct Job {
    inner: Arc<Inner>,
    ctx: Ctx,
    epic: String,
    session: String,
    dir: PathBuf,
    text: String,
    cid: String,
    first: bool,
    dirs: Vec<PathBuf>,
    handle: Arc<RunHandle>,
    opts: RunOpts,
}

impl Job {
    fn bases(&self) -> PathBases {
        let mut v = vec![self.dir.clone()];
        for d in &self.dirs {
            if let Some(p) = d.parent() {
                if !v.iter().any(|x| x == p) {
                    v.push(p.to_path_buf());
                }
            }
        }
        PathBases(v)
    }

    /// Saves the live steps. False when the run was stopped.
    fn live(&self, acc: &RunAcc) -> bool {
        let _g = store::lock();
        if self.handle.stopped.load(Ordering::SeqCst) {
            return false;
        }
        let Ok(mut list) = store::load(&self.dir) else {
            return true;
        };
        let Ok(i) = idx(&list, &self.session) else { return true };
        list[i].run = Some(RunInfo {
            steps: acc.steps.clone(),
            n: None,
            text: acc.live.clone(),
            think: acc.thinking(),
            cards: acc.live_cards(),
        });
        if store::save(&self.dir, &list).is_ok() {
            emit(&self.ctx, &self.epic, &self.session);
        }
        true
    }

    /// Reads the stream until the process ends.
    fn pump(&self, io: Io, bases: &PathBases, acc: &mut RunAcc) -> (bool, String) {
        let err = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = io.stderr.take(64 * 1024).read_to_string(&mut s);
            s
        });
        let mut rd = BufReader::new(io.stdout);
        let mut buf = Vec::new();
        // Text pieces come fast: save them at most every TEXT_EVERY, and at
        // the end of each text block.
        let mut saved = Instant::now() - TEXT_EVERY;
        let t0 = Instant::now();
        loop {
            buf.clear();
            match rd.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&buf);
            let mut steps_changed = false;
            let block_end = line.contains("\"content_block_stop\"");
            acc.clock = t0.elapsed().as_millis() as u64;
            for ev in parse_line(&line, bases) {
                steps_changed |= acc.apply(&ev);
            }
            let text_due = acc.take_text_change() || (block_end && !acc.live.is_empty());
            let now = steps_changed || (text_due && (block_end || saved.elapsed() >= TEXT_EVERY));
            if text_due && !now {
                acc.mark_text_changed();
            }
            if now {
                saved = Instant::now();
                if !self.live(acc) {
                    return (false, String::new());
                }
            }
        }
        let ok = loop {
            let mut g = self.handle.child.lock().unwrap_or_else(|p| p.into_inner());
            match g.as_mut() {
                None => break false,
                Some(c) => match c.try_wait() {
                    Ok(Some(st)) => break st.success(),
                    Ok(None) => {}
                    Err(_) => break false,
                },
            }
            drop(g);
            std::thread::sleep(Duration::from_millis(15));
        };
        (ok, err.join().unwrap_or_default())
    }

    fn run(self, io: Io) {
        let t0 = Instant::now();
        let bases = self.bases();
        let mut acc = RunAcc::default();
        let (mut ok, mut stderr) = self.pump(io, &bases, &mut acc);
        if self.handle.stopped.load(Ordering::SeqCst) {
            return;
        }
        // A resume of a conversation that the CLI does not know (a terminal
        // that never got a message): start it with --session-id instead.
        let unknown = |acc: &RunAcc, err: &str| {
            acc.steps.is_empty()
                && (acc.summary().contains("No conversation found") || err.contains("No conversation found"))
        };
        if !self.first && !ok && unknown(&acc, &stderr) {
            let args = calm_args(&self.text, IdFlag::New(&self.cid), &self.dirs, &self.opts);
            match start(&self.ctx.config.claude_bin, &self.dir, &args, &self.handle) {
                Ok(io) => {
                    acc = RunAcc::default();
                    (ok, stderr) = self.pump(io, &bases, &mut acc);
                    if self.handle.stopped.load(Ordering::SeqCst) {
                        return;
                    }
                }
                Err(e) => stderr = e.to_string(),
            }
        }
        let success = match &acc.result {
            Some(r) => !r.is_error,
            None => ok,
        };
        let no_result = acc.result.is_none();
        let ms = acc
            .result
            .as_ref()
            .and_then(|r| r.duration_ms)
            .unwrap_or(t0.elapsed().as_millis() as u64);
        let (text, time) = if success || !no_result {
            (acc.summary(), fmt_duration(ms))
        } else {
            let why = tail(&stderr, 300);
            (
                format!(
                    "Claude failed: {}",
                    if why.is_empty() {
                        "the process ended with an error"
                    } else {
                        &why
                    }
                ),
                String::new(),
            )
        };
        // Git can be slow: ask before the lock.
        let pending = if success {
            self.inner
                .git
                .pending_push(&self.ctx, &self.epic, &self.session)
                .unwrap_or_default()
        } else {
            vec![]
        };
        let queued;
        {
            let _g = store::lock();
            if self.handle.stopped.load(Ordering::SeqCst) {
                return;
            }
            let Ok(mut list) = store::load(&self.dir) else { return };
            let Ok(i) = idx(&list, &self.session) else {
                self.forget();
                return;
            };
            let x = &mut list[i];
            let cards = acc.cards();
            if let Some(c) = acc.ctx_use() {
                x.ctx = Some(c);
            }
            x.msgs.push(Message::Assistant {
                t: text,
                steps: acc.steps,
                files: acc.files,
                time,
                cards,
            });
            queued = x.queue.take();
            x.run = None;
            x.state = SessionState::Idle;
            if success {
                x.state = SessionState::Done;
                if queued.is_none() && !pending.is_empty() {
                    let n = pending.len();
                    let base = &self.ctx.config.pr_base;
                    x.msgs.push(Message::Ask {
                        t: if n == 1 {
                            format!("Push 1 branch and open a PR to {base}?")
                        } else {
                            format!("Push {n} branches and open PRs to {base}?")
                        },
                        prs: pending,
                        done: None,
                    });
                    x.state = SessionState::Needs;
                }
            } else {
                if no_result && self.first {
                    x.claude_id = None;
                }
                if no_result && !self.first && x.msgs.len() <= 2 {
                    // Nothing was ever answered: the id is not usable.
                    x.claude_id = None;
                }
            }
            if store::save(&self.dir, &list).is_err() {
                self.forget();
                return;
            }
            self.forget();
        }
        if success {
            self.ctx.emit(AppEvent::WorkspaceChanged {
                epic: Some(self.epic.clone()),
            });
        }
        emit(&self.ctx, &self.epic, &self.session);
        if let Some(q) = queued.filter(|_| success) {
            if let Err(e) = self
                .inner
                .send(&self.ctx, &self.epic, &self.session, &q, &RunOpts::default())
            {
                eprintln!(
                    "icm-agent: queued message of {}/{} not sent: {e}",
                    self.epic, self.session
                );
            }
        }
    }

    /// Removes this run from the running table (only when it is still ours).
    fn forget(&self) {
        let mut g = self.inner.runs.lock().unwrap_or_else(|p| p.into_inner());
        let k = key(&self.epic, &self.session);
        if g.get(&k).is_some_and(|h| Arc::ptr_eq(h, &self.handle)) {
            g.remove(&k);
        }
    }
}
