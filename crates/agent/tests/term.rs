//! Terminal view: a PTY with a fake claude script.
use icm_agent::{AgentRuntime, GitPort, TermRuntime};
use icm_core::*;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct G(Vec<PathBuf>);
impl GitPort for G {
    fn ensure_worktrees(&self, _: &Ctx, _: &str, _: &str) -> Result<Vec<PathBuf>> {
        Ok(self.0.clone())
    }
    fn remove_worktrees(&self, _: &Ctx, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    fn pending_push(&self, _: &Ctx, _: &str, _: &str) -> Result<Vec<AskPr>> {
        Ok(vec![])
    }
    fn push_session(&self, _: &Ctx, _: &str, _: &str) -> Result<Vec<PushResult>> {
        Ok(vec![])
    }
}

struct Env {
    _d: tempfile::TempDir,
    epic: PathBuf,
    ctx: Ctx,
    term: TermRuntime,
    agent: AgentRuntime,
    ev: Arc<Mutex<Vec<AppEvent>>>,
    sid: String,
}

fn env(script: &str) -> Env {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("root");
    let epic = root.join("epics/kyc");
    std::fs::create_dir_all(epic.join(".icm")).unwrap();
    let bin = d.path().join("fake-claude");
    std::fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut cfg = Config::defaults(d.path().join("home"), root);
    cfg.claude_bin = bin.to_string_lossy().into();
    let ev: Arc<Mutex<Vec<AppEvent>>> = Arc::default();
    let e2 = ev.clone();
    let ctx = Ctx::new(cfg, Arc::new(move |x| e2.lock().unwrap().push(x)));
    let git: Arc<dyn GitPort> = Arc::new(G(vec![PathBuf::from("/wt/a")]));
    let agent = AgentRuntime::new(git.clone());
    let sid = agent.create_session(&ctx, "kyc").unwrap().id;
    Env {
        _d: d,
        epic,
        ctx,
        term: TermRuntime::new(git),
        agent,
        ev,
        sid,
    }
}

impl Env {
    fn out(&self, id: &str) -> String {
        let mut b = vec![];
        for e in self.ev.lock().unwrap().iter() {
            if let AppEvent::TermData { term_id, data } = e {
                if term_id == id {
                    b.extend(data);
                }
            }
        }
        String::from_utf8_lossy(&b).into_owned()
    }
    fn wait_out(&self, id: &str, needle: &str) -> String {
        let t = Instant::now();
        loop {
            let o = self.out(id);
            if o.contains(needle) {
                return o;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "no {needle:?} in {o:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn exited(&self, id: &str) -> bool {
        self.ev
            .lock()
            .unwrap()
            .iter()
            .any(|e| matches!(e, AppEvent::TermExit { term_id } if term_id == id))
    }
    fn wait_exit(&self, id: &str) {
        let t = Instant::now();
        while !self.exited(id) {
            assert!(t.elapsed() < Duration::from_secs(10), "no exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fn cid(&self) -> Option<String> {
        self.agent.list_sessions(&self.ctx, "kyc").unwrap()[0].claude_id.clone()
    }
}

const ECHO: &str = "echo \"ARGS:$*\"; echo \"CWD:$(pwd)\"; cat";

#[test]
fn a_new_session_opens_with_session_id_and_the_worktrees() {
    let e = env(ECHO);
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 100, 30).unwrap();
    assert!(!id.is_empty());
    let o = e.wait_out(&id, "CWD:");
    assert!(o.contains("--session-id "), "{o}");
    assert!(o.contains("--add-dir /wt/a"), "{o}");
    assert!(o.contains("--disallowedTools Bash(git push:*)"), "{o}");
    assert!(
        o.contains(&format!("CWD:{}", e.epic.canonicalize().unwrap().display())),
        "{o}"
    );
    assert!(!o.contains(" -p "));
    e.term.close(&id).unwrap();
}

#[test]
fn the_id_is_saved_after_the_first_input_and_the_next_open_resumes() {
    let e = env(ECHO);
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 100, 30).unwrap();
    let o = e.wait_out(&id, "CWD:");
    assert_eq!(e.cid(), None, "an unused terminal keeps no id");
    e.term.write(&id, "hello\r".as_bytes()).unwrap();
    e.wait_out(&id, "hello");
    let saved = e.cid().expect("saved after Enter");
    assert!(o.contains(&format!("--session-id {saved}")));
    e.term.close(&id).unwrap();
    let id2 = e.term.open(&e.ctx, "kyc", &e.sid, 100, 30).unwrap();
    assert_ne!(id, id2);
    let o2 = e.wait_out(&id2, "CWD:");
    assert!(o2.contains(&format!("--resume {saved}")), "{o2}");
    assert!(!o2.contains("--session-id"));
    e.term.close(&id2).unwrap();
}

#[test]
fn typed_text_comes_back_and_unicode_survives() {
    let e = env(ECHO);
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 100, 30).unwrap();
    e.term.write(&id, "héllo 日本\n".as_bytes()).unwrap();
    e.wait_out(&id, "héllo 日本");
    e.term.close(&id).unwrap();
}

#[test]
fn resize_reaches_the_process() {
    let e = env("trap 'stty size' WINCH; stty size; while true; do sleep 0.05; done");
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 100, 30).unwrap();
    e.wait_out(&id, "30 100");
    e.term.resize(&id, 50, 20).unwrap();
    e.wait_out(&id, "20 50");
    e.term.close(&id).unwrap();
}

#[test]
fn a_process_that_ends_sends_exit_and_the_id_is_gone() {
    let e = env("echo bye");
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 80, 24).unwrap();
    e.wait_exit(&id);
    assert!(e.out(&id).contains("bye"));
    assert!(matches!(e.term.write(&id, b"x"), Err(Error::NotFound(_))));
    assert!(matches!(e.term.resize(&id, 80, 24), Err(Error::NotFound(_))));
    e.term.close(&id).unwrap();
}

