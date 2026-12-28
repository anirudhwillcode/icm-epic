//! Shared data types. Field names are short on purpose: they match the
//! mockup objects (`d`, `k`, `t`, `s`, `n`, `p`, `sz`, ...).
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;

macro_rules! str_enum {
    ($(#[$m:meta])* $name:ident { $($var:ident = $s:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
        pub enum $name {
            #[default]
            $(#[serde(rename = $s)] $var),+
        }
        impl $name {
            pub fn as_str(&self) -> &'static str {
                match self { $($name::$var => $s),+ }
            }
        }
        impl FromStr for $name {
            type Err = crate::Error;
            fn from_str(v: &str) -> crate::Result<Self> {
                match v {
                    $($s => Ok($name::$var),)+
                    _ => Err(crate::Error::Invalid(format!(concat!("bad ", stringify!($name), ": {:?}"), v))),
                }
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
        }
    };
}

str_enum!(
    /// Epic status, in `epic.yaml`.
    EpicStatus { Active = "active", Paused = "paused", Done = "done" }
);
str_enum!(
    /// Timeline event kind: milestone, pull request, file, agent session, manual work.
    EventKind { Ms = "ms", Pr = "pr", File = "file", Ses = "ses", Man = "man" }
);
str_enum!(
    /// Pull request state of one repo in one epic.
    PrState { None = "none", Open = "open", Merged = "merged", Closed = "closed" }
);
str_enum!(
    /// Session state: `needs` means the session waits for the user.
    SessionState { Idle = "idle", Busy = "busy", Needs = "needs", Done = "done" }
);
str_enum!(
    /// How the agent tab shows a session.
    SessionMode { Calm = "calm", Term = "term" }
);
str_enum!(
    /// The answer to an approval card.
    AskAnswer { Ok = "ok", No = "no" }
);
str_enum!(
    /// Which file list a file is in.
    FileKind { Deliverable = "deliverable", Upload = "upload" }
);

fn is_false(b: &bool) -> bool {
    !*b
}

/// Accepts `true`, `false`, `0` or `1` (the mockup writes `plan:1`).
fn bool_or_num<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum B {
        B(bool),
        N(i64),
    }
    Ok(match B::deserialize(d)? {
        B::B(b) => b,
        B::N(n) => n != 0,
    })
}

/// One line of `history.jsonl`: `{d, k, t, s, plan?}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Date, `YYYY-MM-DD`.
    pub d: String,
    pub k: EventKind,
    /// Title.
    pub t: String,
    /// Subtitle.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub s: String,
    /// A planned (future) event.
    #[serde(default, skip_serializing_if = "is_false", deserialize_with = "bool_or_num")]
    pub plan: bool,
}

/// A deliverable: name, purpose, size in bytes, date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub n: String,
    #[serde(default)]
    pub p: String,
    pub sz: u64,
    pub d: String,
}

/// A file in `uploads/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Upload {
    pub n: String,
    pub sz: u64,
    pub d: String,
}

/// The content of one file for the in-app viewer (`read_file`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilePreview {
    pub n: String,
    pub sz: u64,
    /// `text`, `image` or `other` (a file the viewer cannot show).
    pub kind: String,
    /// The text for `text`, a `data:` URL for `image`, empty for `other`.
    #[serde(default)]
    pub body: String,
    /// True when the text stops at the size limit.
    #[serde(default)]
    pub cut: bool,
}

/// The deliverables and uploads of one epic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpicFiles {
    pub files: Vec<FileEntry>,
    pub uploads: Vec<Upload>,
}

/// A repo in the arena (`~/.icm/repos.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepoRef {
    /// Folder name, unique in the arena.
    pub id: String,
    /// The real absolute path.
    pub path: String,
    #[serde(default)]
    pub role: String,
    /// `clean`, `N changes` or `missing`.
    #[serde(default)]
    pub st: String,
}

/// Branch and PR state of one repo in one epic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrInfo {
    pub s: PrState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
    /// Lines added.
    #[serde(default)]
    pub a: u64,
    /// Lines deleted.
    #[serde(default)]
    pub d: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// The result of a push for one repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushResult {
    pub repo: String,
    pub branch: String,
    pub s: PrState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// A step: `[icon, text]`, for example `["edit", "Edit src/a.ts"]`.
pub type Step = (String, String);
/// A changed file: `[path, added, deleted]`.
pub type FileChange = (String, u64, u64);
/// A PR in an approval card: `[repo, number or null, added, deleted]`.
pub type AskPr = (String, Option<u64>, u64, u64);

