use serde_json::{json, Value};
use std::sync::Arc;

/// The events that the core sends to the UI. See `docs/API.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    /// A file in the workspace changed. `epic` is None when the change is
    /// not inside one epic (for example the repo arena).
    WorkspaceChanged { epic: Option<String> },
    /// A session changed state, got a message or a step.
    AgentUpdate { epic: String, session: String },
    /// Bytes from a PTY. The payload carries them as base64.
    TermData { term_id: String, data: Vec<u8> },
    /// The PTY process ended.
    TermExit { term_id: String },
}

impl AppEvent {
    pub fn name(&self) -> &'static str {
        match self {
            AppEvent::WorkspaceChanged { .. } => "workspace://changed",
            AppEvent::AgentUpdate { .. } => "agent://update",
            AppEvent::TermData { .. } => "term://data",
            AppEvent::TermExit { .. } => "term://exit",
        }
    }

    pub fn payload(&self) -> Value {
        match self {
            AppEvent::WorkspaceChanged { epic } => json!({ "epic": epic }),
            AppEvent::AgentUpdate { epic, session } => json!({ "epic": epic, "session": session }),
            AppEvent::TermData { term_id, data } => json!({ "termId": term_id, "data": base64(data) }),
            AppEvent::TermExit { term_id } => json!({ "termId": term_id }),
        }
    }
}

/// A callback that delivers events. The Tauri app emits them with
/// `AppHandle::emit`; tests collect them in a Vec.
pub type EventSink = Arc<dyn Fn(AppEvent) + Send + Sync>;

/// A sink that drops every event.
pub fn noop_sink() -> EventSink {
    Arc::new(|_| {})
}

/// Standard base64 with padding (RFC 4648), for PTY bytes in events.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}
