//! Calm view: sessions, runs with a fake claude script, stop, ask, queue.
use icm_agent::{AgentRuntime, GitPort};
use icm_core::*;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EDIT: &str = include_str!("fixtures/edit_run.jsonl");
const REAL: &str = include_str!("fixtures/real_ok.jsonl");

#[derive(Default)]
struct FakeGit {
    dirs: Mutex<Vec<PathBuf>>,
    pending: Mutex<Vec<AskPr>>,
    wt_err: Mutex<bool>,
    push_err: Mutex<bool>,
    push_delay_ms: Mutex<u64>,
    calls: Mutex<Vec<String>>,
}
impl GitPort for FakeGit {
    fn ensure_worktrees(&self, _: &Ctx, e: &str, s: &str) -> Result<Vec<PathBuf>> {
        self.calls.lock().unwrap().push(format!("ensure {e}/{s}"));
        if *self.wt_err.lock().unwrap() {
            return Err(Error::NotImplemented("ensure_worktrees"));
        }
        Ok(self.dirs.lock().unwrap().clone())
    }
    fn remove_worktrees(&self, _: &Ctx, e: &str, s: &str) -> Result<()> {
        self.calls.lock().unwrap().push(format!("remove {e}/{s}"));
        Ok(())
    }
    fn pending_push(&self, _: &Ctx, _: &str, _: &str) -> Result<Vec<AskPr>> {
        Ok(self.pending.lock().unwrap().clone())
    }
    fn push_session(&self, _: &Ctx, e: &str, s: &str) -> Result<Vec<PushResult>> {
        self.calls.lock().unwrap().push(format!("push {e}/{s}"));
        let ms = *self.push_delay_ms.lock().unwrap();
        std::thread::sleep(Duration::from_millis(ms));
        if *self.push_err.lock().unwrap() {
            return Err(Error::Process("gh failed".into()));
        }
        Ok(vec![PushResult {
            repo: "kyc-service".into(),
            branch: "b".into(),
            s: PrState::Open,
            n: Some(143),
            url: None,
        }])
    }
}

struct Env {
    _d: tempfile::TempDir,
    root: PathBuf,
    bin: PathBuf,
    ctx: Ctx,
    rt: AgentRuntime,
    git: Arc<FakeGit>,
    events: Arc<Mutex<Vec<AppEvent>>>,
}

impl Env {
    fn new(script_lines: &str) -> Env {
        Self::with(script_lines, "", 0)
    }
    /// `sleep` seconds before the output, `code` is the exit code.
    fn with(script_lines: &str, sleep: &str, code: i32) -> Env {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("root");
        let home = d.path().join("home");
        std::fs::create_dir_all(root.join("epics/kyc/.icm")).unwrap();
        let bin = d.path().join("fake-claude");
        let mut cfg = Config::defaults(home, root.clone());
        cfg.claude_bin = bin.to_string_lossy().into();
        let events: Arc<Mutex<Vec<AppEvent>>> = Arc::default();
        let ev = events.clone();
        let ctx = Ctx::new(cfg, Arc::new(move |e| ev.lock().unwrap().push(e)));
        let git = Arc::new(FakeGit::default());
        let rt = AgentRuntime::new(git.clone());
        let env = Env {
            _d: d,
            root,
            bin,
            ctx,
            rt,
            git,
            events,
        };
        env.script(script_lines, sleep, code);
        env
    }
    fn script(&self, lines: &str, sleep: &str, code: i32) {
        let dir = self.bin.parent().unwrap().display().to_string();
        let lines = &lines.replace("/w/epics/kyc", &self.epic_dir().display().to_string());
        let body = format!(
            "#!/bin/sh\nD='{dir}'\nN=$(ls \"$D\"/args.* 2>/dev/null | wc -l)\n{{ pwd; for a in \"$@\"; do printf '%s\\n' \"$a\"; done; }} > \"$D/args.$N\"\n{sleep}\ncat <<'EOF_FAKE'\n{lines}\nEOF_FAKE\nexit {code}\n"
        );
        std::fs::write(&self.bin, body).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&self.bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn epic_dir(&self) -> PathBuf {
        self.root.join("epics/kyc")
    }
    /// The args of the n-th run, with the cwd as the first line.
    fn args(&self, n: usize) -> Vec<String> {
        let p = self.bin.parent().unwrap().join(format!("args.{n}"));
        wait(|| p.exists());
        std::fs::read_to_string(p).unwrap().lines().map(String::from).collect()
    }
    fn sessions(&self) -> Vec<Session> {
        self.rt.list_sessions(&self.ctx, "kyc").unwrap()
    }
    fn get(&self, id: &str) -> Session {
        self.sessions().into_iter().find(|s| s.id == id).unwrap()
    }
    fn wait_state(&self, id: &str, st: SessionState) -> Session {
        let t = Instant::now();
        loop {
            let s = self.get(id);
            if s.state == st {
                return s;
            }
            assert!(
                t.elapsed() < Duration::from_secs(10),
                "state is {:?}, wanted {st:?}",
                s.state
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn updates(&self) -> usize {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, AppEvent::AgentUpdate { .. }))
            .count()
    }
}

fn wait(f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(10), "timeout");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn flag<'a>(a: &'a [String], f: &str) -> &'a str {
    &a[a.iter()
        .position(|x| x == f)
        .unwrap_or_else(|| panic!("{f} missing: {a:?}"))
        + 1]
}

