//! The plain files of one epic folder, shared by every domain crate.
//!
//! Each function takes the epic folder (`ctx.epic_dir(id)?`). Readers are
//! tolerant, because Claude and the user edit these files by hand: a bad
//! line in `history.jsonl` is skipped, an unknown status reads as `active`,
//! and unknown keys in `epic.yaml` are kept on write.
use crate::{EpicFiles, EpicStatus, Error, Event, FileEntry, Result, Session, SessionCounts, SessionState, Upload};
use chrono::{Duration, Local, NaiveDate};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

pub const AGENTS_MD: &str = "AGENTS.md";
pub const CLAUDE_MD: &str = "CLAUDE.md";
pub const EPIC_YAML: &str = "epic.yaml";
pub const HISTORY: &str = "history.jsonl";
pub const NOTES: &str = "notes.md";
pub const TASKS: &str = "tasks.md";
pub const MAIN_HTML: &str = "main.html";
pub const DELIVERABLES: &str = "deliverables";
pub const DELIVERABLES_YAML: &str = "deliverables.yaml";
pub const UPLOADS: &str = "uploads";
pub const SESSIONS: &str = ".icm/sessions.json";
pub const COMMANDS_DIR: &str = ".claude/commands";

/// The longest slug that `slugify` makes.
pub const SLUG_MAX: usize = 60;

/* ===================== slugs ===================== */

/// A folder name from an epic name: lowercase ASCII letters and digits,
/// joined by single `-`. Everything else (`/`, `.`, spaces) becomes a
/// separator, so the slug can never walk out of `epics/`. An empty result
/// gives `epic`.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(SLUG_MAX);
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "epic".into()
    } else {
        out.into()
    }
}

/// A slug as `slugify` makes it: `[a-z0-9]` parts joined by single `-`.
pub fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.split('-')
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

/// `base`, or `base-2`, `base-3`, ... : the first name not taken in `dir`.
pub fn unique_slug(dir: &Path, base: &str) -> String {
    if !dir.join(base).exists() {
        return base.into();
    }
    (2u32..)
        .map(|n| format!("{base}-{n}"))
        .find(|s| !dir.join(s).exists())
        .expect("a free slug")
}

/* ===================== dates ===================== */

fn parse_date(d: &str) -> Option<NaiveDate> {
    if d.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()
}

/// A real `YYYY-MM-DD` date.
pub fn valid_date(d: &str) -> bool {
    parse_date(d).is_some()
}

/// Today in local time, `YYYY-MM-DD`.
pub fn today() -> String {
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

pub fn add_days(d: &str, n: i64) -> Result<String> {
    let x = parse_date(d).ok_or_else(|| Error::Invalid(format!("bad date: {d:?}")))?;
    Ok((x + Duration::days(n)).format("%Y-%m-%d").to_string())
}

fn local_date(t: SystemTime) -> String {
    chrono::DateTime::<Local>::from(t).format("%Y-%m-%d").to_string()
}

/* ===================== atomic writes ===================== */

static TMP_N: AtomicU64 = AtomicU64::new(0);

/// Writes a file in one step: a temp file in the same folder, fsync, then a
/// rename. A reader (or the file watcher) never sees half a file. Missing
/// parent folders are made.
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let tmp = dir.join(format!(
        ".{name}.tmp-{}-{}",
        std::process::id(),
        TMP_N.fetch_add(1, Ordering::Relaxed)
    ));
    let res = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(res?)
}

/* ===================== epic.yaml ===================== */

/// One milestone in `epic.yaml`. Same fields as its `history.jsonl` line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    pub t: String,
    pub d: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub s: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plan: bool,
}

impl From<&Event> for Milestone {
    fn from(e: &Event) -> Self {
        Self {
            t: e.t.clone(),
            d: e.d.clone(),
            s: e.s.clone(),
            plan: e.plan,
        }
    }
}

/// `epic.yaml`. Keys that the app does not know are kept in `extra`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EpicYaml {
    #[serde(default)]
    pub name: String,
    #[serde(default, deserialize_with = "lenient_status")]
    pub status: EpicStatus,
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub end: String,
    #[serde(default)]
    pub repos: Vec<String>,
    #[serde(default)]
    pub milestones: Vec<Milestone>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_yaml::Value>,
}

