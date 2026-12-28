//! Parser for `claude -p --output-format stream-json --verbose`.
//!
//! One JSON object per line. The parser turns the lines into [`Ev`] values
//! and [`RunAcc`] folds them into the UI message model: steps, changed
//! files and the final summary. It never fails: a line it does not know is
//! skipped.
use icm_core::{FileChange, Step};
use std::path::{Path, PathBuf};

/// What one stream line means for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ev {
    /// `system/init`: the CLI session id.
    Init { session_id: String },
    /// A tool call, as `[icon, text]`.
    Step(Step),
    /// A rough line count of an Edit or Write.
    Edit { path: String, added: u64, deleted: u64 },
    /// Text from the assistant.
    Text(String),
    /// A piece of streamed reply text (`--include-partial-messages`).
    Delta(String),
    /// A new text block starts: the live text starts again.
    TextStart,
    /// The final `result` event.
    Result(ResultInfo),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResultInfo {
    pub text: String,
    pub is_error: bool,
    pub duration_ms: Option<u64>,
    pub session_id: Option<String>,
    /// The result subtype, for example `success` or `error_max_turns`.
    pub subtype: String,
}

/// Prefixes that are cut from file paths, so a step reads `kyc/src/a.rs`
/// and not `/home/me/.icm/worktrees/e/s/kyc/src/a.rs`.
#[derive(Debug, Clone, Default)]
pub struct PathBases(pub Vec<PathBuf>);

impl PathBases {
    /// The path without the first matching base. Other paths stay as they are.
    pub fn short(&self, p: &str) -> String {
        let path = Path::new(p);
        for b in &self.0 {
            if let Ok(rest) = path.strip_prefix(b) {
                let r = rest.to_string_lossy();
                if !r.is_empty() {
                    return r.into_owned();
                }
            }
        }
        p.to_string()
    }
}

const MAX_STEP: usize = 80;

fn cut(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() <= MAX_STEP {
        s.to_string()
    } else {
        let mut o: String = s.chars().take(MAX_STEP - 1).collect();
        o.push('…');
        o
    }
}

fn str_of<'a>(v: &'a serde_json::Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

/// Rough line count: a trailing newline does not add a line.
fn lines(s: &str) -> u64 {
    if s.is_empty() {
        0
    } else {
        s.trim_end_matches('\n').split('\n').count() as u64
    }
}

fn tool_events(name: &str, input: &serde_json::Value, bases: &PathBases) -> Vec<Ev> {
    let path = || bases.short(str_of(input, "file_path"));
    let step = |icon: &str, text: String| Ev::Step((icon.to_string(), text));
    match name {
        "Read" => vec![step("eye", cut(&format!("Read {}", path())))],
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            let (verb, added, deleted) = match name {
                "Write" => ("Write", lines(str_of(input, "content")), 0),
                "Edit" => (
                    "Edit",
                    lines(str_of(input, "new_string")),
                    lines(str_of(input, "old_string")),
                ),
                "MultiEdit" => {
                    let es = input
                        .get("edits")
                        .and_then(|e| e.as_array())
                        .cloned()
                        .unwrap_or_default();
                    (
                        "Edit",
                        es.iter().map(|e| lines(str_of(e, "new_string"))).sum(),
                        es.iter().map(|e| lines(str_of(e, "old_string"))).sum(),
                    )
                }
                _ => ("Edit", 0, 0),
            };
            let file = if name == "NotebookEdit" {
                bases.short(str_of(input, "notebook_path"))
            } else {
                path()
            };
            vec![
                step("edit", cut(&format!("{verb} {file}"))),
                Ev::Edit {
                    path: file,
                    added,
                    deleted,
                },
            ]
        }
        "Bash" => {
            let d = str_of(input, "description").trim();
            let text = if d.is_empty() {
                str_of(input, "command").trim().lines().next().unwrap_or("").to_string()
            } else {
                d.to_string()
            };
            vec![step("term", cut(&text))]
        }
        "Grep" | "Glob" => vec![step("search", cut(&format!("Search {}", str_of(input, "pattern"))))],
        "" => vec![step("dot", "Working".to_string())],
        other => vec![step("dot", cut(other))],
    }
}