fn pid_alive(pid: &str) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

/* ---------- sessions CRUD ---------- */

#[test]
fn create_list_rename_and_persist() {
    let e = Env::new("");
    assert!(e.sessions().is_empty());
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    assert_eq!(
        (s.name.as_str(), s.state, s.mode),
        ("New session", SessionState::Idle, SessionMode::Calm)
    );
    assert!(s.msgs.is_empty() && s.claude_id.is_none());
    assert!(e.epic_dir().join(".icm/sessions.json").exists());
    let r = e.rt.rename_session(&e.ctx, "kyc", &s.id, "  PAN   check ").unwrap();
    assert_eq!(r.name, "PAN check");
    // a new runtime reads the same file
    let rt2 = AgentRuntime::new(e.git.clone());
    assert_eq!(rt2.list_sessions(&e.ctx, "kyc").unwrap()[0].name, "PAN check");
    assert_eq!(
        e.rt.counts(&e.ctx, "kyc").unwrap(),
        SessionCounts {
            total: 1,
            needs: 0,
            busy: 0
        }
    );
    assert!(matches!(e.updates(), n if n >= 2));
}

#[test]
fn rename_and_unknown_ids_fail_cleanly() {
    let e = Env::new("");
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    assert!(matches!(
        e.rt.rename_session(&e.ctx, "kyc", &s.id, "  "),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        e.rt.rename_session(&e.ctx, "kyc", "nope", "x"),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(e.rt.list_sessions(&e.ctx, "../x"), Err(Error::Invalid(_))));
    assert!(matches!(
        e.rt.send_message(&e.ctx, "kyc", &s.id, "   "),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        e.rt.send_message(&e.ctx, "kyc", "nope", "hi"),
        Err(Error::NotFound(_))
    ));
    let long = "x".repeat(300);
    assert_eq!(
        e.rt.rename_session(&e.ctx, "kyc", &s.id, &long)
            .unwrap()
            .name
            .chars()
            .count(),
        80
    );
}

#[test]
fn counts_without_a_sessions_file_is_zero() {
    let e = Env::new("");
    assert_eq!(e.rt.counts(&e.ctx, "kyc").unwrap(), SessionCounts::default());
    assert_eq!(e.rt.counts(&e.ctx, "missing").unwrap(), SessionCounts::default());
}

#[test]
fn set_mode_persists_and_rejects_nothing_else() {
    let e = Env::new("");
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let t = e.rt.set_session_mode(&e.ctx, "kyc", &s.id, SessionMode::Term).unwrap();
    assert_eq!(t.mode, SessionMode::Term);
    assert_eq!(e.get(&s.id).mode, SessionMode::Term);
}

/* ---------- runs ---------- */

#[test]
fn a_run_builds_the_thread_from_the_stream() {
    let e = Env::new(EDIT);
    *e.git.dirs.lock().unwrap() = vec![PathBuf::from("/h/worktrees/kyc/s1/kyc-service")];
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let r =
        e.rt.send_message(&e.ctx, "kyc", &s.id, "fix the pan check please now")
            .unwrap();
    assert_eq!(r.state, SessionState::Busy);
    assert_eq!(r.name, "fix the pan");
    let d = e.wait_state(&s.id, SessionState::Done);
    assert!(d.run.is_none() && d.queue.is_none());
    assert_eq!(d.msgs.len(), 2);
    assert_eq!(
        d.msgs[0],
        Message::User {
            t: "fix the pan check please now".into()
        }
    );
    match &d.msgs[1] {
        Message::Assistant { t, steps, files, time } => {
            assert_eq!(t, "Fixed the PAN check. Tests pass.");
            assert_eq!(steps.len(), 5);
            assert_eq!(files[0], ("kyc-service/src/pan.rs".into(), 4, 2));
            assert_eq!(time, "1m 48s");
        }
        m => panic!("{m:?}"),
    }
    assert_eq!(d.claude_id.as_deref().map(str::len), Some(36));
    assert!(e.updates() >= 3);
}

#[test]
fn the_command_line_and_cwd() {
    let e = Env::new(REAL);
    *e.git.dirs.lock().unwrap() = vec![PathBuf::from("/wt/a"), PathBuf::from("/wt/b")];
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    let d = e.wait_state(&s.id, SessionState::Done);
    let a = e.args(0);
    assert_eq!(a[0], e.epic_dir().canonicalize().unwrap().to_string_lossy());
    let a = &a[1..];
    assert_eq!(&a[..2], ["-p", "hello"]);
    assert_eq!(flag(a, "--output-format"), "stream-json");
    assert!(a.contains(&"--verbose".to_string()));
    assert_eq!(flag(a, "--session-id"), d.claude_id.as_deref().unwrap());
    assert_eq!(flag(a, "--permission-mode"), "acceptEdits");
    assert!(a.contains(&"Bash(git push:*)".to_string()) && a.contains(&"Bash(gh pr create:*)".to_string()));
    assert_eq!(a.iter().filter(|x| *x == "--add-dir").count(), 2);
    assert!(a.contains(&"/wt/a".to_string()) && a.contains(&"/wt/b".to_string()));
    assert_eq!(e.git.calls.lock().unwrap()[0], format!("ensure kyc/{}", s.id));
}

#[test]
fn the_second_turn_resumes() {
    let e = Env::new(REAL);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "one").unwrap();
    let d = e.wait_state(&s.id, SessionState::Done);
    e.rt.send_message(&e.ctx, "kyc", &s.id, "two").unwrap();
    wait(|| e.get(&s.id).msgs.len() == 4);
    e.wait_state(&s.id, SessionState::Done);
    let a = e.args(1);
    assert_eq!(flag(&a, "--resume"), d.claude_id.as_deref().unwrap());
    assert!(!a.contains(&"--session-id".to_string()));
    assert_eq!(e.get(&s.id).name, "one", "only the first message names the session");
}

