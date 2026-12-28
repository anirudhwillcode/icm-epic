//! Parser for `claude -p --output-format stream-json --verbose`.
//!
//! One JSON object per line. The parser turns the lines into [`Ev`] values
//! and [`RunAcc`] folds them into the UI message model: steps, changed
//! files and the final summary. It never fails: a line it does not know is
//! skipped.
use icm_core::{Card, CtxUse, FileChange, Step, SubAgent, Todo};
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
    /// A thinking block starts.
    ThinkStart,
    /// A content block ends.
    BlockStop,
    /// The to-do list of a TodoWrite call.
    Todos(Vec<Todo>),
    /// A subagent starts: tool use id, description, type.
    AgentStart { id: String, t: String, kind: String },
    /// A subagent ends.
    AgentEnd { id: String, ok: bool },
    /// The plan of an ExitPlanMode call.
    Plan(String),
    /// An AskUserQuestion call: the first question and its option labels.
    Ask { q: String, opts: Vec<String> },
    /// A web search query or a fetched URL.
    Web(String),
    /// A Bash command with `run_in_background`.
    Bg(String),
    /// The CLI compacted the conversation.
    Compact,
    /// The usage limit is reached. Reset time in Unix seconds, or 0.
    Limit(u64),
    /// The context size of the last model call, in tokens.
    Used(u64),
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
    /// The denied tool calls, as short `--allowedTools` rules.
    pub denied: Vec<String>,
    /// The denied calls as the user reads them: the command, or the tool name.
    pub denied_cmds: Vec<String>,
    /// The context window of the model, in tokens.
    pub window: Option<u64>,
}

/// The longest command text that a Denied card keeps, for the UI.
const MAX_CMD: usize = 2000;

/// The `--allowedTools` rules for one denied call, and its command for the
/// UI: prefix rules like `Bash(git status:*)` for a command, else the tool name.
fn rule(d: &serde_json::Value) -> Option<(Vec<String>, String)> {
    let name = str_of(d, "tool_name");
    if name.is_empty() {
        return None;
    }
    let cmd = d
        .pointer("/tool_input/command")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .trim();
    if name != "Bash" || cmd.is_empty() {
        return Some((vec![name.to_string()], name.to_string()));
    }
    let shown = match cmd.char_indices().nth(MAX_CMD) {
        Some((i, _)) => format!("{}…", &cmd[..i]),
        None => cmd.to_string(),
    };
    Some((crate::rules::bash_rules(cmd), shown))
}