/// Parses one line. Returns no events for blank, broken or unknown lines.
pub fn parse_line(line: &str, bases: &PathBases) -> Vec<Ev> {
    let line = line.trim();
    if line.is_empty() {
        return vec![];
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
        return vec![];
    };
    match v.get("type").and_then(|t| t.as_str()) {
        Some("system") if v.get("subtype").and_then(|t| t.as_str()) == Some("init") => {
            match v.get("session_id").and_then(|s| s.as_str()) {
                Some(id) => vec![Ev::Init {
                    session_id: id.to_string(),
                }],
                None => vec![],
            }
        }
        Some("assistant") => {
            let Some(blocks) = v.pointer("/message/content").and_then(|c| c.as_array()) else {
                return vec![];
            };
            let mut out = vec![];
            for b in blocks {
                match b.get("type").and_then(|t| t.as_str()) {
                    Some("text") => {
                        let t = str_of(b, "text").trim();
                        if !t.is_empty() {
                            out.push(Ev::Text(t.to_string()));
                        }
                    }
                    Some("tool_use") => {
                        let empty = serde_json::Value::Null;
                        out.extend(tool_events(str_of(b, "name"), b.get("input").unwrap_or(&empty), bases));
                    }
                    _ => {}
                }
            }
            out
        }
        Some("stream_event") => {
            let e = v.get("event").unwrap_or(&serde_json::Value::Null);
            match str_of(e, "type") {
                "content_block_start" if e.pointer("/content_block/type").and_then(|t| t.as_str()) == Some("text") => {
                    vec![Ev::TextStart]
                }
                "content_block_delta" if e.pointer("/delta/type").and_then(|t| t.as_str()) == Some("text_delta") => {
                    match e.pointer("/delta/text").and_then(|t| t.as_str()) {
                        Some(t) if !t.is_empty() => vec![Ev::Delta(t.to_string())],
                        _ => vec![],
                    }
                }
                _ => vec![],
            }
        }
        Some("result") => vec![Ev::Result(ResultInfo {
            text: str_of(&v, "result").trim().to_string(),
            is_error: v.get("is_error").and_then(|b| b.as_bool()).unwrap_or(false)
                || str_of(&v, "subtype").starts_with("error"),
            duration_ms: v.get("duration_ms").and_then(|d| d.as_u64()),
            session_id: v.get("session_id").and_then(|s| s.as_str()).map(String::from),
            subtype: str_of(&v, "subtype").to_string(),
        })],
        _ => vec![],
    }
}

/// The run so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunAcc {
    pub claude_id: Option<String>,
    pub steps: Vec<Step>,
    pub files: Vec<FileChange>,
    pub last_text: String,
    pub result: Option<ResultInfo>,
    /// The reply text so far, while it streams.
    pub live: String,
    /// True when `live` changed since the last `take_text_change`.
    text_changed: bool,
}

impl RunAcc {
    /// Folds one event in. True when the live steps changed.
    pub fn apply(&mut self, ev: &Ev) -> bool {
        match ev {
            Ev::Init { session_id } => self.claude_id = Some(session_id.clone()),
            Ev::Step(s) => {
                self.steps.push(s.clone());
                return true;
            }
            Ev::Edit { path, added, deleted } => match self.files.iter_mut().find(|f| &f.0 == path) {
                Some(f) => {
                    f.1 += added;
                    f.2 += deleted;
                }
                None => self.files.push((path.clone(), *added, *deleted)),
            },
            Ev::Text(t) => self.last_text = t.clone(),
            Ev::Delta(t) => {
                self.live.push_str(t);
                self.text_changed = true;
            }
            Ev::TextStart => {
                if !self.live.is_empty() {
                    self.live.clear();
                    self.text_changed = true;
                }
            }
            Ev::Result(r) => {
                if self.claude_id.is_none() {
                    self.claude_id = r.session_id.clone();
                }
                self.result = Some(r.clone());
            }
        }
        false
    }