#[test]
fn a_run_without_worktrees_still_runs() {
    let e = Env::new(REAL);
    *e.git.wt_err.lock().unwrap() = true;
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    e.wait_state(&s.id, SessionState::Done);
    assert!(!e.args(0).contains(&"--add-dir".to_string()));
}

#[test]
fn the_live_step_shows_while_busy() {
    let e = Env::with(EDIT, "", 0);
    // a slow script: print the lines one by one
    let edit = EDIT.replace("/w/epics/kyc", &e.epic_dir().display().to_string());
    let slow: String = edit.lines().map(|l| format!("echo '{l}'\nsleep 0.15\n")).collect();
    let body = std::fs::read_to_string(&e.bin).unwrap();
    let head = body.split("cat <<'EOF_FAKE'").next().unwrap().to_string();
    std::fs::write(&e.bin, format!("{head}{slow}")).unwrap();
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    wait(|| e.get(&s.id).run.map(|r| r.steps.len() >= 2).unwrap_or(false));
    let live = e.get(&s.id);
    assert_eq!(live.state, SessionState::Busy);
    assert_eq!(live.run.unwrap().steps[0].1, "Read AGENTS.md");
    e.wait_state(&s.id, SessionState::Done);
}

#[test]
fn a_run_adds_a_timeline_event() {
    let e = Env::new(REAL);
    std::fs::write(e.epic_dir().join("history.jsonl"), "").unwrap();
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    e.wait_state(&s.id, SessionState::Done);
    let h = std::fs::read_to_string(e.epic_dir().join("history.jsonl")).unwrap();
    assert!(
        h.contains("\"k\":\"ses\"") && h.contains("\"s\":\"Agent session\"") && h.contains("\"t\":\"hello\""),
        "{h}"
    );
    assert!(e
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|x| matches!(x, AppEvent::WorkspaceChanged { epic: Some(id) } if id == "kyc")));
}