/// `Done` or `done` is done; an unknown word is `active`.
fn lenient_status<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<EpicStatus, D::Error> {
    let v = Option::<String>::deserialize(d)?.unwrap_or_default();
    Ok(v.trim().to_ascii_lowercase().parse().unwrap_or_default())
}

pub fn read_epic_yaml(dir: &Path) -> Result<EpicYaml> {
    let p = dir.join(EPIC_YAML);
    let raw = match fs::read_to_string(&p) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Error::NotFound(p.display().to_string())),
        Err(e) => return Err(e.into()),
    };
    if raw.trim().is_empty() {
        return Ok(EpicYaml::default());
    }
    Ok(serde_yaml::from_str(&raw)?)
}

pub fn write_epic_yaml(dir: &Path, y: &EpicYaml) -> Result<()> {
    atomic_write(&dir.join(EPIC_YAML), serde_yaml::to_string(y)?.as_bytes())
}

/* ===================== history.jsonl ===================== */

/// All events, sorted by date (stable: same-day events keep file order).
/// A missing file is no events; a line that does not parse is skipped.
pub fn read_history(dir: &Path) -> Result<Vec<Event>> {
    let raw = match fs::read_to_string(dir.join(HISTORY)) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut out: Vec<Event> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    out.sort_by(|a, b| a.d.cmp(&b.d));
    Ok(out)
}

/// Appends one event as one JSON line. When the file does not end with a
/// newline (a hand edit), one is added first.
pub fn append_history(dir: &Path, ev: &Event) -> Result<()> {
    let p = dir.join(HISTORY);
    let needs_nl = match fs::read(&p) {
        Ok(b) => b.last().is_some_and(|c| *c != b'\n'),
        Err(_) => false,
    };
    let mut f = fs::OpenOptions::new().create(true).append(true).open(&p)?;
    let mut line = String::new();
    if needs_nl {
        line.push('\n');
    }
    line.push_str(&serde_json::to_string(ev)?);
    line.push('\n');
    f.write_all(line.as_bytes())?;
    Ok(())
}

/// Rewrites `history.jsonl` with these events, one per line.
pub fn write_history(dir: &Path, events: &[Event]) -> Result<()> {
    let mut s = String::new();
    for e in events {
        s.push_str(&serde_json::to_string(e)?);
        s.push('\n');
    }
    atomic_write(&dir.join(HISTORY), s.as_bytes())
}

/* ===================== tasks.md ===================== */

fn task_of(line: &str) -> Option<crate::Task> {
    let l = line.trim_start();
    let (done, rest) = match l.strip_prefix("- [ ] ") {
        Some(r) => (false, r),
        None => (true, l.strip_prefix("- [x] ").or_else(|| l.strip_prefix("- [X] "))?),
    };
    let t = rest.trim();
    (!t.is_empty()).then(|| crate::Task { t: t.to_string(), done })
}

