//! icm-core: the shared data types, config, context and errors of ICM Epic.
//!
//! The JSON shapes of these types are the API contract (see `docs/API.md`).
//! They match the objects of the UI mockup, so the views read them as is.

mod config;
pub mod epics;
mod error;
mod event;
mod process;
mod types;
pub mod workspace;

pub use config::{expand_tilde, user_home, user_home_from, Config};
pub use error::{Error, Result};
pub use event::{base64, noop_sink, AppEvent, EventSink};
pub use process::command;
pub use types::*;

use std::path::PathBuf;

/// The context that every domain function takes: the config (paths and
/// settings) and the event sink that sends events to the UI.
#[derive(Clone)]
pub struct Ctx {
    pub config: Config,
    pub sink: EventSink,
}

impl Ctx {
    pub fn new(config: Config, sink: EventSink) -> Self {
        Self { config, sink }
    }

    /// Sends one event to the UI.
    pub fn emit(&self, ev: AppEvent) {
        (self.sink)(ev)
    }

    /// `<root>/epics`
    pub fn epics_dir(&self) -> PathBuf {
        self.config.root.join("epics")
    }

    /// `<root>/epics/<id>`, after a check that `id` is a safe folder name.
    pub fn epic_dir(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(Error::Invalid(format!("bad epic id: {id:?}")));
        }
        Ok(self.epics_dir().join(id))
    }

    /// `<home>/worktrees`
    pub fn worktrees_dir(&self) -> PathBuf {
        self.config.home.join("worktrees")
    }
}

/// An id is a safe, single path part: letters, digits, `-`, `_` and `.`,
/// and it does not start with a dot.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A file name is one path part: no separators, no NUL, not `.` or `..`.
pub fn valid_file_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}