/* ---------- failures ---------- */

#[test]
fn a_failing_cli_gives_an_error_message_and_idle() {
    let e = Env::with("", "echo 'boom: not logged in' >&2", 1);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    let d = e.wait_state(&s.id, SessionState::Idle);
    match d.msgs.last().unwrap() {
        Message::Assistant { t, .. } => assert!(t.starts_with("Claude failed") && t.contains("not logged in"), "{t}"),
        m => panic!("{m:?}"),
    }
    assert!(d.claude_id.is_none(), "a failed first turn does not keep the id");
}

#[test]
fn a_missing_binary_is_an_error_and_changes_nothing() {
    let e = Env::new("");
    std::fs::remove_file(&e.bin).unwrap();
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let r = e.rt.send_message(&e.ctx, "kyc", &s.id, "hello");
    assert!(matches!(r, Err(Error::Process(_))), "{r:?}");
    let d = e.get(&s.id);
    assert!(d.msgs.is_empty() && d.state == SessionState::Idle);
}

#[test]
fn resume_of_an_unknown_conversation_retries_with_session_id() {
    let e = Env::new(REAL);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    // Force an id that the CLI does not know.
    store_set_id(&e, &s.id, "11111111-1111-1111-1111-111111111111");
    let bad = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"No conversation found with session ID: 1","session_id":"x"}"#;
    let dir = e.bin.parent().unwrap().display().to_string();
    let body = format!(
        "#!/bin/sh\nD='{dir}'\nN=$(ls \"$D\"/args.* 2>/dev/null | wc -l)\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done > \"$D/args.$N\"\nif [ \"$N\" = 0 ]; then echo '{bad}'; exit 1; fi\ncat <<'EOF_FAKE'\n{REAL}\nEOF_FAKE\n"
    );
    std::fs::write(&e.bin, body).unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    let d = e.wait_state(&s.id, SessionState::Done);
    assert!(e.args(0).contains(&"--resume".to_string()));
    assert!(e.args(1).contains(&"--session-id".to_string()));
    assert_eq!(d.msgs.len(), 2, "no error message from the first try: {:?}", d.msgs);
}

fn store_set_id(e: &Env, id: &str, cid: &str) {
    icm_agent::store::update(&e.epic_dir(), |l| {
        l.iter_mut().find(|s| s.id == id).unwrap().claude_id = Some(cid.into());
        Ok(())
    })
    .unwrap();
}