/// The rules and the commands of all denied calls, without repeats.
fn denials(v: &serde_json::Value) -> (Vec<String>, Vec<String>) {
    let (mut rules, mut cmds) = (Vec::<String>::new(), Vec::<String>::new());
    let list = v.get("permission_denials").and_then(|p| p.as_array());
    for (rs, cmd) in list.into_iter().flatten().filter_map(rule) {
        for r in rs {
            if !rules.contains(&r) {
                rules.push(r);
            }
        }
        if !cmds.contains(&cmd) {
            cmds.push(cmd);
        }
    }
    (rules, cmds)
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

/// Cards from a tool call. The call also gives a step, except for TodoWrite.
fn card_events(id: &str, name: &str, input: &serde_json::Value) -> Vec<Ev> {
    match name {
        "TodoWrite" => {
            let items = input
                .get("todos")
                .and_then(|t| t.as_array())
                .map(|a| {
                    a.iter()
                        .filter(|x| !str_of(x, "content").trim().is_empty())
                        .map(|x| Todo {
                            t: str_of(x, "content").trim().to_string(),
                            s: match str_of(x, "status") {
                                s @ ("in_progress" | "completed") => s.to_string(),
                                _ => "pending".to_string(),
                            },
                        })
                        .collect()
                })
                .unwrap_or_default();
            vec![Ev::Todos(items)]
        }
        "Agent" | "Task" if !id.is_empty() => vec![Ev::AgentStart {
            id: id.to_string(),
            t: cut(str_of(input, "description")),
            kind: str_of(input, "subagent_type").to_string(),
        }],
        "ExitPlanMode" => {
            let t = str_of(input, "plan").trim();
            if t.is_empty() {
                vec![]
            } else {
                vec![Ev::Plan(t.to_string())]
            }
        }
        "AskUserQuestion" => {
            let Some(q) = input.pointer("/questions/0") else {
                return vec![];
            };
            let opts = q
                .get("options")
                .and_then(|o| o.as_array())
                .map(|a| {
                    a.iter()
                        .map(|o| o.as_str().unwrap_or_else(|| str_of(o, "label")).trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let text = str_of(q, "question").trim();
            if text.is_empty() {
                vec![]
            } else {
                vec![Ev::Ask {
                    q: text.to_string(),
                    opts,
                }]
            }
        }
        "WebSearch" => vec![Ev::Web(cut(str_of(input, "query")))],
        "WebFetch" => vec![Ev::Web(str_of(input, "url").trim().to_string())],
        "Bash" if input.get("run_in_background").and_then(|b| b.as_bool()) == Some(true) => {
            vec![Ev::Bg(cut(str_of(input, "command").lines().next().unwrap_or("")))]
        }
        _ => vec![],
    }
    .into_iter()
    .filter(|e| !matches!(e, Ev::Web(s) | Ev::Bg(s) if s.is_empty()))
    .collect()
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
        "TodoWrite" => vec![],
        "Agent" | "Task" => vec![step("users", cut(&format!("Agent: {}", str_of(input, "description"))))],
        "WebSearch" => vec![step(
            "globe",
            cut(&format!("Search the web: {}", str_of(input, "query"))),
        )],
        "WebFetch" => vec![step("globe", cut(&format!("Fetch {}", str_of(input, "url"))))],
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
        Some("system") => match str_of(&v, "subtype") {
            "init" => match v.get("session_id").and_then(|s| s.as_str()) {
                Some(id) => vec![Ev::Init {
                    session_id: id.to_string(),
                }],
                None => vec![],
            },
            "compact_boundary" => vec![Ev::Compact],
            "task_notification" if !str_of(&v, "tool_use_id").is_empty() => vec![Ev::AgentEnd {
                id: str_of(&v, "tool_use_id").to_string(),
                ok: str_of(&v, "status") == "completed",
            }],
            _ => vec![],
        },
        Some("rate_limit_event") => {
            let i = v.get("rate_limit_info").unwrap_or(&serde_json::Value::Null);
            if str_of(i, "status") == "rejected" {
                vec![Ev::Limit(i.get("resetsAt").and_then(|r| r.as_u64()).unwrap_or(0))]
            } else {
                vec![]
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
                        let input = b.get("input").unwrap_or(&empty);
                        // A subagent's own calls give steps, not cards.
                        out.extend(tool_events(str_of(b, "name"), input, bases));
                        if v.get("parent_tool_use_id").is_none_or(|p| p.is_null()) {
                            out.extend(card_events(str_of(b, "id"), str_of(b, "name"), input));
                        }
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
                "content_block_start"
                    if e.pointer("/content_block/type").and_then(|t| t.as_str()) == Some("thinking") =>
                {
                    vec![Ev::ThinkStart]
                }
                "content_block_stop" => vec![Ev::BlockStop],
                "message_delta" => match e.get("usage") {
                    Some(u) => {
                        let n = |k: &str| u.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
                        let used = n("input_tokens")
                            + n("cache_creation_input_tokens")
                            + n("cache_read_input_tokens")
                            + n("output_tokens");
                        if used > 0 {
                            vec![Ev::Used(used)]
                        } else {
                            vec![]
                        }
                    }
                    None => vec![],
                },
                "content_block_delta" if e.pointer("/delta/type").and_then(|t| t.as_str()) == Some("text_delta") => {
                    match e.pointer("/delta/text").and_then(|t| t.as_str()) {
                        Some(t) if !t.is_empty() => vec![Ev::Delta(t.to_string())],
                        _ => vec![],
                    }
                }
                _ => vec![],
            }
        }
        Some("result") => {
            let (denied, denied_cmds) = denials(&v);
            vec![Ev::Result(ResultInfo {
                text: str_of(&v, "result").trim().to_string(),
                is_error: v.get("is_error").and_then(|b| b.as_bool()).unwrap_or(false)
                    || str_of(&v, "subtype").starts_with("error"),
                duration_ms: v.get("duration_ms").and_then(|d| d.as_u64()),
                session_id: v.get("session_id").and_then(|s| s.as_str()).map(String::from),
                subtype: str_of(&v, "subtype").to_string(),
                denied,
                denied_cmds,
                window: v.get("modelUsage").and_then(|m| m.as_object()).and_then(|m| {
                    m.values()
                        .filter_map(|x| x.get("contextWindow").and_then(|c| c.as_u64()))
                        .max()
                }),
            })]
        }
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
    /// Milliseconds since the run started. The reader sets it for each line.
    pub clock: u64,
    /// The start time of the open thinking block.
    think_at: Option<u64>,
    pub think_ms: u64,
    pub todos: Option<Vec<Todo>>,
    pub agents: Vec<SubAgent>,
    pub plan: Option<String>,
    pub ask: Option<(String, Vec<String>)>,
    pub web: Vec<String>,
    pub bg: Vec<String>,
    pub compact: bool,
    pub limit: Option<u64>,
    pub used: u64,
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
                self.end_think();
                self.result = Some(r.clone());
            }
            Ev::ThinkStart => {
                self.think_at.get_or_insert(self.clock);
                return true;
            }
            Ev::BlockStop => return self.end_think(),
            Ev::Todos(t) => {
                self.todos = Some(t.clone());
                return true;
            }
            Ev::AgentStart { id, t, kind } => {
                if !self.agents.iter().any(|a| &a.id == id) {
                    self.agents.push(SubAgent {
                        id: id.clone(),
                        t: t.clone(),
                        kind: kind.clone(),
                        s: "running".into(),
                    });
                }
                return true;
            }
            Ev::AgentEnd { id, ok } => {
                if let Some(a) = self.agents.iter_mut().find(|a| &a.id == id) {
                    a.s = if *ok { "completed" } else { "failed" }.into();
                    return true;
                }
            }
            Ev::Plan(t) => self.plan = Some(t.clone()),
            Ev::Ask { q, opts } => self.ask = Some((q.clone(), opts.clone())),
            Ev::Web(s) => {
                if !self.web.contains(s) {
                    self.web.push(s.clone());
                }
            }
            Ev::Bg(s) => self.bg.push(s.clone()),
            Ev::Compact => self.compact = true,
            Ev::Limit(at) => self.limit = Some(*at),
            Ev::Used(n) => self.used = *n,
        }
        false
    }

    /// Closes the open thinking block. True when one was open.
    fn end_think(&mut self) -> bool {
        match self.think_at.take() {
            Some(t) => {
                self.think_ms += self.clock.saturating_sub(t);
                true
            }
            None => false,
        }
    }

    /// True while a thinking block is open.
    pub fn thinking(&self) -> bool {
        self.think_at.is_some()
    }

    /// The cards that show while the run goes on.
    pub fn live_cards(&self) -> Vec<Card> {
        let mut c = vec![];
        if let Some(t) = self.todos.as_ref().filter(|t| !t.is_empty()) {
            c.push(Card::Todos { items: t.clone() });
        }
        if !self.agents.is_empty() {
            c.push(Card::Agents {
                items: self.agents.clone(),
            });
        }
        c
    }

    /// The cards of the final reply. Subagents that still say running are done.
    pub fn cards(&self) -> Vec<Card> {
        let mut c = vec![];
        if self.compact {
            c.push(Card::Compact);
        }
        if self.think_ms > 0 {
            c.push(Card::Think { ms: self.think_ms });
        }
        let mut live = self.live_cards();
        for x in &mut live {
            if let Card::Agents { items } = x {
                for a in items.iter_mut().filter(|a| a.s == "running") {
                    a.s = "completed".into();
                }
            }
        }
        c.extend(live);
        if !self.web.is_empty() {
            c.push(Card::Web {
                items: self.web.clone(),
            });
        }
        c.extend(self.bg.iter().map(|t| Card::Bg { t: t.clone() }));
        if let Some(t) = &self.plan {
            c.push(Card::Plan { t: t.clone() });
        }
        if let Some((q, opts)) = &self.ask {
            c.push(Card::Ask {
                q: q.clone(),
                opts: opts.clone(),
            });
        }
        if let Some(d) = self.result.as_ref().filter(|r| !r.denied.is_empty()) {
            c.push(Card::Denied {
                tools: d.denied.clone(),
                cmds: d.denied_cmds.clone(),
            });
        }
        let limit_text = self
            .result
            .as_ref()
            .is_some_and(|r| r.is_error && r.text.to_lowercase().contains("usage limit"));
        if let Some(at) = self.limit.or(if limit_text { Some(0) } else { None }) {
            c.push(Card::Limit { at });
        }
        c
    }

    /// The context use, when the CLI gave the window size.
    pub fn ctx_use(&self) -> Option<CtxUse> {
        let max = self.result.as_ref().and_then(|r| r.window)?;
        (self.used > 0).then_some(CtxUse { used: self.used, max })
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
        assert_eq!(
            s("WebFetch", r#"{"url":"https://x.dev"}"#),
            ("globe".into(), "Fetch https://x.dev".into())
        );
        assert_eq!(s("Skill", r#"{}"#), ("dot".into(), "Skill".into()));
        assert!(one(&tool("TodoWrite", r#"{}"#))
            .iter()
            .all(|e| matches!(e, Ev::Todos(_))));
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

    fn feed(acc: &mut RunAcc, lines: &[(u64, &str)]) {
        for (t, l) in lines {
            acc.clock = *t;
            for ev in parse_line(l, &bases()) {
                acc.apply(&ev);
            }
        }
    }

    const THINK_START: &str = r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}}"#;
    const STOP: &str = r#"{"type":"stream_event","event":{"type":"content_block_stop","index":0}}"#;

    #[test]
    fn thinking_time_adds_up_and_shows_live() {
        let mut acc = RunAcc::default();
        feed(&mut acc, &[(100, THINK_START)]);
        assert!(acc.thinking());
        feed(
            &mut acc,
            &[(1600, STOP), (2000, STOP), (3000, THINK_START), (3500, STOP)],
        );
        assert!(!acc.thinking());
        assert_eq!(acc.think_ms, 2000);
        assert_eq!(acc.cards(), vec![Card::Think { ms: 2000 }]);
    }

    #[test]
    fn subagents_start_and_end_by_tool_use_id() {
        let start = r#"{"type":"assistant","parent_tool_use_id":null,"message":{"content":[
            {"type":"tool_use","id":"tA","name":"Agent","input":{"description":"Count files","subagent_type":"Explore","prompt":"p"}},
            {"type":"tool_use","id":"tB","name":"Task","input":{"description":"Read docs","subagent_type":"general-purpose","prompt":"p"}}]}}"#
            .replace('\n', "");
        let child = r#"{"type":"assistant","parent_tool_use_id":"tA","message":{"content":[{"type":"tool_use","id":"c1","name":"Agent","input":{"description":"nested"}}]}}"#;
        let end = r#"{"type":"system","subtype":"task_notification","task_id":"x","tool_use_id":"tA","status":"completed","summary":"2 files"}"#;
        let mut acc = RunAcc::default();
        feed(&mut acc, &[(0, &start), (1, child)]);
        assert_eq!(acc.agents.len(), 2, "a subagent's own calls are not cards");
        assert_eq!(acc.steps[0], ("users".to_string(), "Agent: Count files".to_string()));
        assert_eq!(acc.live_cards().len(), 1);
        feed(&mut acc, &[(2, end)]);
        let st: Vec<_> = acc
            .agents
            .iter()
            .map(|a| (a.t.as_str(), a.kind.as_str(), a.s.as_str()))
            .collect();
        assert_eq!(
            st,
            [
                ("Count files", "Explore", "completed"),
                ("Read docs", "general-purpose", "running")
            ]
        );
        let Some(Card::Agents { items }) = acc.cards().into_iter().find(|c| matches!(c, Card::Agents { .. })) else {
            panic!("no agents card")
        };
        assert!(items.iter().all(|a| a.s == "completed"), "the run ended");
    }

    #[test]
    fn todos_keep_the_last_list_and_give_no_step() {
        let a = tool(
            "TodoWrite",
            r#"{"todos":[{"content":"Count","status":"in_progress","activeForm":"Counting"},{"content":"Reply","status":"weird"},{"content":"  "}]}"#,
        );
        let b = tool(
            "TodoWrite",
            r#"{"todos":[{"content":"Count","status":"completed"},{"content":"Reply","status":"completed"}]}"#,
        );
        let mut acc = RunAcc::default();
        feed(&mut acc, &[(0, &a)]);
        assert!(acc.steps.is_empty());
        let t: Vec<_> = acc.todos.clone().unwrap().into_iter().map(|x| (x.t, x.s)).collect();
        assert_eq!(
            t,
            [
                ("Count".into(), "in_progress".into()),
                ("Reply".into(), "pending".into())
            ]
        );
        feed(&mut acc, &[(1, &b)]);
        assert!(matches!(&acc.cards()[0], Card::Todos { items } if items.iter().all(|x| x.s == "completed")));
    }

    #[test]
    fn plan_question_web_and_background_cards() {
        let lines = [
            tool("ExitPlanMode", r##"{"plan":"# Plan\n1. Add the field"}"##),
            tool(
                "AskUserQuestion",
                r#"{"questions":[{"question":"Which base?","header":"Base","options":[{"label":"dev","description":"d"},{"label":"main"}],"multiSelect":false}]}"#,
            ),
            tool("WebSearch", r#"{"query":"tauri updater"}"#),
            tool("WebFetch", r#"{"url":"https://v2.tauri.app/","prompt":"x"}"#),
            tool("WebFetch", r#"{"url":"https://v2.tauri.app/","prompt":"y"}"#),
            tool("Bash", r#"{"command":"npm run dev\nmore","run_in_background":true}"#),
            tool("Bash", r#"{"command":"ls"}"#),
        ];
        let mut acc = RunAcc::default();
        for l in &lines {
            feed(&mut acc, &[(0, l)]);
        }
        assert_eq!(
            acc.cards(),
            vec![
                Card::Web {
                    items: vec!["tauri updater".into(), "https://v2.tauri.app/".into()]
                },
                Card::Bg {
                    t: "npm run dev".into()
                },
                Card::Plan {
                    t: "# Plan\n1. Add the field".into()
                },
                Card::Ask {
                    q: "Which base?".into(),
                    opts: vec!["dev".into(), "main".into()]
                },
            ]
        );
    }

    #[test]
    fn denied_calls_become_allow_rules() {
        let r = r#"{"type":"result","subtype":"success","is_error":false,"result":"I need permission.","permission_denials":[
            {"tool_name":"Bash","tool_use_id":"a","tool_input":{"command":"rm -rf build"}},
            {"tool_name":"Bash","tool_use_id":"b","tool_input":{"command":"rm -rf build"}},
            {"tool_name":"WebFetch","tool_use_id":"c","tool_input":{"url":"https://x"}},{"tool_use_id":"d"}],
            "modelUsage":{"claude-haiku-5-5":{"contextWindow":200000},"other":{"contextWindow":1000000}}}"#
            .replace('\n', "");
        let mut acc = RunAcc::default();
        feed(
            &mut acc,
            &[
                (
                    0,
                    r#"{"type":"stream_event","event":{"type":"message_delta","usage":{"input_tokens":2,"cache_creation_input_tokens":989,"cache_read_input_tokens":68599,"output_tokens":280}}}"#,
                ),
                (1, &r),
            ],
        );
        assert_eq!(
            acc.cards(),
            vec![Card::Denied {
                tools: vec!["Bash(rm:*)".into(), "WebFetch".into()],
                cmds: vec!["rm -rf build".into(), "WebFetch".into()],
            }]
        );
        assert_eq!(
            acc.ctx_use(),
            Some(CtxUse {
                used: 69870,
                max: 1_000_000
            })
        );
    }

    #[test]
    fn compaction_and_the_usage_limit() {
        let mut acc = RunAcc::default();
        feed(
            &mut acc,
            &[
                (
                    0,
                    r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":5}}"#,
                ),
                (
                    0,
                    r#"{"type":"system","subtype":"compact_boundary","compact_metadata":{"trigger":"auto"}}"#,
                ),
            ],
        );
        assert_eq!(acc.cards(), vec![Card::Compact]);
        feed(
            &mut acc,
            &[(
                0,
                r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1798459800}}"#,
            )],
        );
        assert_eq!(acc.cards(), vec![Card::Compact, Card::Limit { at: 1798459800 }]);
        let mut b = RunAcc::default();
        feed(
            &mut b,
            &[(
                0,
                r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"Claude usage limit reached."}"#,
            )],
        );
        assert_eq!(b.cards(), vec![Card::Limit { at: 0 }]);
        assert_eq!(b.ctx_use(), None);
    }

    #[test]
    fn card_json_is_tagged_by_k() {
        let j = serde_json::to_value(Card::Agents {
            items: vec![SubAgent {
                id: "t".into(),
                t: "Count".into(),
                kind: "Explore".into(),
                s: "running".into(),
            }],
        })
        .unwrap();
        assert_eq!(
            j,
            serde_json::json!({"k":"agents","items":[{"id":"t","t":"Count","kind":"Explore","s":"running"}]})
        );
        assert_eq!(
            serde_json::to_value(Card::Compact).unwrap(),
            serde_json::json!({"k":"compact"})
        );
    }
}