#[test]
fn close_kills_the_process_and_is_idempotent() {
    let e = env("echo $$ > \"$(dirname \"$0\")/pid\"; exec sleep 30");
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 80, 24).unwrap();
    let pidf = e.epic.parent().unwrap().parent().unwrap().parent().unwrap().join("pid");
    let t = Instant::now();
    while std::fs::read_to_string(&pidf)
        .map(|s| s.trim().is_empty())
        .unwrap_or(true)
    {
        assert!(t.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    let pid = std::fs::read_to_string(&pidf).unwrap().trim().to_string();
    e.term.close(&id).unwrap();
    e.wait_exit(&id);
    let t = Instant::now();
    while std::path::Path::new(&format!("/proc/{pid}")).exists() {
        assert!(t.elapsed() < Duration::from_secs(10), "process {pid} still runs");
        std::thread::sleep(Duration::from_millis(20));
    }
    e.term.close(&id).unwrap();
}

#[test]
fn bad_input_is_an_error() {
    let e = env(ECHO);
    assert!(matches!(
        e.term.open(&e.ctx, "kyc", "nope", 80, 24),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        e.term.open(&e.ctx, "../x", &e.sid, 80, 24),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(e.term.write("nope", b"x"), Err(Error::NotFound(_))));
    let mut c = e.ctx.clone();
    c.config.claude_bin = "/no/such/claude".into();
    assert!(matches!(e.term.open(&c, "kyc", &e.sid, 80, 24), Err(Error::Process(_))));
}

#[test]
fn a_zero_size_is_made_at_least_one() {
    let e = env("stty size; sleep 0.3");
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 0, 0).unwrap();
    e.wait_out(&id, "1 1");
    e.term.close(&id).unwrap();
}

#[test]
fn dropping_the_runtime_ends_the_processes() {
    let e = env("echo $$ > \"$(dirname \"$0\")/pid\"; exec sleep 30");
    let id = e.term.open(&e.ctx, "kyc", &e.sid, 80, 24).unwrap();
    let Env { term, ev, .. } = e;
    std::thread::sleep(Duration::from_millis(300));
    drop(term);
    let t = Instant::now();
    loop {
        if ev
            .lock()
            .unwrap()
            .iter()
            .any(|x| matches!(x, AppEvent::TermExit { term_id } if *term_id == id))
        {
            break;
        }
        assert!(t.elapsed() < Duration::from_secs(10), "no exit after drop");
        std::thread::sleep(Duration::from_millis(20));
    }
}