#[test]
fn a_busy_flag_without_a_process_is_reset_on_read() {
    let e = Env::new("");
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    icm_agent::store::update(&e.epic_dir(), |l| {
        l[0].state = SessionState::Busy;
        l[0].queue = Some("q".into());
        l[0].run = Some(RunInfo::default());
        Ok(())
    })
    .unwrap();
    let r = e.rt.list_sessions(&e.ctx, "kyc").unwrap();
    assert_eq!(r[0].state, SessionState::Idle);
    assert!(r[0].run.is_none() && r[0].queue.is_none());
    assert_eq!(e.rt.counts(&e.ctx, "kyc").unwrap().busy, 0);
    let _ = s;
}

/* ---------- stop, queue, concurrency, delete ---------- */

#[test]
fn stop_kills_the_process_and_nothing_is_written_later() {
    let e = Env::with(REAL, "echo $$ > \"$(dirname \"$0\")/pid\"; exec sleep 30", 0);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    let pidf = e.bin.parent().unwrap().join("pid");
    wait(|| pidf.exists() && !std::fs::read_to_string(&pidf).unwrap().trim().is_empty());
    let pid = std::fs::read_to_string(&pidf).unwrap().trim().to_string();
    assert!(pid_alive(&pid));
    e.rt.send_message(&e.ctx, "kyc", &s.id, "queued one").unwrap();
    assert_eq!(e.get(&s.id).queue.as_deref(), Some("queued one"));
    let r = e.rt.stop_session(&e.ctx, "kyc", &s.id).unwrap();
    assert_eq!(r.state, SessionState::Idle);
    assert!(r.run.is_none() && r.queue.is_none());
    match r.msgs.last().unwrap() {
        Message::Assistant { t, steps, files, time } => {
            assert_eq!(t, "Stopped. Nothing was pushed.");
            assert!(steps.is_empty() && files.is_empty() && time.is_empty());
        }
        m => panic!("{m:?}"),
    }
    wait(|| {
        !pid_alive(&pid)
            || std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .map(|s| s.contains(") Z"))
                .unwrap_or(true)
    });
    std::thread::sleep(Duration::from_millis(300));
    let after = e.get(&s.id);
    assert_eq!(after.msgs.len(), r.msgs.len());
    assert_eq!(after.state, SessionState::Idle);
}

#[test]
fn stop_on_an_idle_session_is_harmless() {
    let e = Env::new("");
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let r = e.rt.stop_session(&e.ctx, "kyc", &s.id).unwrap();
    assert_eq!(r.state, SessionState::Idle);
}

#[test]
fn a_follow_up_sent_while_busy_runs_after_the_first() {
    let e = Env::with(REAL, "sleep 0.4", 0);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "first").unwrap();
    let q = e.rt.send_message(&e.ctx, "kyc", &s.id, "second").unwrap();
    assert_eq!(q.queue.as_deref(), Some("second"));
    assert_eq!(q.msgs.len(), 1, "the queued text is not a message yet");
    wait(|| e.get(&s.id).msgs.len() == 4);
    let d = e.wait_state(&s.id, SessionState::Done);
    assert!(d.queue.is_none());
    assert_eq!(d.msgs[2], Message::User { t: "second".into() });
    assert!(e.args(1).contains(&"--resume".to_string()));
}

#[test]
fn many_sessions_run_at_once() {
    let e = Env::with(REAL, "sleep 0.5", 0);
    let ids: Vec<String> = (0..4).map(|_| e.rt.create_session(&e.ctx, "kyc").unwrap().id).collect();
    let t = Instant::now();
    for (i, id) in ids.iter().enumerate() {
        e.rt.send_message(&e.ctx, "kyc", id, &format!("task {i}")).unwrap();
    }
    assert_eq!(e.rt.counts(&e.ctx, "kyc").unwrap().busy, 4);
    for id in &ids {
        e.wait_state(id, SessionState::Done);
    }
    assert!(
        t.elapsed() < Duration::from_millis(1900),
        "runs were not parallel: {:?}",
        t.elapsed()
    );
    let all = e.sessions();
    assert!(all.iter().all(|s| s.msgs.len() == 2));
    let mut cids: Vec<_> = all.iter().map(|s| s.claude_id.clone().unwrap()).collect();
    cids.sort();
    cids.dedup();
    assert_eq!(cids.len(), 4);
}