    /// Keeps the change for a later `take_text_change`.
    pub fn mark_text_changed(&mut self) {
        self.text_changed = true;
    }

    /// True once after the live text changed.
    pub fn take_text_change(&mut self) -> bool {
        std::mem::take(&mut self.text_changed)
    }

    /// The reply text: the result text, else the last assistant text.
    pub fn summary(&self) -> String {
        if let Some(r) = &self.result {
            if !r.text.is_empty() {
                return r.text.clone();
            }
            if r.is_error {
                return format!(
                    "Claude stopped: {}",
                    if r.subtype.is_empty() { "error" } else { &r.subtype }
                );
            }
        }
        if !self.last_text.is_empty() {
            return self.last_text.clone();
        }
        "Done.".to_string()
    }
}

/// `1m 08s`, the format of the mockup. At least one second.
pub fn fmt_duration(ms: u64) -> String {
    let s = ms.div_ceil(1000).max(1);
    format!("{}m {:02}s", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL: &str = include_str!("../tests/fixtures/real_ok.jsonl");
    const EDIT: &str = include_str!("../tests/fixtures/edit_run.jsonl");
    const PARTIAL: &str = include_str!("../tests/fixtures/partial_run.jsonl");

    #[test]
    fn text_deltas_build_the_live_text() {
        let mut acc = RunAcc::default();
        let mut snapshots = vec![];
        for l in PARTIAL.lines() {
            for ev in parse_line(l, &bases()) {
                acc.apply(&ev);
                if acc.take_text_change() {
                    snapshots.push(acc.live.clone());
                }
            }
        }
        assert!(snapshots.len() > 5, "the text grows in many steps: {}", snapshots.len());
        assert!(snapshots[0].len() < snapshots[snapshots.len() - 1].len());
        assert!(acc.live.starts_with("- Rivers move fresh water"));
        assert_eq!(acc.live.trim(), acc.summary().trim());
        assert!(!acc.take_text_change(), "the flag clears");
    }

    #[test]
    fn a_new_text_block_starts_a_new_live_text() {
        let mut acc = RunAcc::default();
        let d = |t: &str| {
            format!(
                r#"{{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"{t}"}}}}}}"#
            )
        };
        let start = r#"{"type":"stream_event","event":{"type":"content_block_start","index":2,"content_block":{"type":"text","text":""}}}"#;
        for l in [d("Let me look."), start.to_string(), d("All done.")] {
            for ev in parse_line(&l, &bases()) {
                acc.apply(&ev);
            }
        }
        assert_eq!(acc.live, "All done.");
        let thinking = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hmm"}}}"#;
        assert!(parse_line(thinking, &bases()).is_empty(), "thinking is not shown");
    }

    fn bases() -> PathBases {
        PathBases(vec![
            PathBuf::from("/w/epics/kyc"),
            PathBuf::from("/h/worktrees/kyc/s1"),
        ])
    }
    fn run(src: &str) -> (RunAcc, Vec<bool>) {
        let mut acc = RunAcc::default();
        let mut ch = vec![];
        for l in src.lines() {
            for ev in parse_line(l, &bases()) {
                ch.push(acc.apply(&ev));
            }
        }
        (acc, ch)
    }
    fn one(line: &str) -> Vec<Ev> {
        parse_line(line, &bases())
    }
    fn tool(name: &str, input: &str) -> String {
        format!(
            r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"t","name":"{name}","input":{input}}}]}}}}"#
        )
    }

    #[test]
    fn real_cli_output_gives_init_text_and_result() {
        let (acc, _) = run(REAL);
        assert_eq!(acc.claude_id.as_deref(), Some("8915d5ca-6b0d-4439-b256-de2a70b5aedf"));
        assert_eq!(acc.last_text, "ok");
        let r = acc.result.clone().unwrap();
        assert!(!r.is_error);
        assert_eq!(r.text, "ok");
        assert_eq!(r.duration_ms, Some(2259));
        assert_eq!(acc.summary(), "ok");
        assert!(acc.steps.is_empty() && acc.files.is_empty());
    }

    #[test]
    fn hook_and_rate_limit_lines_are_ignored() {
        let l = r#"{"type":"system","subtype":"hook_started","hook_id":"x"}"#;
        assert!(one(l).is_empty());
        assert!(one(r#"{"type":"rate_limit_event","rate_limit_info":{}}"#).is_empty());
    }

    #[test]
    fn edit_run_builds_steps_files_and_summary() {
        let (acc, _) = run(EDIT);
        assert_eq!(
            acc.steps,
            vec![
                ("eye".to_string(), "Read AGENTS.md".to_string()),
                ("search".into(), "Search validate_pan".into()),
                ("edit".into(), "Edit kyc-service/src/pan.rs".into()),
                ("edit".into(), "Write kyc-service/src/new.rs".into()),
                ("term".into(), "Run the tests".into()),
            ]
        );
        assert_eq!(
            acc.files,
            vec![
                ("kyc-service/src/pan.rs".to_string(), 4, 2),
                ("kyc-service/src/new.rs".to_string(), 3, 0),
            ]
        );
        assert_eq!(acc.summary(), "Fixed the PAN check. Tests pass.");
        assert_eq!(acc.result.unwrap().duration_ms, Some(108000));
    }

    #[test]
    fn apply_reports_a_change_only_for_steps() {
        let (_, ch) = run(EDIT);
        // init, step(Read), text-before? (text comes with the Read block), ...
        assert!(ch.iter().any(|c| *c) && ch.iter().any(|c| !*c));
        let mut acc = RunAcc::default();
        assert!(!acc.apply(&Ev::Text("x".into())));
        assert!(acc.apply(&Ev::Step(("eye".into(), "Read a".into()))));
    }

    #[test]
    fn tool_icons() {
        let s = |n: &str, i: &str| match &one(&tool(n, i))[0] {
            Ev::Step((ic, t)) => (ic.clone(), t.clone()),
            e => panic!("{e:?}"),
        };
        assert_eq!(s("Read", r#"{"file_path":"/w/epics/kyc/notes.md"}"#).0, "eye");
        assert_eq!(
            s("Glob", r#"{"pattern":"**/*.rs"}"#),
            ("search".into(), "Search **/*.rs".into())
        );
        assert_eq!(
            s("Bash", r#"{"command":"ls -la\necho hi"}"#),
            ("term".into(), "ls -la".into())
        );
        assert_eq!(s("WebFetch", r#"{"url":"https://x.dev"}"#).0, "dot");
        assert_eq!(s("TodoWrite", r#"{}"#), ("dot".into(), "TodoWrite".into()));
        assert_eq!(
            s("MultiEdit", r#"{"file_path":"/w/epics/kyc/a.md","edits":[]}"#).0,
            "edit"
        );
    }

    #[test]
    fn bash_text_is_cut_to_a_short_line() {
        let long = "x".repeat(200);
        let ev = one(&tool("Bash", &format!(r#"{{"command":"{long}"}}"#)));
        match &ev[0] {
            Ev::Step((_, t)) => {
                assert!(t.chars().count() <= 80, "{t}");
                assert!(t.ends_with('…'));
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn edit_counts_lines_and_multi_edit_sums() {
        let ev = one(&tool(
            "Edit",
            r#"{"file_path":"/w/epics/kyc/a.md","old_string":"","new_string":"1\n2\n3"}"#,
        ));
        assert!(ev.contains(&Ev::Edit {
            path: "a.md".into(),
            added: 3,
            deleted: 0
        }));
        let ev = one(&tool(
            "MultiEdit",
            r#"{"file_path":"/w/epics/kyc/a.md","edits":[{"old_string":"a","new_string":"b\nc"},{"old_string":"x\ny","new_string":"z"}]}"#,
        ));
        assert!(ev.contains(&Ev::Edit {
            path: "a.md".into(),
            added: 3,
            deleted: 3
        }));
    }

    #[test]
    fn same_file_edits_are_merged() {
        let mut acc = RunAcc::default();
        for _ in 0..2 {
            acc.apply(&Ev::Edit {
                path: "a".into(),
                added: 1,
                deleted: 2,
            });
        }
        assert_eq!(acc.files, vec![("a".to_string(), 2, 4)]);
    }

    #[test]
    fn paths_outside_the_bases_stay_absolute_and_bases_match_whole_parts() {
        let b = bases();
        assert_eq!(b.short("/etc/hosts"), "/etc/hosts");
        assert_eq!(b.short("/w/epics/kyc-other/a"), "/w/epics/kyc-other/a");
        assert_eq!(b.short("/w/epics/kyc/a/b.md"), "a/b.md");
        assert_eq!(b.short("relative/x"), "relative/x");
    }

    #[test]
    fn error_result_and_missing_fields() {
        let ev = one(r#"{"type":"result","subtype":"error_max_turns","is_error":true,"session_id":"s"}"#);
        match &ev[0] {
            Ev::Result(r) => {
                assert!(r.is_error);
                assert_eq!(r.text, "");
                assert_eq!(r.duration_ms, None);
            }
            e => panic!("{e:?}"),
        }
        let mut acc = RunAcc::default();
        acc.apply(&ev[0]);
        assert_eq!(acc.summary(), "Claude stopped: error_max_turns");
    }

    #[test]
    fn summary_falls_back_to_last_text_then_done() {
        let mut acc = RunAcc::default();
        assert_eq!(acc.summary(), "Done.");
        acc.apply(&Ev::Text("first".into()));
        acc.apply(&Ev::Text("second".into()));
        assert_eq!(acc.summary(), "second");
    }

    #[test]
    fn bad_lines_do_not_panic() {
        for l in [
            "",
            "   ",
            "not json",
            "[]",
            "null",
            r#"{"type":5}"#,
            r#"{"type":"assistant"}"#,
            r#"{"type":"assistant","message":{"content":"str"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use"}]}}"#,
            r#"{"type":"result"}"#,
        ] {
            let _ = one(l);
        }
        assert!(one("not json").is_empty());
        // A tool_use without a name still gives a step, and never panics.
        assert_eq!(
            one(r#"{"type":"assistant","message":{"content":[{"type":"tool_use"}]}}"#).len(),
            1
        );
    }

    #[test]
    fn unicode_and_crlf() {
        let ev = one(&format!("{}\r\n", tool("Bash", r#"{"command":"echo 日本語 🚀"}"#)));
        assert_eq!(ev, vec![Ev::Step(("term".into(), "echo 日本語 🚀".into()))]);
        let t = one(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"  héllo  "}]}}"#);
        assert_eq!(t, vec![Ev::Text("héllo".into())]);
        assert!(one(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"   "}]}}"#).is_empty());
    }

    #[test]
    fn duration_format() {
        assert_eq!(fmt_duration(0), "0m 01s");
        assert_eq!(fmt_duration(400), "0m 01s");
        assert_eq!(fmt_duration(108_000), "1m 48s");
        assert_eq!(fmt_duration(3_725_000), "62m 05s");
    }

    #[test]
    fn result_event_is_not_a_step_and_the_session_id_is_kept() {
        let (acc, _) = run(EDIT);
        assert_eq!(acc.claude_id.as_deref(), Some("11111111-2222-3333-4444-555555555555"));
        assert_eq!(
            acc.result.unwrap().session_id.as_deref(),
            Some("11111111-2222-3333-4444-555555555555")
        );
        let _: &Path = Path::new(".");
    }
}