/// A to-do of Claude's TodoWrite tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub t: String,
    /// `pending`, `in_progress` or `completed`.
    pub s: String,
}

/// A subagent that Claude started with the Agent (or Task) tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubAgent {
    /// The tool use id.
    pub id: String,
    pub t: String,
    /// The subagent type, for example `Explore`.
    #[serde(default)]
    pub kind: String,
    /// `running`, `completed` or `failed`.
    pub s: String,
}

/// A card in Claude's reply, tagged by `k`. The cards come from the
/// stream-json lines of the official CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "lowercase")]
pub enum Card {
    /// Claude thought for `ms` milliseconds. The CLI does not give the text.
    Think { ms: u64 },
    /// The last to-do list of the run.
    Todos { items: Vec<Todo> },
    /// The subagents of the run, in start order.
    Agents { items: Vec<SubAgent> },
    /// A plan from plan mode (ExitPlanMode).
    Plan { t: String },
    /// A question with options (AskUserQuestion). An option is sent as a reply.
    Ask { q: String, opts: Vec<String> },
    /// Web searches and fetched URLs.
    Web { items: Vec<String> },
    /// A command that runs in the background.
    Bg { t: String },
    /// Tools that the permission settings denied, as short `--allowedTools`
    /// rules, and the denied commands as the user reads them.
    Denied {
        tools: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cmds: Vec<String>,
    },
    /// The CLI compacted the conversation.
    Compact,
    /// The usage limit is reached. `at` is the reset time in Unix seconds, or 0.
    Limit { at: u64 },
}

/// How full the context window is, in tokens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CtxUse {
    pub used: u64,
    pub max: u64,
}

/// A message in a session thread, tagged by `w`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "w")]
pub enum Message {
    /// The user's message.
    #[serde(rename = "u")]
    User { t: String },
    /// Claude's short reply, with the folded steps and files.
    #[serde(rename = "a")]
    Assistant {
        t: String,
        #[serde(default)]
        steps: Vec<Step>,
        #[serde(default)]
        files: Vec<FileChange>,
        #[serde(default)]
        time: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        cards: Vec<Card>,
    },
    /// An approval card (push branches and open PRs).
    #[serde(rename = "ask")]
    Ask {
        t: String,
        #[serde(default)]
        prs: Vec<AskPr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        done: Option<AskAnswer>,
    },
}

/// The live progress of a busy session.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunInfo {
    /// The steps so far.
    pub steps: Vec<Step>,
    /// The planned number of steps, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u32>,
    /// The reply text so far, while it streams.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// True while Claude thinks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub think: bool,
    /// The live cards: to-dos and subagents.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
}

/// An agent session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub name: String,
    pub state: SessionState,
    #[serde(default)]
    pub mode: SessionMode,
    #[serde(default)]
    pub msgs: Vec<Message>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunInfo>,
    /// A follow-up message that runs when the current run ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<String>,
    /// The claude CLI session id, for `--resume`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_id: Option<String>,
    /// The context use after the last run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctx: Option<CtxUse>,
}

/// Session counts for the home cards.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCounts {
    pub total: u32,
    pub needs: u32,
    pub busy: u32,
}

/// The next planned milestone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextMilestone {
    pub t: String,
    pub d: String,
}

/// One card on the home page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpicSummary {
    pub id: String,
    pub name: String,
    pub status: EpicStatus,
    pub start: String,
    pub end: String,
    pub repos: Vec<String>,
    pub next: Option<NextMilestone>,
    /// Number of sessions.
    pub sessions: u32,
    pub needs: u32,
    pub busy: u32,
}

/// One task of an epic: a `- [ ]` or `- [x]` line in `tasks.md`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub t: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub done: bool,
}

/// A full epic, as the epic views read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Epic {
    pub id: String,
    pub name: String,
    pub status: EpicStatus,
    pub start: String,
    pub end: String,
    pub repos: Vec<String>,
    pub notes: Vec<String>,
    /// From `tasks.md`.
    #[serde(default)]
    pub tasks: Vec<Task>,
    /// Sorted by date. Events on the same date keep their file order.
    pub events: Vec<Event>,
    pub files: Vec<FileEntry>,
    pub uploads: Vec<Upload>,
    /// Repo id to branch and PR state.
    pub prs: BTreeMap<String, PrInfo>,
    pub sessions: Vec<Session>,
}

/// State of the workspace git sync.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncStatus {
    /// The workspace root is a git repo with a GitHub remote.
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// Changed files not yet committed.
    pub dirty: u32,
    pub ahead: u32,
    pub behind: u32,
    /// Time of the last sync, RFC 3339.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
}