#[test]
fn delete_stops_removes_and_cleans_worktrees() {
    let e = Env::with(REAL, "exec sleep 30", 0);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let keep = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hello").unwrap();
    e.rt.delete_session(&e.ctx, "kyc", &s.id).unwrap();
    let left = e.sessions();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, keep.id);
    assert!(e.git.calls.lock().unwrap().contains(&format!("remove kyc/{}", s.id)));
    assert!(matches!(
        e.rt.delete_session(&e.ctx, "kyc", &s.id),
        Err(Error::NotFound(_))
    ));
}

/* ---------- approval ---------- */

fn pending(e: &Env) {
    *e.git.pending.lock().unwrap() = vec![("kyc-service".into(), None, 24, 3)];
}

#[test]
fn commits_waiting_give_an_ask_card_and_state_needs() {
    let e = Env::new(EDIT);
    pending(&e);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    let d = e.wait_state(&s.id, SessionState::Needs);
    assert_eq!(d.msgs.len(), 3);
    assert_eq!(
        d.msgs[2],
        Message::Ask {
            t: "Push 1 branch and open a PR to dev?".into(),
            prs: vec![("kyc-service".into(), None, 24, 3)],
            done: None
        }
    );
    assert_eq!(e.rt.counts(&e.ctx, "kyc").unwrap().needs, 1);
}

#[test]
fn the_ask_text_for_many_branches() {
    let e = Env::new(REAL);
    *e.git.pending.lock().unwrap() = vec![("a".into(), None, 1, 0), ("b".into(), None, 2, 1)];
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    let d = e.wait_state(&s.id, SessionState::Needs);
    match &d.msgs[2] {
        Message::Ask { t, .. } => assert_eq!(t, "Push 2 branches and open PRs to dev?"),
        m => panic!("{m:?}"),
    }
}

#[test]
fn approve_pushes_and_records_the_pr_numbers() {
    let e = Env::new(EDIT);
    pending(&e);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    let r = e.rt.answer_ask(&e.ctx, "kyc", &s.id, true).unwrap();
    assert_eq!(r.state, SessionState::Done);
    match r.msgs.last().unwrap() {
        Message::Ask { prs, done, .. } => {
            assert_eq!(*done, Some(AskAnswer::Ok));
            assert_eq!(prs[0].1, Some(143));
        }
        m => panic!("{m:?}"),
    }
    assert!(e.git.calls.lock().unwrap().contains(&format!("push kyc/{}", s.id)));
    assert!(
        matches!(e.rt.answer_ask(&e.ctx, "kyc", &s.id, true), Err(Error::Invalid(_))),
        "nothing left to answer"
    );
}

#[test]
fn deny_does_not_push() {
    let e = Env::new(EDIT);
    pending(&e);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    let r = e.rt.answer_ask(&e.ctx, "kyc", &s.id, false).unwrap();
    assert_eq!(r.state, SessionState::Done);
    assert!(matches!(
        r.msgs.last().unwrap(),
        Message::Ask {
            done: Some(AskAnswer::No),
            ..
        }
    ));
    assert!(!e.git.calls.lock().unwrap().iter().any(|c| c.starts_with("push")));
}