/// The `- [ ]` and `- [x]` lines of `tasks.md`. A missing file has no tasks.
pub fn read_tasks(dir: &Path) -> Result<Vec<crate::Task>> {
    match fs::read_to_string(dir.join(TASKS)) {
        Ok(r) => Ok(r.lines().filter_map(task_of).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

/// Writes the tasks. Other lines stay; the tasks go where the first old task
/// was (or at the end). A new file gets a `# Tasks` heading.
pub fn write_tasks(dir: &Path, tasks: &[crate::Task]) -> Result<()> {
    let p = dir.join(TASKS);
    let old = match fs::read_to_string(&p) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "# Tasks\n\n".into(),
        Err(e) => return Err(e.into()),
    };
    let new_lines: Vec<String> = tasks
        .iter()
        .map(|t| {
            format!(
                "- [{}] {}",
                if t.done { 'x' } else { ' ' },
                t.t.split_whitespace().collect::<Vec<_>>().join(" ")
            )
        })
        .collect();
    let mut out: Vec<String> = vec![];
    let mut placed = false;
    for l in old.lines() {
        if task_of(l).is_some() {
            if !placed {
                out.extend(new_lines.iter().cloned());
                placed = true;
            }
        } else {
            out.push(l.to_string());
        }
    }
    if !placed {
        out.extend(new_lines);
    }
    let mut s = out.join("\n");
    s.push('\n');
    atomic_write(&p, s.as_bytes())
}

/* ===================== notes.md ===================== */

fn note_of(line: &str) -> Option<&str> {
    let t = line.strip_prefix("- ")?.trim();
    (!t.is_empty()).then_some(t)
}

/// The notes: each `- ` line of `notes.md`, trimmed. Other lines are not notes.
pub fn read_notes(dir: &Path) -> Result<Vec<String>> {
    match fs::read_to_string(dir.join(NOTES)) {
        Ok(r) => Ok(r.lines().filter_map(note_of).map(String::from).collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

/// Writes the notes. Lines that are not notes stay where they are; the notes
/// go where the first old note was (or at the end). A new file gets a
/// `# Notes` heading. A newline in a note becomes a space.
pub fn write_notes(dir: &Path, notes: &[String]) -> Result<()> {
    let p = dir.join(NOTES);
    let old = match fs::read_to_string(&p) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "# Notes\n\n".into(),
        Err(e) => return Err(e.into()),
    };
    let new_lines: Vec<String> = notes
        .iter()
        .map(|n| format!("- {}", n.split_whitespace().collect::<Vec<_>>().join(" ")))
        .collect();
    let mut out: Vec<String> = vec![];
    let mut placed = false;
    for l in old.lines() {
        if note_of(l).is_some() {
            if !placed {
                out.extend(new_lines.iter().cloned());
                placed = true;
            }
        } else {
            out.push(l.to_string());
        }
    }
    if !placed {
        out.extend(new_lines);
    }
    let mut s = out.join("\n");
    s.push('\n');
    atomic_write(&p, s.as_bytes())
}

/* ===================== deliverables and uploads ===================== */

/// `deliverables.yaml`: file name to purpose.
pub fn read_purposes(dir: &Path) -> Result<BTreeMap<String, String>> {
    match fs::read_to_string(dir.join(DELIVERABLES_YAML)) {
        Ok(r) if r.trim().is_empty() => Ok(BTreeMap::new()),
        Ok(r) => Ok(serde_yaml::from_str::<Option<BTreeMap<String, String>>>(&r)?.unwrap_or_default()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e.into()),
    }
}

pub fn write_purposes(dir: &Path, m: &BTreeMap<String, String>) -> Result<()> {
    atomic_write(&dir.join(DELIVERABLES_YAML), serde_yaml::to_string(m)?.as_bytes())
}

/// The visible regular files of a folder: name, size, mtime. Newest first.
fn files_in(dir: &Path) -> Result<Vec<(String, u64, SystemTime)>> {
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut out = vec![];
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(md) = ent.metadata() else { continue };
        if !md.is_file() {
            continue;
        }
        out.push((name, md.len(), md.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
    }
    out.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    Ok(out)
}

/// Deliverables (with purposes from `deliverables.yaml`) and uploads, newest first.
pub fn list_epic_files(dir: &Path) -> Result<EpicFiles> {
    let purposes = read_purposes(dir).unwrap_or_default();
    let files = files_in(&dir.join(DELIVERABLES))?
        .into_iter()
        .map(|(n, sz, t)| FileEntry {
            p: purposes.get(&n).cloned().unwrap_or_default(),
            n,
            sz,
            d: local_date(t),
        })
        .collect();
    let uploads = files_in(&dir.join(UPLOADS))?
        .into_iter()
        .map(|(n, sz, t)| Upload {
            n,
            sz,
            d: local_date(t),
        })
        .collect();
    Ok(EpicFiles { files, uploads })
}

/* ===================== sessions ===================== */

pub fn sessions_file(dir: &Path) -> PathBuf {
    dir.join(SESSIONS)
}

/// `.icm/sessions.json`, a JSON array of sessions. Missing or empty is none.
pub fn read_sessions(dir: &Path) -> Result<Vec<Session>> {
    match fs::read_to_string(sessions_file(dir)) {
        Ok(r) if r.trim().is_empty() => Ok(vec![]),
        Ok(r) => Ok(serde_json::from_str(&r)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.into()),
    }
}

pub fn session_counts(list: &[Session]) -> SessionCounts {
    let n = |s: SessionState| list.iter().filter(|x| x.state == s).count() as u32;
    SessionCounts {
        total: list.len() as u32,
        needs: n(SessionState::Needs),
        busy: n(SessionState::Busy),
    }
}
