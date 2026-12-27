//! The workspace file watcher. It watches the workspace root and sends
//! `workspace://changed {epic}` when a file changes, from the app, from
//! Claude or from a terminal. Changes are debounced.
use icm_core::{AppEvent, Error, EventSink, Result};
use notify::{EventKind, RecursiveMode, Watcher as _};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The quiet time before the watcher sends the collected changes.
pub const DEBOUNCE: Duration = Duration::from_millis(250);
/// The longest time a stream of changes can hold events back.
const MAX_WAIT: Duration = Duration::from_secs(1);

/// Watches until dropped. Dropping it stops the notify watcher; that closes
/// the channel and ends the debounce thread.
pub struct Watcher {
    _inner: notify::RecommendedWatcher,
}

fn is_temp(name: &str) -> bool {
    name.starts_with('.') && name.contains(".tmp-")
}

/// What a changed path means. `None`: ignore it. `Some(None)`: a change
/// outside one epic. `Some(Some(id))`: a change in epic `id`.
pub fn epic_of(root: &Path, path: &Path) -> Option<Option<String>> {
    let rel = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parts.iter().any(|p| p == ".git") || parts.last().is_some_and(|n| is_temp(n)) {
        return None;
    }
    match parts.as_slice() {
        [e, id, rest @ ..] if e == "epics" => {
            if !icm_core::valid_id(id) {
                return None;
            }
            if rest.first().is_some_and(|p| p == ".icm") {
                return None;
            }
            Some(Some(id.clone()))
        }
        _ => Some(None),
    }
}

/// Starts a recursive watch on `root`. The root and `root/epics` are made
/// when missing, so a new user gets a working, empty workspace.
pub fn start(root: &Path, sink: EventSink, debounce: Duration) -> Result<Watcher> {
    std::fs::create_dir_all(root.join("epics"))?;
    let root: PathBuf = root.canonicalize()?;
    let (tx, rx) = channel::<PathBuf>();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        for p in ev.paths {
            let _ = tx.send(p);
        }
    })
    .map_err(|e| Error::Process(format!("watch: {e}")))?;
    w.watch(&root, RecursiveMode::Recursive)
        .map_err(|e| Error::Process(format!("watch {}: {e}", root.display())))?;
    std::thread::Builder::new()
        .name("icm-watch".into())
        .spawn(move || debounce_loop(&root, rx, sink, debounce))?;
    Ok(Watcher { _inner: w })
}

/// Collects changed epics until `debounce` passes with no change (or
/// `MAX_WAIT` since the first one), then sends one event per epic.
fn debounce_loop(root: &Path, rx: std::sync::mpsc::Receiver<PathBuf>, sink: EventSink, debounce: Duration) {
    while let Ok(first) = rx.recv() {
        let mut set: BTreeSet<Option<String>> = BTreeSet::new();
        set.extend(epic_of(root, &first));
        let t0 = Instant::now();
        let mut open = true;
        while t0.elapsed() < MAX_WAIT {
            match rx.recv_timeout(debounce) {
                Ok(p) => set.extend(epic_of(root, &p)),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    open = false;
                    break;
                }
            }
        }
        if !open {
            return;
        }
        for epic in set {
            sink(AppEvent::WorkspaceChanged { epic });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use icm_core::AppEvent;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;

    const R: &str = "/w/ICM";
    fn of(p: &str) -> Option<Option<String>> {
        epic_of(Path::new(R), &PathBuf::from(p))
    }
    fn epic(id: &str) -> Option<Option<String>> {
        Some(Some(id.into()))
    }

    #[test]
    fn paths_inside_an_epic_name_the_epic() {
        assert_eq!(of("/w/ICM/epics/api-gateway/history.jsonl"), epic("api-gateway"));
        assert_eq!(of("/w/ICM/epics/api-gateway/deliverables/a.pdf"), epic("api-gateway"));
        assert_eq!(of("/w/ICM/epics/api-gateway"), epic("api-gateway"));
    }

    #[test]
    fn paths_outside_an_epic_are_none() {
        assert_eq!(of("/w/ICM/README.md"), Some(None));
        assert_eq!(of("/w/ICM/epics"), Some(None));
        assert_eq!(of("/w/ICM"), Some(None));
    }

    #[test]
    fn noise_is_ignored() {
        assert_eq!(of("/w/ICM/.git/index"), None, "sync commits");
        assert_eq!(of("/w/ICM/epics/x/.git/HEAD"), None);
        assert_eq!(of("/w/ICM/epics/x/.notes.md.tmp-12-3"), None, "atomic temp files");
        assert_eq!(of("/w/ICM/epics/.new-x-77/epic.yaml"), None, "an epic being made");
        assert_eq!(
            of("/w/ICM/epics/x/.icm/sessions.json"),
            None,
            "agent://update covers sessions"
        );
        assert_eq!(of("/elsewhere/file"), None);
    }

    fn collector() -> (EventSink, Arc<Mutex<Vec<Option<String>>>>) {
        let got: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
        let g = got.clone();
        let sink: EventSink = Arc::new(move |e| {
            if let AppEvent::WorkspaceChanged { epic } = e {
                g.lock().unwrap().push(epic)
            }
        });
        (sink, got)
    }

    fn wait_for(got: &Arc<Mutex<Vec<Option<String>>>>, f: impl Fn(&[Option<String>]) -> bool) -> bool {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(5) {
            if f(&got.lock().unwrap()) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn start_makes_the_root_and_reports_changes_by_epic() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("ICM");
        let (sink, got) = collector();
        let w = start(&root, sink, Duration::from_millis(50)).unwrap();
        assert!(root.join("epics").is_dir(), "the root and epics/ are made");
        std::fs::create_dir_all(root.join("epics/kyc")).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(root.join("epics/kyc/notes.md"), "- a\n").unwrap();
        assert!(
            wait_for(&got, |v| v.contains(&Some("kyc".into()))),
            "got {:?}",
            got.lock().unwrap()
        );
        std::fs::write(root.join("top.txt"), "x").unwrap();
        assert!(wait_for(&got, |v| v.contains(&None)));
        drop(w);
    }

    #[test]
    fn a_burst_of_writes_sends_one_event_per_epic() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("ICM");
        std::fs::create_dir_all(root.join("epics/a")).unwrap();
        std::fs::create_dir_all(root.join("epics/b")).unwrap();
        let (sink, got) = collector();
        let _w = start(&root, sink, Duration::from_millis(200)).unwrap();
        for i in 0..20 {
            std::fs::write(root.join("epics/a/history.jsonl"), format!("{i}\n")).unwrap();
        }
        std::fs::write(root.join("epics/b/notes.md"), "- b\n").unwrap();
        assert!(wait_for(&got, |v| v.len() >= 2));
        std::thread::sleep(Duration::from_millis(400));
        let mut v = got.lock().unwrap().clone();
        v.sort();
        assert_eq!(v, vec![Some("a".to_string()), Some("b".to_string())]);
    }

    #[test]
    fn dropping_the_watcher_stops_events() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("ICM");
        let (sink, got) = collector();
        let w = start(&root, sink, Duration::from_millis(30)).unwrap();
        drop(w);
        std::thread::sleep(Duration::from_millis(50));
        std::fs::write(root.join("x.txt"), "x").unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(got.lock().unwrap().is_empty());
    }
}