#[test]
fn a_failed_push_keeps_the_card_open() {
    let e = Env::new(EDIT);
    pending(&e);
    *e.git.push_err.lock().unwrap() = true;
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    let r = e.rt.answer_ask(&e.ctx, "kyc", &s.id, true);
    assert!(matches!(r, Err(Error::Process(_))));
    let d = e.get(&s.id);
    assert_eq!(d.state, SessionState::Needs);
    assert!(matches!(d.msgs.last().unwrap(), Message::Ask { done: None, .. }));
}

#[test]
fn a_new_message_denies_the_open_card() {
    let e = Env::new(EDIT);
    pending(&e);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    *e.git.pending.lock().unwrap() = vec![];
    let r = e.rt.send_message(&e.ctx, "kyc", &s.id, "wait, also add tests").unwrap();
    assert!(r.msgs.iter().any(|m| matches!(
        m,
        Message::Ask {
            done: Some(AskAnswer::No),
            ..
        }
    )));
    e.wait_state(&s.id, SessionState::Done);
}

#[test]
fn stop_does_not_leave_an_open_card() {
    let e = Env::new(EDIT);
    pending(&e);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    let r = e.rt.stop_session(&e.ctx, "kyc", &s.id).unwrap();
    assert_eq!(r.state, SessionState::Idle);
    assert!(!r.msgs.iter().any(|m| matches!(m, Message::Ask { done: None, .. })));
}

#[test]
fn a_double_approve_pushes_only_once() {
    let e = Env::new(EDIT);
    pending(&e);
    *e.git.push_delay_ms.lock().unwrap() = 300;
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    e.wait_state(&s.id, SessionState::Needs);
    let (a, b) = std::thread::scope(|sc| {
        let h1 = sc.spawn(|| e.rt.answer_ask(&e.ctx, "kyc", &s.id, true));
        std::thread::sleep(Duration::from_millis(50));
        let h2 = sc.spawn(|| e.rt.answer_ask(&e.ctx, "kyc", &s.id, true));
        (h1.join().unwrap(), h2.join().unwrap())
    });
    assert!(a.is_ok() != b.is_ok(), "exactly one approve wins: {a:?} / {b:?}");
    let pushes = e
        .git
        .calls
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.starts_with("push "))
        .count();
    assert_eq!(pushes, 1);
}

#[test]
fn a_forged_claude_id_never_reaches_the_cli() {
    let e = Env::new(EDIT);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    let f = e.epic_dir().join(".icm/sessions.json");
    let txt = std::fs::read_to_string(&f).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&txt).unwrap();
    v[0]["claudeId"] = serde_json::json!("--permission-mode=bypassPermissions");
    std::fs::write(&f, serde_json::to_string(&v).unwrap()).unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "go").unwrap();
    let a = e.args(0);
    assert!(!a.iter().any(|x| x.contains("bypassPermissions")), "{a:?}");
    assert!(a.contains(&"--session-id".to_string()), "a fresh id is made: {a:?}");
}

#[test]
fn the_reply_streams_while_the_run_is_busy() {
    let d1 = r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}}"#;
    let d2 = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello wor"}}}"#;
    let stop = r#"{"type":"stream_event","event":{"type":"content_block_stop","index":0}}"#;
    let pre = format!("printf '%s\\n' '{d1}' '{d2}' '{stop}'\nsleep 1");
    let rest = r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":1200,"result":"Hello world.","session_id":"11111111-2222-3333-4444-555555555555"}"#;
    let e = Env::with(rest, &pre, 0);
    let s = e.rt.create_session(&e.ctx, "kyc").unwrap();
    e.rt.send_message(&e.ctx, "kyc", &s.id, "hi").unwrap();
    wait(|| {
        let x = e.get(&s.id);
        x.state == SessionState::Busy && x.run.as_ref().is_some_and(|r| r.text == "Hello wor")
    });
    let done = e.wait_state(&s.id, SessionState::Done);
    assert!(done.run.is_none());
    match done.msgs.last().unwrap() {
        Message::Assistant { t, .. } => assert_eq!(t, "Hello world."),
        m => panic!("{m:?}"),
    }
}
